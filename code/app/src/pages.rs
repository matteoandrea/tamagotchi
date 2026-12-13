//! Desenho da segunda tela ("Eu") e do aviso de carinho recebido, tudo em código.

use embedded_graphics::{
    mono_font::{
        MonoTextStyle,
        ascii::{FONT_6X10, FONT_10X20},
    },
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, Line, PrimitiveStyle, Rectangle, RoundedRectangle},
    text::{Alignment, Text},
};
use tamagotchi::message::{Gesture as PetGesture, Phrase};
use ui::{Canvas, Ui, glyphs};

use crate::{
    app::{Battery, Page, Toast},
    layout::{self, Slider},
};

pub(crate) const BG_TOP: Rgb565 = Rgb565::new(5, 8, 12);
pub(crate) const BG_BOTTOM: Rgb565 = Rgb565::new(2, 3, 6);
pub(crate) const PANEL: Rgb565 = Rgb565::new(5, 9, 11);
pub(crate) const TEXT: Rgb565 = Rgb565::new(29, 58, 29);
pub(crate) const DIM: Rgb565 = Rgb565::new(13, 26, 17);
pub(crate) const ENERGY: Rgb565 = Rgb565::new(31, 52, 4);
pub(crate) const FIRE: Rgb565 = Rgb565::new(31, 30, 2);
pub(crate) const FIRE_INNER: Rgb565 = Rgb565::new(31, 55, 6);
pub(crate) const LOVE: Rgb565 = Rgb565::new(31, 14, 20);

pub(crate) fn lerp(a: u8, b: u8, t: i32, max: i32) -> u8 {
    (i32::from(a) + (i32::from(b) - i32::from(a)) * t / max) as u8
}

fn color_of(s: Slider) -> Rgb565 {
    match s {
        Slider::Energy => ENERGY,
        Slider::Fire => FIRE,
        Slider::Love => LOVE,
    }
}

pub(crate) fn text(c: &mut Canvas<'_>, s: &str, at: Point, color: Rgb565, big: bool, align: Alignment) {
    let _ = if big {
        Text::with_alignment(s, at, MonoTextStyle::new(&FONT_10X20, color), align).draw(c)
    } else {
        Text::with_alignment(s, at, MonoTextStyle::new(&FONT_6X10, color), align).draw(c)
    };
}

fn battery_icon(c: &mut Canvas<'_>, b: Battery) {
    let (x, y) = (178, 8);
    let _ = RoundedRectangle::with_equal_corners(
        Rectangle::new(Point::new(x, y), Size::new(22, 11)),
        Size::new(2, 2),
    )
    .into_styled(PrimitiveStyle::with_stroke(DIM, 1))
    .draw(c);
    let _ = Rectangle::new(Point::new(x + 22, y + 3), Size::new(2, 5)).into_styled(PrimitiveStyle::with_fill(DIM)).draw(c);
    let fill = (u32::from(b.percent.min(100)) * 18 / 100).max(1);
    let color = if b.charging {
        ENERGY
    } else if b.percent <= 15 {
        Rgb565::new(31, 10, 6)
    } else {
        Rgb565::new(12, 52, 14)
    };
    let _ = Rectangle::new(Point::new(x + 2, y + 2), Size::new(fill, 7)).into_styled(PrimitiveStyle::with_fill(color)).draw(c);
    let label = if b.charging { format!("{}%+", b.percent) } else { format!("{}%", b.percent) };
    text(c, &label, Point::new(x + 30, y + 9), TEXT, false, Alignment::Left);
}

/// Fundo em degradê vertical das telas de texto.
pub(crate) fn background(c: &mut Canvas<'_>) {
    let h = c.height() as i32;
    for y in 0..h {
        let col = Rgb565::new(
            lerp(BG_TOP.r(), BG_BOTTOM.r(), y, h),
            lerp(BG_TOP.g(), BG_BOTTOM.g(), y, h),
            lerp(BG_TOP.b(), BG_BOTTOM.b(), y, h),
        );
        let _ = Rectangle::new(Point::new(0, y), Size::new(c.width(), 1)).into_styled(PrimitiveStyle::with_fill(col)).draw(c);
    }
}

