//! Ponte entre o núcleo (`Tamagotchi`, com `Instant`) e as mensagens/disco (`StateMessage`, com `SystemTime`).

use std::time::Duration;

use tamagotchi::{
    Tamagotchi,
    message::{StateMessage, StatusReading},
};

use crate::clock::Clock;

/// Foto do bichinho agora: os pontos já com decaimento, carimbados com a hora do calendário.
pub fn snapshot(t: &Tamagotchi, clock: Clock) -> StateMessage {
    let reading = |points: u8| StatusReading { points, at: clock.wall };
    StateMessage::new(
        reading(t.energy.points_at(clock.now)),
        reading(t.fire.points_at(clock.now)),
        reading(t.love.points_at(clock.now)),
    )
}

/// Reconstrói um bichinho a partir de uma mensagem/arquivo, descontando a idade de cada leitura.
/// Hora do futuro (relógio errado) conta como idade 0 — mesma regra de `message::instant_of`.
pub fn restore(msg: &StateMessage, clock: Clock) -> Tamagotchi {
    let age = |at| clock.wall.duration_since(at).unwrap_or(Duration::ZERO);
    let mut t = Tamagotchi::new(clock.now);
    t.restore_energy(msg.energy.points, age(msg.energy.at), clock.now);
    t.restore_fire(msg.fire.points, age(msg.fire.at), clock.now);
    t.restore_love(msg.love.points, age(msg.love.at), clock.now);
    t
}

/// Mensagem com os pontos dados (para simular o outro amuleto no simulador e nos testes).
pub fn message_from_points(points: [u8; 3], clock: Clock) -> StateMessage {
    let reading = |points: u8| StatusReading { points, at: clock.wall };
    StateMessage::new(reading(points[0]), reading(points[1]), reading(points[2]))
}

/// Meio da faixa de um nível (1–5) → pontos: 1→10, 2→30, 3→50, 4→70, 5→90.
pub fn points_of_level(level: u8) -> u8 {
    (level.clamp(1, 5) - 1) * 20 + 10
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Instant, SystemTime};

    fn clock() -> Clock {
        Clock { now: Instant::now() + Duration::from_secs(100_000), wall: SystemTime::now() }
    }

    #[test]
    fn snapshot_then_restore_round_trips() {
        let c = clock();
        let mut t = Tamagotchi::new(c.now);
        t.set_energy(80, c.now);
        t.set_fire(33, c.now);
        t.set_love(5, c.now);
        let msg = snapshot(&t, c);
        let back = restore(&msg, c);
        assert_eq!(back.energy.points_at(c.now), 80);
        assert_eq!(back.fire.points_at(c.now), 33);
        assert_eq!(back.love.points_at(c.now), 5);
    }

    #[test]
    fn restore_applies_the_time_that_passed() {
        let c = clock();
        let msg = message_from_points([80, 80, 80], c);
        // 8 h depois: ⚡ perde 20 (8 h = 20 pts), 🔥 perde 20×8/2,5 = 64, 💗 perde 20×8/6 = 26
        let later = c.plus(Duration::from_secs(8 * 3600));
        let t = restore(&msg, later);
        assert_eq!(t.energy.points_at(later.now), 60);
        assert_eq!(t.fire.points_at(later.now), 16);
        assert_eq!(t.love.points_at(later.now), 54);
    }

    #[test]
    fn a_message_from_the_future_counts_as_fresh() {
        let c = clock();
        let msg = message_from_points([70, 70, 70], c.plus(Duration::from_secs(3600)));
        let t = restore(&msg, c);
        assert_eq!(t.energy.points_at(c.now), 70);
    }

    #[test]
    fn level_midpoints_map_back_to_the_same_level() {
        for lv in 1..=5 {
            assert_eq!(ui::Ui::level(points_of_level(lv)), lv);
        }
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;
    use std::time::{Instant, SystemTime};

    /// O firmware lê o estado salvo num buffer fixo: o JSON precisa caber com folga.
    #[test]
    fn the_saved_state_json_fits_the_firmware_read_buffer() {
        let clock = Clock { now: Instant::now(), wall: SystemTime::now() };
        let json = message_from_points([100, 100, 100], clock).encode().unwrap();
        assert!(json.len() > 256, "se isto falhar, o buffer de 768 pode ser reduzido");
        assert!(json.len() < 600, "o buffer do firmware (768 bytes) não pode estourar: {}", json.len());
    }
}
