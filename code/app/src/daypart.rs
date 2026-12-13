//! Hora do dia: tinge o cenário (amanhecer, dia, entardecer, noite) e baixa a luz da tela à noite.
//! A hora vem do relógio de calendário (UTC) + o fuso dos ajustes (`Settings::utc_offset_min`).
//! Sem horário de verão: quem muda de hora (Lisboa, por exemplo) acerta o fuso à mão.

use std::time::{SystemTime, UNIX_EPOCH};

use ui::Tint;

/// "+0100" / "-0300" (a saída de `date +%z`) → segundos. `None` se não for nesse formato.
pub fn parse_utc_offset(text: &str) -> Option<i64> {
    let t = text.trim();
    let (sign, digits) = match t.as_bytes().first()? {
        b'+' => (1, &t[1..]),
        b'-' => (-1, &t[1..]),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m): (i64, i64) = (digits[..2].parse().ok()?, digits[2..].parse().ok()?);
    (h <= 14 && m < 60).then_some(sign * (h * 3600 + m * 60))
}

/// Minuto do dia (0..1440) num fuso dado, em segundos a leste do UTC.
pub fn local_minutes_at(wall: SystemTime, offset_secs: i64) -> u32 {
    let secs = match wall.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    ((secs + offset_secs).rem_euclid(86_400) / 60) as u32
}

/// (minuto do dia, fator r, g, b em 1/256, brilho da tela em %)
const KEYFRAMES: [(u32, u16, u16, u16, u8); 8] = [
    (0, 120, 135, 215, 35),     // meia-noite
    (300, 120, 135, 215, 35),   // 05:00 ainda noite
    (390, 245, 190, 170, 60),   // 06:30 amanhecer, luz quente
    (480, 256, 256, 256, 100),  // 08:00 dia
    (1020, 256, 256, 256, 100), // 17:00 dia
    (1110, 256, 176, 140, 70),  // 18:30 entardecer
    (1200, 130, 140, 220, 45),  // 20:00 noite
    (1440, 120, 135, 215, 35),  // volta à meia-noite
];

fn lerp(a: u16, b: u16, t: u32, span: u32) -> u16 {
    (i64::from(a) + (i64::from(b) - i64::from(a)) * i64::from(t) / i64::from(span.max(1))) as u16
}

fn sample(minutes: u32) -> (Tint, u8) {
    // arredonda para blocos de 5 min: o cenário só repinta a cada 5 min
    let m = (minutes.min(1439) / 5) * 5;
    for w in KEYFRAMES.windows(2) {
        let (m0, r0, g0, b0, l0) = w[0];
        let (m1, r1, g1, b1, l1) = w[1];
        if m >= m0 && m <= m1 {
            let t = m - m0;
            let span = m1 - m0;
            return (
                Tint { r: lerp(r0, r1, t, span), g: lerp(g0, g1, t, span), b: lerp(b0, b1, t, span) },
                lerp(u16::from(l0), u16::from(l1), t, span) as u8,
            );
        }
    }
    (Tint::NONE, 100)
}

/// Tingimento do cenário para o minuto do dia.
pub fn tint_for(minutes: u32) -> Tint {
    sample(minutes).0
}

/// Brilho da luz da tela (%) para o minuto do dia.
pub fn brightness_for(minutes: u32) -> u8 {
    sample(minutes).1
}

/// Nome do período, para o log.
pub fn name_of(minutes: u32) -> &'static str {
    match minutes {
        0..=329 => "noite",
        330..=479 => "amanhecer",
        480..=1019 => "dia",
        1020..=1139 => "entardecer",
        _ => "noite",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn utc_offset_text_is_parsed() {
        assert_eq!(parse_utc_offset("+0000\n"), Some(0));
        assert_eq!(parse_utc_offset("-0300"), Some(-3 * 3600));
        assert_eq!(parse_utc_offset("+0530"), Some(5 * 3600 + 1800));
        assert_eq!(parse_utc_offset("0100"), None);
        assert_eq!(parse_utc_offset("+25:00"), None);
        assert_eq!(parse_utc_offset(""), None);
    }

    #[test]
    fn local_time_applies_the_offset() {
        let brasilia = -3 * 3600;
        // 15:00 UTC = 12:00 em Brasília
        let wall = UNIX_EPOCH + Duration::from_secs(15 * 3600 + 86_400 * 20_000);
        assert_eq!(local_minutes_at(wall, brasilia), 12 * 60);
        // 02:00 UTC = 23:00 do dia anterior
        let wall = UNIX_EPOCH + Duration::from_secs(2 * 3600 + 86_400 * 20_000);
        assert_eq!(local_minutes_at(wall, brasilia), 23 * 60);
    }

    #[test]
    fn noon_is_untinted_and_bright() {
        assert!(tint_for(12 * 60).is_none());
        assert_eq!(brightness_for(12 * 60), 100);
    }

    #[test]
    fn night_is_darker_bluer_and_dimmer() {
        let t = tint_for(2 * 60);
        assert!(t.r < 256 && t.b > t.r);
        assert!(brightness_for(2 * 60) < 50);
        let (a, b) = (tint_for(23 * 60 + 59), tint_for(0));
        assert!(a.r.abs_diff(b.r) <= 2 && a.g.abs_diff(b.g) <= 2 && a.b.abs_diff(b.b) <= 2, "a meia-noite fecha o ciclo sem salto");
    }

    #[test]
    fn dusk_is_warm_and_transitions_are_gradual() {
        let dusk = tint_for(18 * 60 + 30);
        assert!(dusk.r > dusk.b);
        let a = tint_for(17 * 60 + 30);
        let b = tint_for(18 * 60);
        assert!(a.g >= b.g && b.g >= dusk.g, "escurece aos poucos");
    }

    #[test]
    fn tint_only_changes_every_five_minutes() {
        assert_eq!(tint_for(18 * 60), tint_for(18 * 60 + 4));
        assert_ne!(tint_for(18 * 60), tint_for(18 * 60 + 35));
    }

    #[test]
    fn every_minute_of_the_day_has_a_valid_tint() {
        for m in 0..1440 {
            let t = tint_for(m);
            assert!(t.r <= 256 && t.g <= 256 && t.b <= 256);
        }
    }
}
