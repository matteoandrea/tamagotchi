//! A tela de ajustes: o que cada linha faz quando tocada. Sem desenho (veja `settings_draw`)
//! e sem hardware: o que precisa do mundo de fora sai como `Effect`, que o `App` traduz em `Action`.
//!
//! ```text
//!  Menu ─┬─ Wi-Fi ── (toque numa rede) ── Senha (teclado)
//!        ├─ Tela e hora        tempo de tela, brilho, cenário, fuso
//!        ├─ Avisos             vibração, horário de silêncio, testar
//!        ├─ Informacoes        bateria, rede, memória (só leitura)
//!        └─ Avancado           recomeçar o bichinho, restaurar ajustes, reiniciar
//! ```
//! Voltar: a seta no canto, ou deslizar para a direita (menos no teclado, onde um deslize
//! sem querer jogaria fora a senha digitada).

use std::time::{Duration, Instant};

use crate::{
    app::Haptic,
    keyboard::{self, Keyboard, Outcome},
    settings::{HapticMode, Settings},
    wifi::{AccessPoint, SysInfo, WifiState},
};

pub const ROW_TOP: i32 = 44;
pub const ROW_H: i32 = 36;
pub const ROW_X: i32 = 8;
pub const ROW_W: i32 = 224;
/// A "seta de voltar" ocupa o canto de cima à esquerda; o "buscar de novo", o da direita.
pub const BACK_W: i32 = 56;
pub const TITLE_H: i32 = 40;
pub const REFRESH_X: i32 = 184;
/// Faixas dos botões [-] e [+] das linhas com ajuste fino.
pub const MINUS: (i32, i32) = (96, 132);
pub const PLUS: (i32, i32) = (196, 232);
/// Quantas redes cabem na lista (a primeira linha é o status).
pub const MAX_NETWORKS: usize = 4;
/// Quanto tempo a pergunta "tem certeza?" espera o segundo toque.
pub const CONFIRM_TIME: Duration = Duration::from_secs(3);
/// Se a busca de redes não responder neste tempo, desiste (o firmware pode ter travado ou nem existir).
pub const SCAN_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Menu,
    Display,
    Alerts,
    Wifi,
    Password,
    Info,
    Advanced,
}

impl View {
    pub fn title(self) -> &'static str {
        match self {
            View::Menu => "AJUSTES",
            View::Display => "TELA E HORA",
            View::Alerts => "AVISOS",
            View::Wifi => "WI-FI",
            View::Password => "SENHA",
            View::Info => "INFORMACOES",
            View::Advanced => "AVANCADO",
        }
    }
}

/// O que pede um segundo toque antes de acontecer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirm {
    ForgetWifi,
    ResetPet,
    FactoryReset,
    Restart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scan {
    Idle,
    Scanning(Instant),
}

/// O que a tela de ajustes pede ao resto do aparelho.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Um ajuste mudou: gravar e aplicar.
    SettingsChanged,
    /// Retorno tátil de um toque (respeita o ajuste de vibração).
    Vibrate(Haptic),
    /// Vibra de qualquer jeito (o botão "testar").
    ForceVibrate(Haptic),
    WifiScan,
    WifiConnect { ssid: String, password: String },
    WifiForget,
    ResetPet,
    FactoryReset,
    Restart,
    /// Voltar do menu: a próxima tela é a de ajuda.
    LeaveToHelp,
}

/// Como uma linha se comporta (e como é desenhada).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// Leva a outra tela.
    Nav,
    /// Cada toque troca para a próxima opção.
    Cycle,
    /// Botões [-] e [+].
    Stepper,
    /// Faz algo ao tocar.
    Action,
    /// Faz algo perigoso: pede segundo toque.
    Danger,
    /// Só mostra.
    Info,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub label: String,
    pub value: String,
    pub kind: RowKind,
    /// Esperando o segundo toque.
    pub confirming: bool,
}

fn row(label: &str, value: impl Into<String>, kind: RowKind) -> RowView {
    RowView { label: label.into(), value: value.into(), kind, confirming: false }
}

pub fn utc_label(offset_min: i16) -> String {
    let (sign, abs) = if offset_min < 0 { ('-', -i32::from(offset_min)) } else { ('+', i32::from(offset_min)) };
    match (abs / 60, abs % 60) {
        (0, 0) => "0".into(),
        (h, 0) => format!("{sign}{h}"),
        (h, m) => format!("{sign}{h}:{m:02}"),
    }
}

