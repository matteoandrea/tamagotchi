//! Desenho da tela de ajustes (a lógica de toque está em `settings_ui`). Sem acento: a fonte só tem ASCII.

use std::time::Instant;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Line, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle, RoundedRectangle},
    text::Alignment,
};
use ui::{Canvas, glyphs};

use crate::{
    app::{Battery, Page},
    keyboard::{self, Key, KeyPage},
    pages::{self, DIM, ENERGY, LOVE, PANEL, TEXT, text},
    settings::Settings,
    settings_ui::{self, Confirm, MAX_NETWORKS, MINUS, PLUS, RowKind, RowView, SettingsUi, View},
    wifi::{AccessPoint, WifiState},
};

const DANGER: Rgb565 = Rgb565::new(31, 24, 14);
const DANGER_BG: Rgb565 = Rgb565::new(10, 4, 5);
const OK_GREEN: Rgb565 = Rgb565::new(12, 52, 14);

/// Corta com ".." se passar de `max` letras.
pub fn fit(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(2)).collect();
        out.push_str("..");
        out
    }
}

fn panel(c: &mut Canvas<'_>, x: i32, y: i32, w: i32, h: i32, fill: Rgb565, stroke: Rgb565, radius: u32) {
    let _ = RoundedRectangle::with_equal_corners(Rectangle::new(Point::new(x, y), Size::new(w as u32, h as u32)), Size::new(radius, radius))
        .into_styled(PrimitiveStyleBuilder::new().fill_color(fill).stroke_color(stroke).stroke_width(2).build())
        .draw(c);
}

fn back_arrow(c: &mut Canvas<'_>) {
    let st = PrimitiveStyle::with_stroke(TEXT, 3);
    let _ = Line::new(Point::new(26, 10), Point::new(14, 20)).into_styled(st).draw(c);
    let _ = Line::new(Point::new(14, 20), Point::new(26, 30)).into_styled(st).draw(c);
}

fn title_bar(c: &mut Canvas<'_>, ui: &SettingsUi) {
    back_arrow(c);
    text(c, ui.view().title(), Point::new(40, 27), TEXT, true, Alignment::Left);
    match ui.view() {
        View::Wifi => {
            let busy = ui.scanning();
            panel(c, 190, 8, 44, 26, PANEL, glyphs::OUTLINE, 8);
            text(c, if busy { "..." } else { "busca" }, Point::new(212, 25), if busy { DIM } else { TEXT }, false, Alignment::Center);
        }
        View::Password => {
            if let Some(ap) = ui.target() {
                text(c, &fit(&ap.ssid, 14), Point::new(232, 25), DIM, false, Alignment::Right);
            }
        }
        _ => {}
    }
}

fn simple_row(c: &mut Canvas<'_>, i: usize, r: &RowView) {
    let (x, y, w, h) = settings_ui::row_rect(i);
    let (fill, stroke, label_color) = match (r.kind, r.confirming) {
        (_, true) => (DANGER_BG, DANGER, DANGER),
        (RowKind::Danger, false) => (PANEL, glyphs::OUTLINE, DANGER),
        (RowKind::Info, _) => (BG_FLAT, BG_FLAT, DIM),
        _ => (PANEL, glyphs::OUTLINE, TEXT),
    };
    panel(c, x, y, w, h, fill, stroke, 10);
    let base = y + h / 2 + 7;
    let label = if r.confirming { "Toque de novo!" } else { r.label.as_str() };
    text(c, label, Point::new(x + 10, base), label_color, true, Alignment::Left);
    match r.kind {
        RowKind::Nav => {
            let st = PrimitiveStyle::with_stroke(DIM, 2);
            let (ax, ay) = (x + w - 14, y + h / 2);
            let _ = Line::new(Point::new(ax - 5, ay - 7), Point::new(ax, ay)).into_styled(st).draw(c);
            let _ = Line::new(Point::new(ax, ay), Point::new(ax - 5, ay + 7)).into_styled(st).draw(c);
            if !r.value.is_empty() {
                text(c, &fit(&r.value, 10), Point::new(x + w - 26, base), DIM, true, Alignment::Right);
            }
        }
        RowKind::Cycle | RowKind::Info => {
            text(c, &fit(&r.value, 12), Point::new(x + w - 10, base), if r.kind == RowKind::Info { TEXT } else { ENERGY }, true, Alignment::Right);
        }
        RowKind::Stepper => {
            for (range, glyph) in [(MINUS, "-"), (PLUS, "+")] {
                panel(c, range.0, y + 2, range.1 - range.0, h - 4, glyphs::OUTLINE, glyphs::OUTLINE, 8);
                text(c, glyph, Point::new((range.0 + range.1) / 2, base), TEXT, true, Alignment::Center);
            }
            text(c, &fit(&r.value, 6), Point::new((MINUS.1 + PLUS.0) / 2, base), ENERGY, true, Alignment::Center);
        }
        RowKind::Action | RowKind::Danger => {}
    }
}

