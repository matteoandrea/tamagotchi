//! Os ajustes do relógio (tela, brilho, fuso, vibração, não incomodar), com versão de formato.
//!
//! Vivem em JSON na flash (NVS), como o estado do bichinho: um arquivo gravado por um firmware
//! antigo ou quebrado **nunca derruba** o aparelho, só volta ao padrão (`Settings::decode`).
//! Nada aqui lê a hora: quem pergunta "estou no horário de silêncio?" passa o minuto do dia.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Sobe sempre que o formato mudar de um jeito que um firmware antigo não entenderia.
pub const SETTINGS_VERSION: u8 = 1;

/// Tempos de tela acesa que a tela de ajustes oferece (segundos), do menor ao maior.
pub const SCREEN_CHOICES: [u16; 3] = [10, 25, 60];
/// Brilho fixo oferecido (0 = automático, pela hora do dia).
pub const BRIGHTNESS_CHOICES: [u8; 4] = [0, 25, 50, 100];
/// Menor e maior fuso, em horas (UTC-12 … UTC+14).
pub const UTC_MIN_HOURS: i16 = -12;
pub const UTC_MAX_HOURS: i16 = 14;

/// Quando o relógio vibra.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HapticMode {
    /// Em todo toque, carinho enviado e recebido.
    #[default]
    All,
    /// Só quando o outro me manda algo.
    ReceiveOnly,
    Off,
}

impl HapticMode {
    pub fn next(self) -> Self {
        match self {
            HapticMode::All => HapticMode::ReceiveOnly,
            HapticMode::ReceiveOnly => HapticMode::Off,
            HapticMode::Off => HapticMode::All,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u8,
    /// Segundos sem toque até a tela apagar.
    pub screen_secs: u16,
    /// 0 = automático (pela hora do dia); senão, 25 / 50 / 100 %.
    pub brightness: u8,
    /// Fuso em minutos em relação ao UTC (Lisboa no inverno = 0, Brasília = -180).
    pub utc_offset_min: i16,
    pub haptics: HapticMode,
    /// `true`: o cenário escurece e esquenta com a hora do dia. `false`: sempre de dia.
    pub scenery_by_time: bool,
    /// Horário de silêncio ligado?
    pub quiet: bool,
    /// Hora (0–23) em que o silêncio começa e em que termina. Pode virar a meia-noite (22 → 7).
    pub quiet_from: u8,
    pub quiet_to: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            screen_secs: 25,
            brightness: 0,
            utc_offset_min: 0,
            haptics: HapticMode::All,
            scenery_by_time: true,
            quiet: false,
            quiet_from: 22,
            quiet_to: 7,
        }
    }
}

#[derive(Debug)]
pub enum SettingsError {
    Malformed(serde_json::Error),
    UnsupportedVersion(u8),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(e) => write!(f, "settings malformed: {e}"),
            Self::UnsupportedVersion(v) => write!(f, "settings version {v} unsupported (this firmware speaks {SETTINGS_VERSION})"),
        }
    }
}

impl std::error::Error for SettingsError {}

impl Settings {
    /// Padrão com o fuso do aparelho (que o firmware descobre na compilação).
    pub fn with_utc_offset_secs(secs: i64) -> Self {
        let mut s = Self::default();
        s.utc_offset_min = (secs / 60).clamp(i64::from(UTC_MIN_HOURS) * 60, i64::from(UTC_MAX_HOURS) * 60) as i16;
        s
    }

    pub fn encode(&self) -> Result<String, SettingsError> {
        serde_json::to_string(self).map_err(SettingsError::Malformed)
    }

    /// Lê os ajustes. A versão é lida **antes** do resto; valores fora do permitido viram o padrão
    /// (um campo ruim nunca impede o relógio de ligar).
    pub fn decode(text: &str) -> Result<Self, SettingsError> {
        #[derive(Deserialize)]
        struct Probe {
            #[serde(default)]
            version: u8,
        }
        let probe: Probe = serde_json::from_str(text).map_err(SettingsError::Malformed)?;
        if probe.version != SETTINGS_VERSION {
            return Err(SettingsError::UnsupportedVersion(probe.version));
        }
        let mut s: Settings = serde_json::from_str(text).map_err(SettingsError::Malformed)?;
        s.sanitize();
        Ok(s)
    }