/// A segunda tela: três barras (⚡ 🔥 💗), bateria e o indicador de página.
pub fn draw_me_page(c: &mut Canvas<'_>, points: [u8; 3], battery: Option<Battery>, dragging: Option<Slider>) {
    // fundo em degradê vertical
    let h = c.height() as i32;
    for y in 0..h {
        let col = Rgb565::new(
            lerp(BG_TOP.r(), BG_BOTTOM.r(), y, h),
            lerp(BG_TOP.g(), BG_BOTTOM.g(), y, h),
            lerp(BG_TOP.b(), BG_BOTTOM.b(), y, h),
        );
        let _ = Rectangle::new(Point::new(0, y), Size::new(c.width(), 1)).into_styled(PrimitiveStyle::with_fill(col)).draw(c);
    }

    text(c, "EU", Point::new(14, 24), TEXT, true, Alignment::Left);
    if let Some(b) = battery {
        battery_icon(c, b);
    }

    for s in Slider::ALL {
        let cx = layout::COLUMN_X[s.index()];
        let pts = points[s.index()];
        let color = color_of(s);

        // ícone
        let icon_c = Point::new(cx, 52);
        match s {
            Slider::Energy => {
                let _ = glyphs::bolt(c, icon_c, 30, color);
            }
            Slider::Fire => {
                let _ = glyphs::flame(c, icon_c, 32, FIRE, FIRE_INNER);
            }
            Slider::Love => {
                let _ = glyphs::heart(c, icon_c, 26, color);
                let _ = glyphs::lock(c, Point::new(cx + 26, 40), 10, DIM);
            }
        }

        // trilho
        let track = Rectangle::new(
            Point::new(cx - layout::BAR_HALF_WIDTH, layout::TRACK_TOP - 3),
            Size::new((layout::BAR_HALF_WIDTH * 2) as u32, (layout::TRACK_BOTTOM - layout::TRACK_TOP + 6) as u32),
        );
        let _ = RoundedRectangle::with_equal_corners(track, Size::new(9, 9))
            .into_styled(embedded_graphics::primitives::PrimitiveStyleBuilder::new().fill_color(PANEL).stroke_color(glyphs::OUTLINE).stroke_width(2).build())
            .draw(c);

        // parte cheia
        let top = layout::y_of_points(pts);
        if pts > 0 {
            let _ = Rectangle::new(
                Point::new(cx - layout::BAR_HALF_WIDTH + 3, top),
                Size::new((layout::BAR_HALF_WIDTH * 2 - 6) as u32, (layout::TRACK_BOTTOM - top) as u32),
            )
            .into_styled(PrimitiveStyle::with_fill(if s.adjustable() { color } else { Rgb565::new(color.r() * 2 / 3, color.g() * 2 / 3, color.b() * 2 / 3) }))
            .draw(c);
        }

        // marcas dos 5 níveis
        for k in 1..5 {
            let y = layout::y_of_points(k * 20);
            let _ = Line::new(Point::new(cx - layout::BAR_HALF_WIDTH + 3, y), Point::new(cx - layout::BAR_HALF_WIDTH + 9, y))
                .into_styled(PrimitiveStyle::with_stroke(BG_TOP, 1))
                .draw(c);
        }

        // puxador
        if s.adjustable() {
            let r = if dragging == Some(s) { 11 } else { 9 };
            let _ = Circle::with_center(Point::new(cx, top.clamp(layout::TRACK_TOP, layout::TRACK_BOTTOM)), (r * 2) as u32)
                .into_styled(embedded_graphics::primitives::PrimitiveStyleBuilder::new().fill_color(TEXT).stroke_color(glyphs::OUTLINE).stroke_width(2).build())
                .draw(c);
        }

        // número e nível
        text(c, &pts.to_string(), Point::new(cx, 226), TEXT, true, Alignment::Center);
        let level = Ui::level(pts);
        for l in 0..5 {
            let on = l < level;
            let _ = Circle::with_center(Point::new(cx - 16 + l as i32 * 8, 212), 5)
                .into_styled(PrimitiveStyle::with_fill(if on { color } else { PANEL }))
                .draw(c);
        }
    }

    page_dots(c, Page::Me);
}