/// Cor de fundo para linhas que só informam (some no fundo da tela).
const BG_FLAT: Rgb565 = Rgb565::new(4, 6, 9);

fn signal_bars(c: &mut Canvas<'_>, x: i32, base_y: i32, bars: u8) {
    for k in 0..4i32 {
        let on = k < i32::from(bars);
        let h = 4 + k * 3;
        let _ = Rectangle::new(Point::new(x + k * 6, base_y - h), Size::new(4, h as u32))
            .into_styled(PrimitiveStyle::with_fill(if on { TEXT } else { glyphs::OUTLINE }))
            .draw(c);
    }
}

fn network_row(c: &mut Canvas<'_>, i: usize, ap: &AccessPoint) {
    let (x, y, w, h) = settings_ui::row_rect(i);
    panel(c, x, y, w, h, PANEL, glyphs::OUTLINE, 10);
    text(c, &fit(&ap.ssid, 14), Point::new(x + 10, y + h / 2 + 7), TEXT, true, Alignment::Left);
    signal_bars(c, x + w - 34, y + h - 7, ap.bars());
    if ap.secure {
        let _ = glyphs::lock(c, Point::new(x + w - 48, y + h / 2), 9, DIM);
    }
}

fn wifi_view(c: &mut Canvas<'_>, ui: &SettingsUi, now: Instant) {
    // linha de status
    let (x, y, w, h) = settings_ui::row_rect(0);
    let wifi = &ui.info().wifi;
    let confirming = ui.confirming(now) == Some(Confirm::ForgetWifi);
    let (headline, color) = match (confirming, wifi.state) {
        (true, _) => ("Esquecer? Toque!", DANGER),
        (_, WifiState::NoNetwork) => ("Sem rede gravada", DIM),
        (_, WifiState::Connecting) => ("Conectando...", FIRE_YELLOW),
        (_, WifiState::Connected) => ("Conectado", OK_GREEN),
        (_, WifiState::Failed) => ("Nao conectou", DANGER),
    };
    panel(c, x, y, w, h, if confirming { DANGER_BG } else { PANEL }, if confirming { DANGER } else { glyphs::OUTLINE }, 10);
    text(c, headline, Point::new(x + 10, y + 17), color, true, Alignment::Left);
    let detail = match wifi.state {
        WifiState::NoNetwork => "escolha uma rede abaixo".to_string(),
        WifiState::Connected => format!("{} {}", fit(&wifi.ssid, 16), wifi.ip),
        WifiState::Failed => format!("{} (senha errada?)", fit(&wifi.ssid, 14)),
        WifiState::Connecting => fit(&wifi.ssid, 30),
    };
    text(c, &fit(&detail, 36), Point::new(x + 10, y + 29), DIM, false, Alignment::Left);

    // redes encontradas
    let nets = ui.networks();
    if nets.is_empty() {
        let msg = if ui.scanning() { "Buscando redes..." } else { "Nenhuma rede. Toque busca." };
        text(c, msg, Point::new(120, settings_ui::row_rect(1).1 + 24), DIM, false, Alignment::Center);
    }
    for (k, ap) in nets.iter().take(MAX_NETWORKS).enumerate() {
        network_row(c, k + 1, ap);
    }
}

const FIRE_YELLOW: Rgb565 = Rgb565::new(31, 52, 4);