/// Hora cheia (0–23) em 12 horas: "12 AM" (meia-noite), "7 AM", "12 PM" (meio-dia), "10 PM".
pub fn hour_label(hour: u8) -> String {
    let h = hour % 24;
    format!("{} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" })
}

/// Minuto do dia (0–1439) em 12 horas: "9:05 PM".
pub fn clock_label(minutes: u32) -> String {
    let m = minutes % 1440;
    let h = m / 60;
    format!("{}:{:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, m % 60, if h < 12 { "AM" } else { "PM" })
}

pub fn haptic_mode_label(m: HapticMode) -> &'static str {
    match m {
        HapticMode::All => "tudo",
        HapticMode::ReceiveOnly => "so receber",
        HapticMode::Off => "desligada",
    }
}

pub fn row_rect(i: usize) -> (i32, i32, i32, i32) {
    (ROW_X, ROW_TOP + i as i32 * ROW_H, ROW_W, ROW_H - 4)
}

fn row_at(x: i32, y: i32, count: usize) -> Option<usize> {
    if !(ROW_X..ROW_X + ROW_W).contains(&x) || y < ROW_TOP {
        return None;
    }
    let i = ((y - ROW_TOP) / ROW_H) as usize;
    let inside = (y - ROW_TOP) % ROW_H < ROW_H - 4; // o vão entre linhas não vale
    (i < count && inside).then_some(i)
}

/// -1, +1 ou nada, conforme o dedo caiu no [-] ou no [+].
fn stepper_delta(x: i32) -> Option<i16> {
    if (MINUS.0..MINUS.1).contains(&x) {
        Some(-1)
    } else if (PLUS.0..PLUS.1).contains(&x) {
        Some(1)
    } else {
        None
    }
}

pub struct SettingsUi {
    view: View,
    confirm: Option<(Confirm, Instant)>,
    scan: Scan,
    networks: Vec<AccessPoint>,
    target: Option<AccessPoint>,
    keyboard: Keyboard,
    info: SysInfo,
    dirty: bool,
}

impl Default for SettingsUi {
    fn default() -> Self {
        Self::new()
    }
}

impl SettingsUi {
    pub fn new() -> Self {
        Self {
            view: View::Menu,
            confirm: None,
            scan: Scan::Idle,
            networks: Vec::new(),
            target: None,
            keyboard: Keyboard::new(8),
            info: SysInfo::default(),
            dirty: true,
        }
    }

    pub fn view(&self) -> View {
        self.view
    }

    pub fn info(&self) -> &SysInfo {
        &self.info
    }

    pub fn networks(&self) -> &[AccessPoint] {
        &self.networks
    }

    pub fn scanning(&self) -> bool {
        matches!(self.scan, Scan::Scanning(_))
    }

    pub fn target(&self) -> Option<&AccessPoint> {
        self.target.as_ref()
    }

    pub fn keyboard(&self) -> &Keyboard {
        &self.keyboard
    }

    /// Quem está esperando o segundo toque agora.
    pub fn confirming(&self, now: Instant) -> Option<Confirm> {
        self.confirm.filter(|(_, until)| now < *until).map(|(c, _)| c)
    }

    /// Precisa redesenhar? (limpa a marca)
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Entrou na tela de ajustes (vindo da ajuda): começa do menu.
    pub fn open(&mut self) {
        self.view = View::Menu;
        self.confirm = None;
        self.target = None;
        self.dirty = true;
    }

    pub fn set_info(&mut self, info: SysInfo) {
        if self.info != info {
            self.info = info;
            self.dirty = true;
        }
    }

    pub fn set_scan(&mut self, found: Vec<AccessPoint>) {
        self.networks = crate::wifi::tidy_scan(found, MAX_NETWORKS);
        self.scan = Scan::Idle;
        self.dirty = true;
    }

    /// Chame a cada passo do laço: vence a pergunta "tem certeza?" e a busca que não respondeu.
    pub fn tick(&mut self, now: Instant) {
        if self.confirm.is_some_and(|(_, until)| now >= until) {
            self.confirm = None;
            self.dirty = true;
        }
        if let Scan::Scanning(since) = self.scan {
            if now.saturating_duration_since(since) >= SCAN_TIMEOUT {
                self.scan = Scan::Idle;
                self.dirty = true;
            }
        }
    }