    /// Coloca de volta no permitido o que estiver fora (disco corrompido, edição à mão).
    pub fn sanitize(&mut self) {
        let d = Settings::default();
        if !SCREEN_CHOICES.contains(&self.screen_secs) {
            self.screen_secs = d.screen_secs;
        }
        if !BRIGHTNESS_CHOICES.contains(&self.brightness) {
            self.brightness = d.brightness;
        }
        self.utc_offset_min = self.utc_offset_min.clamp(UTC_MIN_HOURS * 60, UTC_MAX_HOURS * 60);
        self.quiet_from %= 24;
        self.quiet_to %= 24;
    }

    // ---- mudanças que a tela de ajustes faz --------------------------------------------

    pub fn next_screen_secs(&mut self) {
        let i = SCREEN_CHOICES.iter().position(|&s| s == self.screen_secs).unwrap_or(0);
        self.screen_secs = SCREEN_CHOICES[(i + 1) % SCREEN_CHOICES.len()];
    }

    pub fn next_brightness(&mut self) {
        let i = BRIGHTNESS_CHOICES.iter().position(|&b| b == self.brightness).unwrap_or(0);
        self.brightness = BRIGHTNESS_CHOICES[(i + 1) % BRIGHTNESS_CHOICES.len()];
    }

    /// Muda o fuso em horas (o resto de meia hora, se houver, é mantido). Não passa dos limites.
    pub fn step_utc_hours(&mut self, delta: i16) {
        self.utc_offset_min = (self.utc_offset_min + delta * 60).clamp(UTC_MIN_HOURS * 60, UTC_MAX_HOURS * 60);
    }

    /// Hora do silêncio (início ou fim) andando de 1 em 1, dando a volta em 24.
    pub fn step_hour(hour: u8, delta: i8) -> u8 {
        (i16::from(hour) + i16::from(delta)).rem_euclid(24) as u8
    }

    pub fn utc_offset_secs(&self) -> i64 {
        i64::from(self.utc_offset_min) * 60
    }

    // ---- o que o resto do app pergunta --------------------------------------------------

    /// Brilho da luz da tela (%) agora: o fixo, ou o da hora do dia.
    pub fn backlight_percent(&self, automatic: u8) -> u8 {
        if self.brightness == 0 { automatic } else { self.brightness.min(100) }
    }