fn password_view(c: &mut Canvas<'_>, ui: &SettingsUi) {
    let kb = ui.keyboard();
    // campo de texto: mostra o fim, com um traço onde o próximo caractere entra
    panel(c, settings_ui::ROW_X, keyboard::FIELD_Y, settings_ui::ROW_W, keyboard::FIELD_H - 4, PANEL, glyphs::OUTLINE, 8);
    let shown: String = {
        let t = kb.text();
        let skip = t.chars().count().saturating_sub(20);
        t.chars().skip(skip).collect()
    };
    text(c, &format!("{shown}_"), Point::new(settings_ui::ROW_X + 8, keyboard::FIELD_Y + 21), TEXT, true, Alignment::Left);

    let page = kb.page();
    for cell in keyboard::layout(page) {
        let active = match cell.key {
            Key::Shift => page == KeyPage::Upper,
            Key::Ok => kb.can_submit(),
            _ => false,
        };
        let fill = match (cell.key, active) {
            (Key::Ok, true) => OK_GREEN,
            (Key::Ok, false) => BG_FLAT,
            (_, true) => LOVE,
            (Key::Char(_) | Key::Space, _) => PANEL,
            _ => glyphs::OUTLINE,
        };
        panel(c, cell.x + 1, cell.y + 1, cell.w - 2, cell.h - 2, fill, glyphs::OUTLINE, 6);
        let label = keyboard::label(cell.key, page);
        let small = !matches!(cell.key, Key::Char(_) | Key::Backspace);
        let color = if cell.key == Key::Ok && !active { DIM } else if cell.key == Key::Ok { glyphs::OUTLINE } else { TEXT };
        text(c, &label, Point::new(cell.x + cell.w / 2, cell.y + cell.h / 2 + if small { 4 } else { 7 }), color, !small, Alignment::Center);
    }
}

fn uptime_label(min: u32) -> String {
    if min < 60 { format!("{min} min") } else { format!("{} h {:02} min", min / 60, min % 60) }
}

fn info_view(c: &mut Canvas<'_>, ui: &SettingsUi, battery: Option<Battery>) {
    let info = ui.info();
    let wifi = match info.wifi.state {
        WifiState::NoNetwork => "sem rede".to_string(),
        WifiState::Connecting => format!("conectando {}", fit(&info.wifi.ssid, 8)),
        WifiState::Connected => fit(&info.wifi.ssid, 20),
        WifiState::Failed => format!("falhou {}", fit(&info.wifi.ssid, 12)),
    };
    let lines: [(&str, String); 10] = [
        ("Bateria", battery.map_or("?".to_string(), |b| format!("{}%{}", b.percent, if b.charging { " carregando" } else { "" }))),
        ("Wi-Fi", wifi),
        ("Sinal", if info.wifi.state == WifiState::Connected { format!("{} dBm", info.wifi.rssi) } else { "-".into() }),
        ("IP", if info.wifi.ip.is_empty() { "-".into() } else { info.wifi.ip.clone() }),
        ("Broker", if info.broker.is_empty() { "nao configurado".into() } else { fit(&info.broker, 20) }),
        ("MQTT", match info.mqtt { None => "desligado", Some(true) => "conectado", Some(false) => "desconectado" }.into()),
        ("O outro", match info.peer_online { None => "?", Some(true) => "online", Some(false) => "offline" }.into()),
        ("Memoria", format!("{} KB + {} KB", info.free_internal_kb, info.free_psram_kb)),
        ("Ligado ha", uptime_label(info.uptime_min)),
        ("Versao", env!("CARGO_PKG_VERSION").to_string()),
    ];
    for (i, (label, value)) in lines.iter().enumerate() {
        let y = 58 + i as i32 * 17;
        text(c, label, Point::new(14, y), DIM, false, Alignment::Left);
        text(c, &fit(value, 20), Point::new(226, y), TEXT, false, Alignment::Right);
    }
}