    /// Deslizou para a direita ou tocou na seta: volta um nível. O teclado só volta pela seta.
    pub fn swipe_back(&mut self) -> Vec<Effect> {
        if self.view == View::Password {
            return Vec::new();
        }
        self.back()
    }

    pub fn back(&mut self) -> Vec<Effect> {
        self.confirm = None;
        self.dirty = true;
        match self.view {
            View::Menu => vec![Effect::LeaveToHelp],
            View::Password => {
                self.view = View::Wifi;
                self.target = None;
                Vec::new()
            }
            _ => {
                self.view = View::Menu;
                Vec::new()
            }
        }
    }

    /// As linhas simples de cada tela. (Wi-Fi, senha e informações desenham por conta própria.)
    pub fn rows(&self, s: &Settings, local_minutes: u32, now: Instant) -> Vec<RowView> {
        let confirming = self.confirming(now);
        let danger = |label: &str, kind: Confirm| {
            let mut r = row(label, "", RowKind::Danger);
            r.confirming = confirming == Some(kind);
            r
        };
        match self.view {
            View::Menu => {
                let wifi = match self.info.wifi.state {
                    WifiState::NoNetwork => "sem rede".to_string(),
                    _ => self.info.wifi.ssid.clone(),
                };
                vec![
                    row("Wi-Fi", wifi, RowKind::Nav),
                    row("Tela e hora", "", RowKind::Nav),
                    row("Avisos", "", RowKind::Nav),
                    row("Informacoes", "", RowKind::Nav),
                    row("Avancado", "", RowKind::Nav),
                ]
            }
            View::Display => vec![
                row("Tempo de tela", format!("{} s", s.screen_secs), RowKind::Cycle),
                row("Brilho", if s.brightness == 0 { "auto".to_string() } else { format!("{}%", s.brightness) }, RowKind::Cycle),
                row("Cenario", if s.scenery_by_time { "pela hora" } else { "sempre dia" }, RowKind::Cycle),
                row("Fuso", utc_label(s.utc_offset_min), RowKind::Stepper),
                row("Agora", clock_label(local_minutes), RowKind::Info),
            ],
            View::Alerts => vec![
                row("Vibracao", haptic_mode_label(s.haptics), RowKind::Cycle),
                row("Silencio", if s.quiet { "ligado" } else { "desligado" }, RowKind::Cycle),
                row("Inicio", hour_label(s.quiet_from), RowKind::Stepper),
                row("Fim", hour_label(s.quiet_to), RowKind::Stepper),
                row("Testar vibracao", "", RowKind::Action),
            ],
            View::Advanced => vec![
                danger("Recomecar bichinho", Confirm::ResetPet),
                danger("Restaurar ajustes", Confirm::FactoryReset),
                danger("Reiniciar relogio", Confirm::Restart),
            ],
            View::Wifi | View::Password | View::Info => Vec::new(),
        }
    }

    /// Um toque em (x, y). `s` é alterado aqui; quem chama grava e aplica quando vier `SettingsChanged`.
    pub fn tap(&mut self, x: i32, y: i32, s: &mut Settings, now: Instant) -> Vec<Effect> {
        if y < TITLE_H {
            return self.tap_title(x, now);
        }
        match self.view {
            View::Menu => self.tap_menu(x, y, now),
            View::Display | View::Alerts => self.tap_settings_row(x, y, s),
            View::Wifi => self.tap_wifi(x, y, now),
            View::Password => self.tap_password(x, y),
            View::Advanced => self.tap_advanced(x, y, now),
            View::Info => Vec::new(),
        }
    }

    fn tap_title(&mut self, x: i32, now: Instant) -> Vec<Effect> {
        if x < BACK_W {
            let mut out = self.back();
            out.insert(0, Effect::Vibrate(Haptic::Tap));
            return out;
        }
        if self.view == View::Wifi && x >= REFRESH_X {
            return self.start_scan(now);
        }
        Vec::new()
    }

    fn start_scan(&mut self, now: Instant) -> Vec<Effect> {
        self.scan = Scan::Scanning(now);
        self.dirty = true;
        vec![Effect::Vibrate(Haptic::Tap), Effect::WifiScan]
    }