/// Cinco pontinhos no rodapé: em qual página estou.
pub fn page_dots(c: &mut Canvas<'_>, page: Page) {
    for (i, p) in [Page::Pet, Page::Me, Page::Messages, Page::Help, Page::Settings].into_iter().enumerate() {
        let _ = Circle::with_center(Point::new(120 - 28 + i as i32 * 14, 236), 6)
            .into_styled(PrimitiveStyle::with_fill(if p == page { TEXT } else { DIM }))
            .draw(c);
    }
}

/// A quarta tela: o que cada toque faz. (texto à esquerda = o gesto, à direita = o que acontece)
const HELP_ROWS: [(&str, &str, Rgb565); 10] = [
    ("BICHINHO", "", Rgb565::new(31, 14, 20)),
    ("tocar", "cafune", TEXT),
    ("2 toques", "beijo", TEXT),
    ("segurar", "abraco", TEXT),
    ("TELAS", "", Rgb565::new(31, 52, 4)),
    ("deslizar <", "proxima tela", TEXT),
    ("deslizar >", "tela anterior", TEXT),
    ("em EU: arrastar", "muda energia/fogo", TEXT),
    ("em MENSAGEM: tocar", "envia a frase", TEXT),
    ("tecla", "liga/desliga a tela", TEXT),
];

pub fn draw_help_page(c: &mut Canvas<'_>) {
    let h = c.height() as i32;
    for y in 0..h {
        let col = Rgb565::new(
            lerp(BG_TOP.r(), BG_BOTTOM.r(), y, h),
            lerp(BG_TOP.g(), BG_BOTTOM.g(), y, h),
            lerp(BG_TOP.b(), BG_BOTTOM.b(), y, h),
        );
        let _ = Rectangle::new(Point::new(0, y), Size::new(c.width(), 1)).into_styled(PrimitiveStyle::with_fill(col)).draw(c);
    }
    text(c, "AJUDA", Point::new(14, 24), TEXT, true, Alignment::Left);
    let _ = glyphs::heart(c, Point::new(214, 18), 16, LOVE);

    let mut y = 46;
    for (left, right, color) in HELP_ROWS {
        if right.is_empty() {
            // título de grupo
            y += 4;
            text(c, left, Point::new(14, y + 8), color, false, Alignment::Left);
            let _ = Line::new(Point::new(14 + left.len() as i32 * 6 + 6, y + 4), Point::new(226, y + 4))
                .into_styled(PrimitiveStyle::with_stroke(DIM, 1))
                .draw(c);
            y += 14;
        } else {
            text(c, left, Point::new(18, y + 8), color, false, Alignment::Left);
            text(c, right, Point::new(222, y + 8), Rgb565::new(22, 44, 26), false, Alignment::Right);
            y += 17;
        }
    }
    page_dots(c, Page::Help);
}

/// O texto de cada frase em até duas linhas (a fonte só tem ASCII, sem acento).
pub fn phrase_lines(p: Phrase) -> [&'static str; 2] {
    match p {
        Phrase::MissYou => ["Saudade", ""],
        Phrase::LoveYou => ["Te amo", ""],
        Phrase::GoodMorning => ["Bom dia", ""],
        Phrase::GoodNight => ["Boa noite", ""],
        Phrase::ThinkingOfYou => ["Pensando", "em voce"],
        Phrase::CallMe => ["Me liga!", ""],
    }
}