/// Desenha a tela de ajustes inteira (240×240).
pub fn draw_settings(c: &mut Canvas<'_>, ui: &SettingsUi, s: &Settings, local_minutes: u32, battery: Option<Battery>, now: Instant) {
    pages::background(c);
    title_bar(c, ui);
    match ui.view() {
        View::Wifi => wifi_view(c, ui, now),
        View::Password => password_view(c, ui),
        View::Info => info_view(c, ui, battery),
        _ => {
            for (i, r) in ui.rows(s, local_minutes, now).iter().enumerate() {
                simple_row(c, i, r);
            }
        }
    }
    if ui.view() != View::Password {
        pages::page_dots(c, Page::Settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        settings_ui::Effect,
        wifi::{SysInfo, WifiStatus},
    };
    use std::time::Duration;

    fn draw(ui: &SettingsUi, s: &Settings) -> Vec<u8> {
        let mut buf = vec![0u8; Canvas::required_len(240, 240)];
        draw_settings(&mut Canvas::new(&mut buf, 240, 240), ui, s, 21 * 60 + 5, Some(Battery { percent: 80, charging: false }), Instant::now());
        buf
    }

    fn walk(ui: &mut SettingsUi, s: &mut Settings, menu_row: usize) {
        let t = Instant::now() + Duration::from_secs(1_000_000);
        ui.open();
        let (x, y, w, h) = settings_ui::row_rect(menu_row);
        ui.tap(x + w / 2, y + h / 2, s, t);
    }

    #[test]
    fn every_screen_draws_something() {
        let mut s = Settings::default();
        let blank = {
            let mut buf = vec![0u8; Canvas::required_len(240, 240)];
            pages::background(&mut Canvas::new(&mut buf, 240, 240));
            buf
        };
        for row in 0..5 {
            let mut ui = SettingsUi::new();
            walk(&mut ui, &mut s, row);
            assert!(draw(&ui, &s) != blank, "a tela {:?} ficou igual ao fundo", ui.view());
        }
        assert!(draw(&SettingsUi::new(), &s) != blank, "menu");
    }

    #[test]
    fn the_wifi_screen_changes_with_the_scan_and_the_status() {
        let mut s = Settings::default();
        let mut ui = SettingsUi::new();
        walk(&mut ui, &mut s, 0);
        let scanning = draw(&ui, &s);
        ui.set_scan(vec![AccessPoint { ssid: "casa".into(), rssi: -50, secure: true }, AccessPoint { ssid: "cafe".into(), rssi: -80, secure: false }]);
        let found = draw(&ui, &s);
        assert!(scanning != found);
        ui.set_info(SysInfo { wifi: WifiStatus { state: WifiState::Connected, ssid: "casa".into(), ip: "192.168.0.7".into(), rssi: -50 }, ..Default::default() });
        assert!(draw(&ui, &s) != found);
    }

    #[test]
    fn the_keyboard_screen_shows_what_was_typed() {
        let mut s = Settings::default();
        let mut ui = SettingsUi::new();
        walk(&mut ui, &mut s, 0);
        ui.set_scan(vec![AccessPoint { ssid: "casa".into(), rssi: -50, secure: true }]);
        let t = Instant::now() + Duration::from_secs(1_000_000);
        let (x, y, w, h) = settings_ui::row_rect(1);
        ui.tap(x + w / 2, y + h / 2, &mut s, t);
        assert_eq!(ui.view(), View::Password);
        let empty = draw(&ui, &s);
        let q = keyboard::layout(KeyPage::Lower).into_iter().find(|c| c.key == Key::Char('q')).unwrap();
        let out = ui.tap(q.x + 3, q.y + 3, &mut s, t);
        assert!(out.contains(&Effect::Vibrate(crate::Haptic::Tap)));
        assert!(draw(&ui, &s) != empty);
    }

    #[test]
    fn fit_cuts_long_text_and_keeps_short_text() {
        assert_eq!(fit("curto", 10), "curto");
        assert_eq!(fit("uma-rede-com-nome-enorme", 10), "uma-rede..");
        assert_eq!(fit("", 3), "");
    }

    #[test]
    fn long_labels_fit_their_rows() {
        let (mut ui, mut s) = (SettingsUi::new(), Settings::default());
        let t = Instant::now();
        for row in [1usize, 2, 4] {
            walk(&mut ui, &mut s, row);
            for r in ui.rows(&s, 0, t) {
                let value = match r.kind {
                    RowKind::Stepper => r.value.len().min(6),
                    _ => r.value.len(),
                };
                let label = if r.confirming { 14 } else { r.label.len() };
                if r.kind == RowKind::Stepper {
                    assert!(r.label.len() as i32 * 10 + 18 <= MINUS.0, "{} bate no botão [-]", r.label);
                }
                assert!((label + value) * 10 <= 224 - 20 - 10, "{} / {} não cabem na linha", r.label, r.value);
            }
        }
    }

    /// Só para olhar: `AMULETO_DUMP=/pasta cargo test dump_screens` grava um PPM por tela.
    #[test]
    fn dump_screens() {
        let Ok(dir) = std::env::var("AMULETO_DUMP") else { return };
        let t = Instant::now() + Duration::from_secs(1_000_000);
        let save = |name: &str, ui: &SettingsUi, s: &Settings| {
            let buf = draw(ui, s);
            let mut ppm = b"P6\n240 240\n255\n".to_vec();
            for px in buf.chunks(2) {
                let v = u16::from_be_bytes([px[0], px[1]]);
                let (r, g, b) = ((v >> 11) & 31, (v >> 5) & 63, v & 31);
                ppm.extend([(r * 255 / 31) as u8, (g * 255 / 63) as u8, (b * 255 / 31) as u8]);
            }
            std::fs::write(format!("{dir}/{name}.ppm"), ppm).unwrap();
        };
        let mut s = Settings::default();
        s.quiet = true;
        let mut ui = SettingsUi::new();
        ui.set_info(SysInfo {
            wifi: WifiStatus { state: WifiState::Connected, ssid: "casa-da-vila".into(), ip: "192.168.0.42".into(), rssi: -52 },
            mqtt: Some(true),
            peer_online: Some(true),
            broker: "abc123.s1.eu.hivemq.cloud".into(),
            free_internal_kb: 140,
            free_psram_kb: 6900,
            uptime_min: 134,
        });
        ui.open();
        save("0-menu", &ui, &s);
        for (i, name) in ["wifi", "tela", "avisos", "info", "avancado"].iter().enumerate() {
            ui.open();
            let (x, y, w, h) = settings_ui::row_rect(i);
            ui.tap(x + w / 2, y + h / 2, &mut s, t);
            if i == 0 {
                ui.set_scan(vec![
                    AccessPoint { ssid: "casa-da-vila".into(), rssi: -50, secure: true },
                    AccessPoint { ssid: "cafe".into(), rssi: -70, secure: false },
                    AccessPoint { ssid: "vizinho-com-nome-bem-comprido".into(), rssi: -82, secure: true },
                ]);
            }
            if i == 4 {
                let (x, y, w, h) = settings_ui::row_rect(0);
                ui.tap(x + w / 2, y + h / 2, &mut s, t);
            }
            save(&format!("{}-{name}", i + 1), &ui, &s);
        }
        ui.open();
        let (x, y, w, h) = settings_ui::row_rect(0);
        ui.tap(x + w / 2, y + h / 2, &mut s, t);
        let (x, y, w, h) = settings_ui::row_rect(1);
        ui.tap(x + w / 2, y + h / 2, &mut s, t);
        for ch in "Minha".chars() {
            let page = ui.keyboard().page();
            let cell = keyboard::layout(page).into_iter().find(|c| c.key == Key::Char(ch.to_ascii_lowercase()) || c.key == Key::Char(ch)).unwrap();
            if ch == 'M' {
                let sh = keyboard::layout(page).into_iter().find(|c| c.key == Key::Shift).unwrap();
                ui.tap(sh.x + 5, sh.y + 5, &mut s, t);
            }
            let cell = keyboard::layout(ui.keyboard().page()).into_iter().find(|c| c.key == Key::Char(ch) || (ch == 'M' && c.key == Key::Char('M'))).unwrap_or(cell);
            ui.tap(cell.x + 5, cell.y + 5, &mut s, t);
        }
        save("6-senha", &ui, &s);
    }
}