    fn tap_menu(&mut self, x: i32, y: i32, now: Instant) -> Vec<Effect> {
        let Some(i) = row_at(x, y, 5) else { return Vec::new() };
        self.dirty = true;
        let mut out = vec![Effect::Vibrate(Haptic::Tap)];
        self.view = match i {
            0 => View::Wifi,
            1 => View::Display,
            2 => View::Alerts,
            3 => View::Info,
            _ => View::Advanced,
        };
        if self.view == View::Wifi {
            out.extend(self.start_scan(now).into_iter().skip(1)); // só o WifiScan (a vibração já está)
        }
        out
    }

    fn tap_settings_row(&mut self, x: i32, y: i32, s: &mut Settings) -> Vec<Effect> {
        let Some(i) = row_at(x, y, 5) else { return Vec::new() };
        let mut changed = true;
        let mut out = Vec::new();
        match (self.view, i) {
            (View::Display, 0) => s.next_screen_secs(),
            (View::Display, 1) => s.next_brightness(),
            (View::Display, 2) => s.scenery_by_time = !s.scenery_by_time,
            (View::Display, 3) => match stepper_delta(x) {
                Some(d) => s.step_utc_hours(d),
                None => changed = false,
            },
            (View::Alerts, 0) => s.haptics = s.haptics.next(),
            (View::Alerts, 1) => s.quiet = !s.quiet,
            (View::Alerts, 2) => match stepper_delta(x) {
                Some(d) => s.quiet_from = Settings::step_hour(s.quiet_from, d as i8),
                None => changed = false,
            },
            (View::Alerts, 3) => match stepper_delta(x) {
                Some(d) => s.quiet_to = Settings::step_hour(s.quiet_to, d as i8),
                None => changed = false,
            },
            (View::Alerts, 4) => {
                out.push(Effect::ForceVibrate(Haptic::Received));
                changed = false;
            }
            _ => changed = false,
        }
        if changed {
            self.dirty = true;
            out.push(Effect::SettingsChanged);
            out.push(Effect::Vibrate(Haptic::Tap));
        }
        out
    }

    fn tap_wifi(&mut self, x: i32, y: i32, now: Instant) -> Vec<Effect> {
        let Some(i) = row_at(x, y, 1 + MAX_NETWORKS) else { return Vec::new() };
        if i == 0 {
            // a linha de status: esquecer a rede gravada (com segundo toque)
            if self.info.wifi.state == WifiState::NoNetwork {
                return Vec::new();
            }
            return self.ask(Confirm::ForgetWifi, now, |_| vec![Effect::WifiForget]);
        }
        let Some(ap) = self.networks.get(i - 1).cloned() else { return Vec::new() };
        self.confirm = None;
        self.dirty = true;
        if ap.secure {
            self.keyboard = Keyboard::new(8);
            self.target = Some(ap);
            self.view = View::Password;
            vec![Effect::Vibrate(Haptic::Tap)]
        } else {
            vec![Effect::Vibrate(Haptic::Tap), Effect::WifiConnect { ssid: ap.ssid, password: String::new() }]
        }
    }

    fn tap_password(&mut self, x: i32, y: i32) -> Vec<Effect> {
        let Some(outcome) = self.keyboard.tap(x, y) else { return Vec::new() };
        self.dirty = true;
        let mut out = vec![Effect::Vibrate(Haptic::Tap)];
        if outcome == Outcome::Submit {
            if let Some(ap) = self.target.take() {
                out.push(Effect::WifiConnect { ssid: ap.ssid, password: self.keyboard.text().to_string() });
            }
            self.keyboard = Keyboard::new(8); // a senha não fica na memória da tela
            self.view = View::Wifi;
        }
        out
    }

    fn tap_advanced(&mut self, x: i32, y: i32, now: Instant) -> Vec<Effect> {
        match row_at(x, y, 3) {
            Some(0) => self.ask(Confirm::ResetPet, now, |_| vec![Effect::ResetPet]),
            Some(1) => self.ask(Confirm::FactoryReset, now, |_| vec![Effect::FactoryReset]),
            Some(2) => self.ask(Confirm::Restart, now, |_| vec![Effect::Restart]),
            _ => Vec::new(),
        }
    }

