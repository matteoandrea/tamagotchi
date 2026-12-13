//! Onde as coisas ficam na segunda tela ("Eu"). Usado para desenhar e para saber onde o dedo caiu.

use tamagotchi::message::Phrase;

/// Os três status, na ordem das colunas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Energy,
    Fire,
    Love,
}

impl Slider {
    pub const ALL: [Slider; 3] = [Slider::Energy, Slider::Fire, Slider::Love];

    pub fn index(self) -> usize {
        match self {
            Slider::Energy => 0,
            Slider::Fire => 1,
            Slider::Love => 2,
        }
    }

    /// O ⚡ e o 🔥 são meus; o 💗 só o outro altera.
    pub fn adjustable(self) -> bool {
        self != Slider::Love
    }
}

/// Centro x de cada coluna (⚡, 🔥, 💗).
pub const COLUMN_X: [i32; 3] = [48, 120, 192];
pub const BAR_HALF_WIDTH: i32 = 16;
pub const TRACK_TOP: i32 = 80;
pub const TRACK_BOTTOM: i32 = 200;
/// Faixa vertical em que o dedo conta como "na barra" (a coluna é a mais próxima, sem folga lateral).
const HIT_TOP: i32 = 64;
const HIT_BOTTOM: i32 = 214;

/// Qual barra o dedo pegou: a coluna mais próxima em x (a tela inteira é dividida em 3 faixas),
/// desde que o dedo esteja na altura das barras. `None` se caiu em cima ou embaixo delas.
pub fn slider_at(x: i32, y: i32) -> Option<Slider> {
    if !(HIT_TOP..=HIT_BOTTOM).contains(&y) {
        return None;
    }
    Slider::ALL.into_iter().min_by_key(|s| (x - COLUMN_X[s.index()]).abs())
}

/// Altura do dedo → pontos 0–100 (embaixo = 0, em cima = 100). Fora da barra, vira 0 ou 100.
pub fn points_at_y(y: i32) -> u8 {
    let span = TRACK_BOTTOM - TRACK_TOP;
    ((TRACK_BOTTOM - y) * 100 / span).clamp(0, 100) as u8
}

/// Pontos → y do topo da parte cheia.
pub fn y_of_points(points: u8) -> i32 {
    let span = TRACK_BOTTOM - TRACK_TOP;
    TRACK_BOTTOM - i32::from(points.min(100)) * span / 100
}

/// Grade de frases (2 colunas × 3 linhas) da página de mensagens: (x, y, largura, altura) de cada célula.
pub fn phrase_rect(index: usize) -> (i32, i32, i32, i32) {
    let (col, row) = ((index % 2) as i32, (index / 2) as i32);
    (8 + col * 116, 40 + row * 62, 108, 56)
}

/// Qual frase está sob o dedo (ou `None`).
pub fn phrase_at(x: i32, y: i32) -> Option<Phrase> {
    Phrase::ALL.into_iter().enumerate().find_map(|(i, p)| {
        let (rx, ry, w, h) = phrase_rect(i);
        ((rx..rx + w).contains(&x) && (ry..ry + h).contains(&y)).then_some(p)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_follow_the_finger_height_and_clamp() {
        assert_eq!(points_at_y(TRACK_BOTTOM), 0);
        assert_eq!(points_at_y(TRACK_TOP), 100);
        assert_eq!(points_at_y((TRACK_TOP + TRACK_BOTTOM) / 2), 50);
        assert_eq!(points_at_y(0), 100);
        assert_eq!(points_at_y(239), 0);
    }

    #[test]
    fn y_and_points_are_inverse_enough() {
        for p in [0u8, 20, 50, 80, 100] {
            assert_eq!(points_at_y(y_of_points(p)), p);
        }
    }

    #[test]
    fn hit_test_finds_the_column_or_nothing() {
        assert_eq!(slider_at(48, 120), Some(Slider::Energy));
        assert_eq!(slider_at(120, 100), Some(Slider::Fire));
        assert_eq!(slider_at(192, 150), Some(Slider::Love));
        assert_eq!(slider_at(0, 120), Some(Slider::Energy), "borda esquerda ainda é o ⚡");
        assert_eq!(slider_at(84, 120), Some(Slider::Energy), "entre as colunas vale a mais próxima");
        assert_eq!(slider_at(90, 120), Some(Slider::Fire));
        assert_eq!(slider_at(239, 120), Some(Slider::Love));
        assert_eq!(slider_at(48, 20), None, "em cima das barras");
        assert_eq!(slider_at(48, 230), None, "embaixo das barras");
    }

    #[test]
    fn only_energy_and_fire_are_adjustable() {
        assert!(Slider::Energy.adjustable() && Slider::Fire.adjustable() && !Slider::Love.adjustable());
    }

    #[test]
    fn phrase_grid_hits_each_cell_and_misses_the_gaps() {
        for (i, p) in Phrase::ALL.into_iter().enumerate() {
            let (x, y, w, h) = phrase_rect(i);
            assert_eq!(phrase_at(x + w / 2, y + h / 2), Some(p));
            assert!(x + w <= 240 && y + h <= 232, "cabe na tela");
        }
        assert_eq!(phrase_at(120, 60), None, "vão entre as colunas");
        assert_eq!(phrase_at(50, 10), None, "título");
    }
}