    /// O horário de silêncio está valendo neste minuto do dia (hora local, 0–1439)?
    /// `de == até` é uma janela vazia (nunca silencia).
    pub fn is_quiet_at(&self, local_minutes: u32) -> bool {
        if !self.quiet || self.quiet_from == self.quiet_to {
            return false;
        }
        let (from, to) = (u32::from(self.quiet_from) * 60, u32::from(self.quiet_to) * 60);
        if from < to { (from..to).contains(&local_minutes) } else { local_minutes >= from || local_minutes < to }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_round_trips() {
        let s = Settings::default();
        assert_eq!(Settings::decode(&s.encode().unwrap()).unwrap(), s);
    }

    #[test]
    fn a_changed_value_round_trips() {
        let mut s = Settings::default();
        s.screen_secs = 60;
        s.brightness = 50;
        s.utc_offset_min = -180;
        s.haptics = HapticMode::ReceiveOnly;
        s.scenery_by_time = false;
        s.quiet = true;
        assert_eq!(Settings::decode(&s.encode().unwrap()).unwrap(), s);
    }

    #[test]
    fn unknown_version_is_refused_and_never_panics() {
        assert!(matches!(Settings::decode(r#"{"version":9}"#), Err(SettingsError::UnsupportedVersion(9))));
        assert!(matches!(Settings::decode(r#"{}"#), Err(SettingsError::UnsupportedVersion(0))), "sem versão = formato desconhecido");
        assert!(matches!(Settings::decode("lixo"), Err(SettingsError::Malformed(_))));
        assert!(Settings::decode("").is_err());
    }

    #[test]
    fn a_missing_field_falls_back_to_the_default() {
        // um firmware futuro que acrescentou campos ao JSON, ou um mais antigo que não os tinha
        let s = Settings::decode(r#"{"version":1,"screen_secs":60}"#).unwrap();
        assert_eq!(s.screen_secs, 60);
        assert_eq!(s.brightness, 0);
        assert!(s.scenery_by_time);
    }

    #[test]
    fn values_outside_the_menu_go_back_to_the_default() {
        let s = Settings::decode(r#"{"version":1,"screen_secs":7,"brightness":77,"utc_offset_min":9999,"quiet_from":30,"quiet_to":25}"#).unwrap();
        assert_eq!(s.screen_secs, 25);
        assert_eq!(s.brightness, 0);
        assert_eq!(s.utc_offset_min, UTC_MAX_HOURS * 60);
        assert_eq!((s.quiet_from, s.quiet_to), (6, 1));
    }

    #[test]
    fn screen_and_brightness_cycle_through_the_choices() {
        let mut s = Settings::default();
        let seen: Vec<u16> = (0..4).map(|_| { s.next_screen_secs(); s.screen_secs }).collect();
        assert_eq!(seen, [60, 10, 25, 60]);
        let mut b = Settings::default();
        let seen: Vec<u8> = (0..5).map(|_| { b.next_brightness(); b.brightness }).collect();
        assert_eq!(seen, [25, 50, 100, 0, 25]);
    }

    #[test]
    fn utc_steps_by_hour_stays_inside_the_limits_and_keeps_half_hours() {
        let mut s = Settings::default();
        s.step_utc_hours(-3);
        assert_eq!(s.utc_offset_min, -180);
        s.utc_offset_min = 330; // Índia: +5:30
        s.step_utc_hours(1);
        assert_eq!(s.utc_offset_min, 390);
        for _ in 0..40 {
            s.step_utc_hours(1);
        }
        assert_eq!(s.utc_offset_min, 14 * 60);
        for _ in 0..80 {
            s.step_utc_hours(-1);
        }
        assert_eq!(s.utc_offset_min, -12 * 60);
        assert_eq!(Settings::with_utc_offset_secs(-3 * 3600).utc_offset_min, -180);
        assert_eq!(Settings::with_utc_offset_secs(99 * 3600).utc_offset_min, 14 * 60);
    }

    #[test]
    fn hour_stepper_wraps_around_midnight() {
        assert_eq!(Settings::step_hour(23, 1), 0);
        assert_eq!(Settings::step_hour(0, -1), 23);
        assert_eq!(Settings::step_hour(7, 1), 8);
    }

    #[test]
    fn quiet_window_crosses_midnight() {
        let mut s = Settings::default(); // 22 → 7
        assert!(!s.is_quiet_at(23 * 60), "desligado: nunca silencia");
        s.quiet = true;
        assert!(s.is_quiet_at(23 * 60));
        assert!(s.is_quiet_at(0));
        assert!(s.is_quiet_at(6 * 60 + 59));
        assert!(!s.is_quiet_at(7 * 60), "às 7h já acabou");
        assert!(!s.is_quiet_at(12 * 60));
        assert!(s.is_quiet_at(22 * 60), "às 22h já começou");
        assert!(!s.is_quiet_at(21 * 60 + 59));
    }

    #[test]
    fn quiet_window_inside_the_same_day_and_empty_window() {
        let mut s = Settings { quiet: true, quiet_from: 13, quiet_to: 15, ..Settings::default() };
        assert!(s.is_quiet_at(14 * 60));
        assert!(!s.is_quiet_at(15 * 60));
        assert!(!s.is_quiet_at(12 * 60));
        s.quiet_to = 13;
        assert!(!s.is_quiet_at(13 * 60) && !s.is_quiet_at(0), "de == até é janela vazia");
    }

    #[test]
    fn brightness_is_automatic_or_fixed() {
        let mut s = Settings::default();
        assert_eq!(s.backlight_percent(37), 37);
        s.brightness = 50;
        assert_eq!(s.backlight_percent(37), 50);
    }
}