    /// Primeiro toque: pergunta. Segundo toque (em até 3 s) na mesma linha: executa.
    fn ask(&mut self, what: Confirm, now: Instant, then: impl FnOnce(Confirm) -> Vec<Effect>) -> Vec<Effect> {
        self.dirty = true;
        if self.confirming(now) == Some(what) {
            self.confirm = None;
            let mut out = vec![Effect::Vibrate(Haptic::Tap)];
            out.extend(then(what));
            out
        } else {
            self.confirm = Some((what, now + CONFIRM_TIME));
            vec![Effect::Vibrate(Haptic::Denied)]
        }
    }
}

/// Posição do campo de texto do teclado (para o desenho).
pub const FIELD: (i32, i32) = (ROW_X, keyboard::FIELD_Y);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        keyboard::{Key, KeyPage},
        wifi::WifiStatus,
    };

    fn now() -> Instant {
        Instant::now() + Duration::from_secs(1_000_000)
    }

    fn row_xy(i: usize) -> (i32, i32) {
        let (x, y, w, h) = row_rect(i);
        (x + w / 2, y + h / 2)
    }

    fn tap_row(ui: &mut SettingsUi, s: &mut Settings, i: usize, t: Instant) -> Vec<Effect> {
        let (x, y) = row_xy(i);
        ui.tap(x, y, s, t)
    }

    fn goto(ui: &mut SettingsUi, s: &mut Settings, menu_row: usize, t: Instant) {
        ui.open();
        tap_row(ui, s, menu_row, t);
    }

    fn ap(ssid: &str, rssi: i8, secure: bool) -> AccessPoint {
        AccessPoint { ssid: ssid.into(), rssi, secure }
    }

    #[test]
    fn menu_rows_open_their_screens() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        for (row, view) in [(0, View::Wifi), (1, View::Display), (2, View::Alerts), (3, View::Info), (4, View::Advanced)] {
            goto(&mut ui, &mut s, row, t);
            assert_eq!(ui.view(), view);
        }
    }

    #[test]
    fn opening_wifi_starts_a_scan_once() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        ui.open();
        let out = tap_row(&mut ui, &mut s, 0, t);
        assert_eq!(out.iter().filter(|e| **e == Effect::WifiScan).count(), 1);
        assert!(ui.scanning());
        ui.set_scan(vec![ap("casa", -50, true)]);
        assert!(!ui.scanning());
        assert_eq!(ui.networks().len(), 1);
    }

    #[test]
    fn back_arrow_and_swipe_go_up_one_level_and_the_menu_leaves_to_help() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 1, t);
        let out = ui.tap(20, 20, &mut s, t);
        assert_eq!(ui.view(), View::Menu);
        assert!(!out.contains(&Effect::LeaveToHelp));
        goto(&mut ui, &mut s, 2, t);
        assert!(ui.swipe_back().is_empty());
        assert_eq!(ui.view(), View::Menu);
        assert_eq!(ui.swipe_back(), vec![Effect::LeaveToHelp]);
    }

    #[test]
    fn display_rows_cycle_values_and_report_a_change() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 1, t);
        let out = tap_row(&mut ui, &mut s, 0, t);
        assert_eq!(s.screen_secs, 60);
        assert!(out.contains(&Effect::SettingsChanged));
        tap_row(&mut ui, &mut s, 1, t);
        assert_eq!(s.brightness, 25);
        tap_row(&mut ui, &mut s, 2, t);
        assert!(!s.scenery_by_time);
    }

    #[test]
    fn utc_stepper_only_reacts_to_the_minus_and_plus_buttons() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 1, t);
        let (_, y) = row_xy(3);
        assert!(ui.tap(20, y, &mut s, t).is_empty(), "no nome da linha: nada");
        assert!(ui.tap(160, y, &mut s, t).is_empty(), "no valor: nada");
        assert_eq!(s.utc_offset_min, 0);
        ui.tap(110, y, &mut s, t);
        assert_eq!(s.utc_offset_min, -60);
        ui.tap(210, y, &mut s, t);
        ui.tap(210, y, &mut s, t);
        assert_eq!(s.utc_offset_min, 60);
    }

    #[test]
    fn hours_use_am_and_pm_with_noon_and_midnight_as_12() {
        assert_eq!(hour_label(0), "12 AM");
        assert_eq!(hour_label(7), "7 AM");
        assert_eq!(hour_label(12), "12 PM");
        assert_eq!(hour_label(13), "1 PM");
        assert_eq!(hour_label(22), "10 PM");
        assert_eq!(hour_label(23), "11 PM");
        assert_eq!(clock_label(0), "12:00 AM");
        assert_eq!(clock_label(5), "12:05 AM");
        assert_eq!(clock_label(12 * 60), "12:00 PM");
        assert_eq!(clock_label(12 * 60 + 30), "12:30 PM");
        assert_eq!(clock_label(23 * 60 + 59), "11:59 PM");
        assert_eq!(clock_label(9 * 60 + 7), "9:07 AM");
    }

    #[test]
    fn rows_show_the_current_values() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        s.utc_offset_min = -180;
        goto(&mut ui, &mut s, 1, t);
        let rows = ui.rows(&s, 21 * 60 + 5, t);
        assert_eq!(rows[0].value, "25 s");
        assert_eq!(rows[1].value, "auto");
        assert_eq!(rows[3].value, "-3");
        assert_eq!(rows[4].value, "9:05 PM");
        assert_eq!(utc_label(0), "0");
        assert_eq!(utc_label(60), "+1");
        assert_eq!(utc_label(330), "+5:30");
        assert_eq!(utc_label(-210), "-3:30");
    }

    #[test]
    fn alerts_screen_changes_haptics_quiet_hours_and_tests_the_motor() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 2, t);
        tap_row(&mut ui, &mut s, 0, t);
        assert_eq!(s.haptics, HapticMode::ReceiveOnly);
        tap_row(&mut ui, &mut s, 1, t);
        assert!(s.quiet);
        let (_, y) = row_xy(2);
        ui.tap(110, y, &mut s, t); // começa 22 → 21
        assert_eq!(s.quiet_from, 21);
        let (_, y) = row_xy(3);
        ui.tap(210, y, &mut s, t); // termina 7 → 8
        assert_eq!(s.quiet_to, 8);
        let out = tap_row(&mut ui, &mut s, 4, t);
        assert_eq!(out, vec![Effect::ForceVibrate(Haptic::Received)], "testar não muda ajuste nenhum");
    }

    #[test]
    fn dangerous_rows_need_a_second_tap_within_three_seconds() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 4, t);
        let first = tap_row(&mut ui, &mut s, 0, t);
        assert!(!first.contains(&Effect::ResetPet), "o primeiro toque só pergunta");
        assert_eq!(ui.confirming(t), Some(Confirm::ResetPet));
        assert!(ui.rows(&s, 0, t)[0].confirming);
        let second = tap_row(&mut ui, &mut s, 0, t + Duration::from_secs(1));
        assert!(second.contains(&Effect::ResetPet));
        assert_eq!(ui.confirming(t + Duration::from_secs(1)), None);
    }

    #[test]
    fn the_question_expires_and_another_row_does_not_inherit_it() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 4, t);
        tap_row(&mut ui, &mut s, 0, t);
        let late = tap_row(&mut ui, &mut s, 0, t + Duration::from_secs(4));
        assert!(!late.contains(&Effect::ResetPet), "passou de 3 s: pergunta de novo");
        let other = tap_row(&mut ui, &mut s, 2, t + Duration::from_secs(5));
        assert!(!other.contains(&Effect::Restart), "reiniciar não herda o toque do outro");
        ui.tick(t + Duration::from_secs(9));
        assert_eq!(ui.confirming(t + Duration::from_secs(9)), None);
    }

    #[test]
    fn each_dangerous_row_asks_for_its_own_effect() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 4, t);
        for (i, want) in [(1, Effect::FactoryReset), (2, Effect::Restart)] {
            tap_row(&mut ui, &mut s, i, t);
            assert!(tap_row(&mut ui, &mut s, i, t).contains(&want));
        }
    }

    #[test]
    fn tapping_a_secured_network_opens_the_keyboard_and_ok_connects() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 0, t);
        ui.set_scan(vec![ap("casa", -50, true), ap("cafe", -70, false)]);
        tap_row(&mut ui, &mut s, 1, t);
        assert_eq!(ui.view(), View::Password);
        assert_eq!(ui.target().map(|a| a.ssid.as_str()), Some("casa"));
        for ch in "senhasegura".chars() {
            let c = crate::keyboard::layout(ui.keyboard().page()).into_iter().find(|c| c.key == Key::Char(ch)).unwrap();
            ui.tap(c.x + c.w / 2, c.y + c.h / 2, &mut s, t);
        }
        assert_eq!(ui.keyboard().text(), "senhasegura");
        let ok = crate::keyboard::layout(KeyPage::Lower).into_iter().find(|c| c.key == Key::Ok).unwrap();
        let out = ui.tap(ok.x + 5, ok.y + 5, &mut s, t);
        assert!(out.contains(&Effect::WifiConnect { ssid: "casa".into(), password: "senhasegura".into() }));
        assert_eq!(ui.view(), View::Wifi);
        assert_eq!(ui.keyboard().text(), "", "a senha some da memória da tela");
    }

    #[test]
    fn ok_with_a_short_password_does_not_connect() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 0, t);
        ui.set_scan(vec![ap("casa", -50, true)]);
        tap_row(&mut ui, &mut s, 1, t);
        let ok = crate::keyboard::layout(KeyPage::Lower).into_iter().find(|c| c.key == Key::Ok).unwrap();
        let out = ui.tap(ok.x + 5, ok.y + 5, &mut s, t);
        assert!(!out.iter().any(|e| matches!(e, Effect::WifiConnect { .. })));
        assert_eq!(ui.view(), View::Password);
    }

    #[test]
    fn swiping_does_not_leave_the_keyboard_but_the_arrow_does() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 0, t);
        ui.set_scan(vec![ap("casa", -50, true)]);
        tap_row(&mut ui, &mut s, 1, t);
        assert!(ui.swipe_back().is_empty());
        assert_eq!(ui.view(), View::Password);
        ui.tap(10, 10, &mut s, t);
        assert_eq!(ui.view(), View::Wifi);
    }

    #[test]
    fn an_open_network_connects_without_a_password() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 0, t);
        ui.set_scan(vec![ap("cafe", -70, false)]);
        let out = tap_row(&mut ui, &mut s, 1, t);
        assert!(out.contains(&Effect::WifiConnect { ssid: "cafe".into(), password: String::new() }));
        assert_eq!(ui.view(), View::Wifi);
    }

    #[test]
    fn the_status_row_forgets_the_saved_network_only_if_there_is_one() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 0, t);
        assert!(tap_row(&mut ui, &mut s, 0, t).is_empty(), "nada gravado: nada a esquecer");
        ui.set_info(SysInfo { wifi: WifiStatus { state: WifiState::Connected, ssid: "casa".into(), ..Default::default() }, ..Default::default() });
        tap_row(&mut ui, &mut s, 0, t);
        let out = tap_row(&mut ui, &mut s, 0, t);
        assert!(out.contains(&Effect::WifiForget));
    }

    #[test]
    fn refresh_button_scans_again_and_a_silent_scan_gives_up() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        goto(&mut ui, &mut s, 0, t);
        ui.set_scan(vec![]);
        let out = ui.tap(210, 20, &mut s, t);
        assert!(out.contains(&Effect::WifiScan));
        assert!(ui.scanning());
        ui.tick(t + SCAN_TIMEOUT);
        assert!(!ui.scanning());
    }

    #[test]
    fn dirty_flag_is_set_by_real_changes_only() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        ui.open();
        assert!(ui.take_dirty());
        assert!(!ui.take_dirty());
        ui.set_info(SysInfo::default());
        assert!(!ui.take_dirty(), "mesma informação: nada a redesenhar");
        ui.set_info(SysInfo { mqtt: Some(true), ..Default::default() });
        assert!(ui.take_dirty());
        ui.tap(100, 230, &mut s, t); // fora de qualquer linha
        assert!(!ui.take_dirty());
    }

    #[test]
    fn gaps_between_rows_and_the_area_below_are_dead() {
        let (mut ui, mut s, t) = (SettingsUi::new(), Settings::default(), now());
        ui.open();
        let (x, y, _, h) = row_rect(0);
        assert!(ui.tap(x + 10, y + h + 1, &mut s, t).is_empty(), "no vão entre as linhas");
        assert_eq!(ui.view(), View::Menu);
        assert!(ui.tap(x + 10, 235, &mut s, t).is_empty());
    }
}
