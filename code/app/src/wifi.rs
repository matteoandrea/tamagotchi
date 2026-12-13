//! O que a tela de ajustes sabe da rede (o firmware ou o simulador preenchem; o `app` só mostra).

/// Uma rede Wi-Fi encontrada na busca.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessPoint {
    pub ssid: String,
    /// Força do sinal em dBm (perto de 0 = forte; -90 = quase sem sinal).
    pub rssi: i8,
    /// Pede senha?
    pub secure: bool,
}

impl AccessPoint {
    /// De 0 (nada) a 4 (cheio) barrinhas.
    pub fn bars(&self) -> u8 {
        match self.rssi {
            r if r >= -55 => 4,
            r if r >= -65 => 3,
            r if r >= -75 => 2,
            r if r >= -85 => 1,
            _ => 0,
        }
    }
}

/// Deixa a lista pronta para a tela: sem nome vazio (rede oculta), sem repetição (várias antenas
/// da mesma rede ficam com a de sinal mais forte), do sinal mais forte ao mais fraco, no máximo `max`.
pub fn tidy_scan(found: Vec<AccessPoint>, max: usize) -> Vec<AccessPoint> {
    let mut best: Vec<AccessPoint> = Vec::new();
    for ap in found.into_iter().filter(|a| !a.ssid.is_empty()) {
        match best.iter_mut().find(|b| b.ssid == ap.ssid) {
            Some(b) if ap.rssi > b.rssi => *b = ap,
            Some(_) => {}
            None => best.push(ap),
        }
    }
    best.sort_by(|a, b| b.rssi.cmp(&a.rssi).then_with(|| a.ssid.cmp(&b.ssid)));
    best.truncate(max);
    best
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WifiState {
    /// Nenhuma rede gravada.
    #[default]
    NoNetwork,
    Connecting,
    Connected,
    /// Tentou e não conseguiu (senha errada? fora de alcance?).
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WifiStatus {
    pub state: WifiState,
    /// A rede gravada (ou a que está tentando).
    pub ssid: String,
    pub ip: String,
    pub rssi: i8,
}

/// Fotografia do aparelho para a tela "Informações" e para o status do Wi-Fi.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SysInfo {
    pub wifi: WifiStatus,
    /// `None` = nenhum broker configurado (modo demonstração).
    pub mqtt: Option<bool>,
    /// O outro está online? `None` = ainda não sei.
    pub peer_online: Option<bool>,
    pub broker: String,
    pub free_internal_kb: u32,
    pub free_psram_kb: u32,
    pub uptime_min: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ap(ssid: &str, rssi: i8) -> AccessPoint {
        AccessPoint { ssid: ssid.into(), rssi, secure: true }
    }

    #[test]
    fn tidy_scan_drops_hidden_dedupes_sorts_and_truncates() {
        let found = vec![ap("casa", -70), ap("", -30), ap("vizinho", -60), ap("casa", -50), ap("longe", -90), ap("cafe", -80)];
        let t = tidy_scan(found, 3);
        let names: Vec<&str> = t.iter().map(|a| a.ssid.as_str()).collect();
        assert_eq!(names, ["casa", "vizinho", "cafe"]);
        assert_eq!(t[0].rssi, -50, "ficou com a antena mais forte da mesma rede");
    }

    #[test]
    fn equal_signal_is_ordered_by_name_so_the_list_does_not_jump() {
        let t = tidy_scan(vec![ap("b", -60), ap("a", -60)], 5);
        assert_eq!(t[0].ssid, "a");
    }

    #[test]
    fn bars_follow_the_signal() {
        assert_eq!(ap("x", -40).bars(), 4);
        assert_eq!(ap("x", -60).bars(), 3);
        assert_eq!(ap("x", -70).bars(), 2);
        assert_eq!(ap("x", -80).bars(), 1);
        assert_eq!(ap("x", -95).bars(), 0);
    }
}