/// A terceira tela: grade de frases prontas. `flash` = a que acabei de mandar.
pub fn draw_messages_page(c: &mut Canvas<'_>, flash: Option<Phrase>, denied: bool) {
    let h = c.height() as i32;
    for y in 0..h {
        let col = Rgb565::new(
            lerp(BG_TOP.r(), BG_BOTTOM.r(), y, h),
            lerp(BG_TOP.g(), BG_BOTTOM.g(), y, h),
            lerp(BG_TOP.b(), BG_BOTTOM.b(), y, h),
        );
        let _ = Rectangle::new(Point::new(0, y), Size::new(c.width(), 1)).into_styled(PrimitiveStyle::with_fill(col)).draw(c);
    }
    text(c, "MENSAGEM", Point::new(14, 24), TEXT, true, Alignment::Left);
    if flash.is_some() {
        text(c, "enviado!", Point::new(226, 24), Rgb565::new(12, 56, 14), true, Alignment::Right);
    } else if denied {
        text(c, "aguarde", Point::new(226, 24), Rgb565::new(31, 22, 10), true, Alignment::Right);
    } else {
        let _ = glyphs::heart(c, Point::new(214, 18), 16, LOVE);
    }

    for (i, phrase) in Phrase::ALL.into_iter().enumerate() {
        let (x, y, w, hh) = layout::phrase_rect(i);
        let sent = flash == Some(phrase);
        let cell = RoundedRectangle::with_equal_corners(Rectangle::new(Point::new(x, y), Size::new(w as u32, hh as u32)), Size::new(12, 12));
        let _ = cell
            .into_styled(
                embedded_graphics::primitives::PrimitiveStyleBuilder::new()
                    .fill_color(if sent { LOVE } else { PANEL })
                    .stroke_color(if sent { TEXT } else { glyphs::OUTLINE })
                    .stroke_width(2)
                    .build(),
            )
            .draw(c);
        let color = if sent { glyphs::OUTLINE } else { TEXT };
        let lines = phrase_lines(phrase);
        let cx = x + w / 2;
        if lines[1].is_empty() {
            text(c, lines[0], Point::new(cx, y + hh / 2 + 7), color, true, Alignment::Center);
        } else {
            text(c, lines[0], Point::new(cx, y + hh / 2 - 3), color, true, Alignment::Center);
            text(c, lines[1], Point::new(cx, y + hh / 2 + 17), color, true, Alignment::Center);
        }
    }
    page_dots(c, Page::Messages);
}

/// Mensagem recebida: cartão grande sobre o bichinho (região 160×160).
pub fn draw_card(c: &mut Canvas<'_>, phrase: Phrase) {
    let w = 148;
    let rect = Rectangle::new(Point::new((c.width() as i32 - w) / 2, 34), Size::new(w as u32, 78));
    let _ = RoundedRectangle::with_equal_corners(rect, Size::new(16, 16))
        .into_styled(embedded_graphics::primitives::PrimitiveStyleBuilder::new().fill_color(Rgb565::new(4, 6, 9)).stroke_color(LOVE).stroke_width(3).build())
        .draw(c);
    let cx = c.width() as i32 / 2;
    let _ = glyphs::heart(c, Point::new(cx, 50), 18, LOVE);
    let lines = phrase_lines(phrase);
    if lines[1].is_empty() {
        text(c, lines[0], Point::new(cx, 98), TEXT, true, Alignment::Center);
    } else {
        text(c, lines[0], Point::new(cx, 88), TEXT, true, Alignment::Center);
        text(c, lines[1], Point::new(cx, 106), TEXT, true, Alignment::Center);
    }
}

/// O aviso sobre o bichinho ("recebi um carinho", "calma"), desenhado na região 160×160.
pub fn draw_toast(c: &mut Canvas<'_>, toast: Toast) {
    let (label, heart) = match toast {
        Toast::Received(PetGesture::Scratch) => ("cafune!".to_string(), LOVE),
        Toast::Received(PetGesture::Hug) => ("abraco!".to_string(), LOVE),
        Toast::Received(PetGesture::Kiss) => ("beijo!".to_string(), LOVE),
        Toast::Tired(secs) => (format!("calma {secs}s"), DIM),
    };
    let w = 144; // cabe "calma 59s" (9 letras de 10 px) ao lado do coração
    let pill = Rectangle::new(Point::new((c.width() as i32 - w) / 2, 126), Size::new(w as u32, 28));
    let _ = RoundedRectangle::with_equal_corners(pill, Size::new(14, 14))
        .into_styled(embedded_graphics::primitives::PrimitiveStyleBuilder::new().fill_color(Rgb565::new(4, 6, 9)).stroke_color(heart).stroke_width(2).build())
        .draw(c);
    let _ = glyphs::heart(c, Point::new(pill.top_left.x + 18, 140), 14, heart);
    text(c, &label, Point::new(pill.top_left.x + 34, 147), TEXT, true, Alignment::Left);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas_bytes_nonblack(buf: &[u8]) -> usize {
        buf.iter().filter(|&&b| b != 0).count()
    }

    #[test]
    fn me_page_draws_inside_240x240_for_all_values() {
        let mut buf = vec![0u8; Canvas::required_len(240, 240)];
        for pts in [[0, 0, 0], [100, 100, 100], [50, 20, 77]] {
            let mut c = Canvas::new(&mut buf, 240, 240);
            draw_me_page(&mut c, pts, Some(Battery { percent: 87, charging: true }), Some(Slider::Fire));
        }
        assert!(canvas_bytes_nonblack(&buf) > 240 * 240); // tela cheia de cor
    }

    #[test]
    fn me_page_changes_when_a_value_changes() {
        let mut a = vec![0u8; Canvas::required_len(240, 240)];
        let mut b = vec![0u8; Canvas::required_len(240, 240)];
        draw_me_page(&mut Canvas::new(&mut a, 240, 240), [30, 30, 30], None, None);
        draw_me_page(&mut Canvas::new(&mut b, 240, 240), [31, 30, 30], None, None);
        assert!(a != b);
    }

    #[test]
    fn toast_draws_for_every_kind() {
        for t in [Toast::Received(PetGesture::Scratch), Toast::Received(PetGesture::Hug), Toast::Received(PetGesture::Kiss), Toast::Tired(42), Toast::Tired(5)] {
            let mut buf = vec![0u8; Canvas::required_len(160, 160)];
            let mut c = Canvas::new(&mut buf, 160, 160);
            draw_toast(&mut c, t);
            assert!(canvas_bytes_nonblack(&buf) > 100);
        }
    }

    #[test]
    fn messages_page_and_card_draw_for_every_phrase() {
        for p in Phrase::ALL {
            let mut buf = vec![0u8; Canvas::required_len(240, 240)];
            draw_messages_page(&mut Canvas::new(&mut buf, 240, 240), Some(p), false);
            draw_messages_page(&mut Canvas::new(&mut buf, 240, 240), None, true);
            assert!(canvas_bytes_nonblack(&buf) > 240 * 240);
            let mut small = vec![0u8; Canvas::required_len(160, 160)];
            draw_card(&mut Canvas::new(&mut small, 160, 160), p);
            assert!(canvas_bytes_nonblack(&small) > 100);
        }
    }

    #[test]
    fn longest_phrase_line_fits_the_button_and_the_card() {
        for p in Phrase::ALL {
            for line in phrase_lines(p) {
                assert!(line.len() as i32 * 10 <= 100, "{line} não cabe no botão (108 px)");
            }
        }
    }

    #[test]
    fn help_page_draws() {
        let mut buf = vec![0u8; Canvas::required_len(240, 240)];
        draw_help_page(&mut Canvas::new(&mut buf, 240, 240));
        assert!(canvas_bytes_nonblack(&buf) > 240 * 240);
    }

    #[test]
    fn help_lines_fit_the_screen_width() {
        for (l, r, _) in HELP_ROWS {
            // esquerda começa em x=18, direita termina em x=222, letra de 6 px, e as duas não podem se encostar
            assert!(18 + l.len() as i32 * 6 + 6 + r.len() as i32 * 6 <= 222, "{l} / {r} não cabem juntos");
        }
    }
}

