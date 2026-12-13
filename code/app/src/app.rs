//! A lógica do amuleto, sem hardware nem desenho: recebe `Event`, devolve `Action`.
//!
//! Prioridades (DIAGRAMA-ESTADOS.md): 1) carinho RECEBIDO interrompe tudo (acende a tela, vai
//! para o bichinho, vibra) · 2) gesto MEU · 3) estado base. A tela apaga sozinha sem toque.

use std::time::{Duration, Instant};

use tamagotchi::{
    Tamagotchi,
    message::{Gesture as PetGesture, PetMessage, Phrase, StateMessage, TextMessage},
};
use ui::Ui;

use crate::{
    clock::Clock,
    daypart,
    fx::Fx,
    gesture::{Direction, Gesture, Recognizer},
    layout::{self, Slider},
    settings::Settings,
    settings_ui::{Effect, SettingsUi, View},
    state,
    wifi::{AccessPoint, SysInfo},
};

/// Tempo de tela acesa de fábrica (o ajuste `Settings::screen_secs` manda; veja `App::screen_timeout`).
pub const SCREEN_TIMEOUT: Duration = Duration::from_secs(25);
/// Digitando a senha do Wi-Fi a tela espera mais: apagar no meio perderia o texto.
const TYPING_TIMEOUT: Duration = Duration::from_secs(90);
/// Depois de mexer nas barras, espera este tempo parado antes de publicar (não publica a cada pixel).
pub const PUBLISH_DEBOUNCE: Duration = Duration::from_millis(900);
const TOAST_TIME: Duration = Duration::from_millis(2300);
const FACE_TAP: Duration = Duration::from_millis(1500);
const FACE_KISS: Duration = Duration::from_millis(2300);
const FACE_HUG: Duration = Duration::from_millis(3000);
/// Quantos pixels o dedo anda antes de decidir se é arrastar barra ou deslizar de tela.
const DRAG_START: i32 = 10;
const HUG_TIME: Duration = Duration::from_millis(3000);
/// Uma frase por vez: espera este tempo entre dois envios.
const MESSAGE_COOLDOWN: Duration = Duration::from_secs(2);
const MESSAGE_FLASH: Duration = Duration::from_millis(1500);
/// Quanto tempo o aviso "aguarde" fica na tela de mensagens.
const MESSAGE_DENIED: Duration = Duration::from_millis(1200);
/// Quanto tempo a mensagem recebida fica na tela.
pub const MESSAGE_CARD_TIME: Duration = Duration::from_secs(7);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// O bichinho do outro.
    Pet,
    /// Segunda tela: meus status.
    Me,
    /// Terceira tela: frases prontas para mandar.
    Messages,
    /// Quarta tela: o que cada toque faz.
    Help,
    /// Quinta tela: ajustes (Wi-Fi, tela, hora, avisos, informações).
    Settings,
}

/// Padrões de vibração (o firmware escolhe o efeito do DRV2605).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haptic {
    Tap,
    Kiss,
    Hug,
    Received,
    Denied,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug)]
pub enum Event {
    Down { x: i32, y: i32 },
    Move { x: i32, y: i32 },
    Up { x: i32, y: i32 },
    /// Tecla física (curta): liga/desliga a tela.
    Button,
    Battery(Battery),
    /// O outro publicou o estado dele.
    PeerState(StateMessage),
    /// O outro me fez um carinho.
    PetReceived(PetMessage),
    /// O outro me mandou uma frase.
    MessageReceived(TextMessage),
    /// Resultado da busca de redes Wi-Fi (pedida por `Action::WifiScan`).
    WifiScan(Vec<AccessPoint>),
    /// Fotografia do aparelho (rede, memória...) para a tela de ajustes. Pode chegar de tempos em tempos.
    Info(SysInfo),
}

#[derive(Clone, Debug)]
pub enum Action {
    Vibrate(Haptic),
    /// Mandar este carinho para o outro (fila local se estiver sem rede).
    SendPet(PetMessage),
    /// Mandar esta frase para o outro.
    SendMessage(TextMessage),
    /// Publicar meu estado (retido).
    PublishState(StateMessage),
    /// Gravar meu estado em disco (NVS).
    SaveState(StateMessage),
    ScreenOn,
    ScreenOff,
    /// Gravar os ajustes (NVS) e aplicá-los (brilho, fuso...).
    SaveSettings(Settings),
    /// Procurar redes Wi-Fi e responder com `Event::WifiScan`.
    WifiScan,
    /// Conectar nesta rede (e gravar a senha se der certo). Senha vazia = rede aberta.
    WifiConnect { ssid: String, password: String },
    /// Esquecer a rede gravada.
    WifiForget,
    /// Reiniciar o relógio (o estado do bichinho já foi mandado gravar antes).
    Restart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toast {
    /// Recebi um carinho deste tipo.
    Received(PetGesture),
    /// Já fiz carinho demais neste minuto.
    /// Carinho demais: faltam estes segundos para a próxima vaga.
    Tired(u8),
}

pub struct App {
    me: Tamagotchi,
    peer: Tamagotchi,
    peer_known: bool,
    page: Page,
    screen_on: bool,
    last_input: Instant,
    recognizer: Recognizer,
    /// Barra que o dedo está arrastando (só depois de um movimento vertical).
    drag: Option<Slider>,
    /// Dedo desceu numa barra mas ainda não decidiu: vertical = arrastar a barra, horizontal = deslizar de tela.
    pending: Option<(Slider, i32, i32)>,
    /// O toque que acordou a tela não vira carinho.
    ignore_touch: bool,
    publish_at: Option<Instant>,
    face_until: Option<Instant>,
    hug_until: Option<Instant>,
    next_hug_heart: Instant,
    next_z: Instant,
    toast: Option<(Toast, Instant)>,
    /// Mensagem que acabou de chegar (cartão grande sobre o bichinho).
    card: Option<(Phrase, Instant)>,
    /// Frase que acabei de mandar (realce no botão).
    sent_flash: Option<(Phrase, Instant)>,
    last_message_sent: Option<Instant>,
    /// Tentei mandar cedo demais: mostra "aguarde".
    denied_flash: Option<Instant>,
    fx: Fx,
    last_tick: Instant,
    battery: Option<Battery>,
    me_dirty: bool,
    needs_invalidate: bool,
    settings: Settings,
    settings_ui: SettingsUi,
    /// Vibrações que o próprio usuário pediu (testar): passam por cima do "desligada" e do silêncio.
    forced: Vec<Action>,
    /// Frase que chegou com a tela apagada no horário de silêncio: aparece quando ele acender a tela.
    pending_card: Option<Phrase>,
}

impl App {
    /// `saved`: meu estado gravado da última vez (None = primeira vez: 50/50/50).
    pub fn new(clock: Clock, saved: Option<&StateMessage>) -> Self {
        let now = clock.now;
        Self {
            me: saved.map_or_else(|| Tamagotchi::new(now), |m| state::restore(m, clock)),
            peer: Tamagotchi::new(now),
            peer_known: false,
            page: Page::Pet,
            screen_on: true,
            last_input: now,
            recognizer: Recognizer::new(),
            drag: None,
            pending: None,
            ignore_touch: false,
            publish_at: None,
            face_until: None,
            hug_until: None,
            next_hug_heart: now,
            next_z: now,
            toast: None,
            card: None,
            sent_flash: None,
            last_message_sent: None,
            denied_flash: None,
            fx: Fx::new(0x5EED_1234),
            last_tick: now,
            battery: None,
            me_dirty: true,
            needs_invalidate: true,
            settings: Settings::default(),
            settings_ui: SettingsUi::new(),
            forced: Vec::new(),
            pending_card: None,
        }
    }

    // ---- ajustes -----------------------------------------------------------------------

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Troca os ajustes (na partida: os que estavam gravados).
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.needs_invalidate = true;
        self.me_dirty = true;
    }

    pub fn settings_ui(&self) -> &SettingsUi {
        &self.settings_ui
    }

    pub fn settings_ui_mut(&mut self) -> &mut SettingsUi {
        &mut self.settings_ui
    }

    /// Minuto do dia na hora local (o fuso é um ajuste).
    pub fn local_minutes(&self, clock: Clock) -> u32 {
        daypart::local_minutes_at(clock.wall, self.settings.utc_offset_secs())
    }

    /// Estou no horário de silêncio?
    pub fn is_quiet(&self, clock: Clock) -> bool {
        self.settings.is_quiet_at(self.local_minutes(clock))
    }

    /// Quanto tempo sem toque até apagar a tela.
    pub fn screen_timeout(&self) -> Duration {
        let configured = Duration::from_secs(u64::from(self.settings.screen_secs));
        if self.page == Page::Settings && self.settings_ui.view() == View::Password {
            configured.max(TYPING_TIMEOUT)
        } else {
            configured
        }
    }

    // ---- o que o desenho precisa saber -------------------------------------------------

    pub fn page(&self) -> Page {
        self.page
    }

    pub fn screen_on(&self) -> bool {
        self.screen_on
    }

    pub fn battery(&self) -> Option<Battery> {
        self.battery
    }

    pub fn drag(&self) -> Option<Slider> {
        self.drag
    }

    pub fn fx(&self) -> &Fx {
        &self.fx
    }

    /// Já recebi algum estado do outro? (antes disso o bicho mostrado é um 50/50/50 de enfeite)
    pub fn peer_known(&self) -> bool {
        self.peer_known
    }

    /// Meus pontos ⚡ 🔥 💗 agora (com decaimento).
    pub fn me_points(&self, now: Instant) -> [u8; 3] {
        [self.me.energy.points_at(now), self.me.fire.points_at(now), self.me.love.points_at(now)]
    }

    /// Níveis 1–5 do bichinho do outro agora.
    pub fn peer_levels(&self, now: Instant) -> (u8, u8, u8) {
        (
            Ui::level(self.peer.energy.points_at(now)),
            Ui::level(self.peer.fire.points_at(now)),
            Ui::level(self.peer.love.points_at(now)),
        )
    }

    /// Índice do quadro (fundo + rosto) do bichinho do outro agora.
    pub fn peer_state_index(&self, now: Instant) -> usize {
        let (e, f, c) = self.peer_levels(now);
        Ui::frame_index(e, f, c)
    }

    /// Reação temporária: mostra o rosto de 💗 máximo (sorrindo), mesmo dormindo.
    pub fn face_override(&self, now: Instant) -> Option<usize> {
        let until = self.face_until?;
        let (e, f, c) = self.peer_levels(now);
        (now < until && c < 5).then(|| Ui::frame_index(e, f, 5))
    }

    /// A frase recebida que ainda está na tela.
    pub fn card(&self, now: Instant) -> Option<Phrase> {
        self.card.filter(|(_, until)| now < *until).map(|(p, _)| p)
    }

    /// A frase que acabei de mandar (para realçar o botão).
    pub fn sent_flash(&self, now: Instant) -> Option<Phrase> {
        self.sent_flash.filter(|(_, until)| now < *until).map(|(p, _)| p)
    }

    /// Tentei mandar outra frase antes do intervalo? (mostra "aguarde")
    pub fn message_denied(&self, now: Instant) -> bool {
        self.denied_flash.is_some_and(|until| now < until)
    }

    pub fn toast(&self, now: Instant) -> Option<Toast> {
        self.toast.filter(|(_, until)| now < *until).map(|(t, _)| t)
    }

    /// Tem algo animando por cima do bichinho (precisa redesenhar a cada quadro)?
    pub fn overlay_active(&self, now: Instant) -> bool {
        self.fx.is_active() || self.toast(now).is_some() || self.card(now).is_some() || self.hug_until.is_some_and(|u| now < u)
    }

    /// A segunda ou a terceira tela mudou desde a última vez que perguntei? (limpa a marca)
    pub fn take_page_dirty(&mut self) -> bool {
        std::mem::take(&mut self.me_dirty)
    }

    /// A tela perdeu o conteúdo (acordou, trocou de página): redesenhar tudo.
    pub fn take_invalidate(&mut self) -> bool {
        std::mem::take(&mut self.needs_invalidate)
    }

    pub fn is_peer_sleeping(&self, now: Instant) -> bool {
        self.peer_levels(now).0 == 1
    }

    /// Meu estado agora, pronto para publicar ou gravar.
    pub fn snapshot(&self, clock: Clock) -> StateMessage {
        state::snapshot(&self.me, clock)
    }

    // ---- entrada ------------------------------------------------------------------------

    pub fn handle(&mut self, event: Event, clock: Clock) -> Vec<Action> {
        let mut out = self.handle_event(event, clock);
        self.apply_haptic_settings(&mut out, clock);
        out
    }

    /// Corta as vibrações que o usuário desligou (ou que caem no horário de silêncio) e junta as que ele pediu.
    fn apply_haptic_settings(&mut self, out: &mut Vec<Action>, clock: Clock) {
        use crate::settings::HapticMode;
        let quiet = self.is_quiet(clock);
        let mode = self.settings.haptics;
        out.retain(|a| match a {
            Action::Vibrate(h) => !quiet && (mode == HapticMode::All || (mode == HapticMode::ReceiveOnly && *h == Haptic::Received)),
            _ => true,
        });
        out.append(&mut self.forced);
    }

    fn handle_event(&mut self, event: Event, clock: Clock) -> Vec<Action> {
        let now = clock.now;
        let mut out = Vec::new();
        match event {
            Event::Down { x, y } => {
                if !self.screen_on {
                    self.wake(now, &mut out);
                    self.ignore_touch = true;
                    return out;
                }
                self.last_input = now;
                self.recognizer.down(x, y, now);
                self.drag = None;
                self.pending = None;
                if self.page == Page::Me {
                    // só anota onde caiu: quem decide é o primeiro movimento (evita mexer na barra ao deslizar de tela)
                    self.pending = layout::slider_at(x, y).map(|s| (s, x, y));
                }
            }
            Event::Move { x, y } => {
                if self.ignore_touch {
                    return out;
                }
                self.last_input = now;
                self.recognizer.moved(x, y);
                if let Some(s) = self.drag {
                    self.set_slider(s, layout::points_at_y(y), clock);
                } else if let Some((s, x0, y0)) = self.pending {
                    let (dx, dy) = ((x - x0).abs(), (y - y0).abs());
                    if dy >= DRAG_START && dy > dx {
                        self.pending = None;
                        if s.adjustable() {
                            self.drag = Some(s);
                            self.set_slider(s, layout::points_at_y(y), clock);
                        } else {
                            out.push(Action::Vibrate(Haptic::Denied)); // 💗 só o outro altera
                        }
                    } else if dx >= DRAG_START && dx >= dy {
                        self.pending = None; // foi um deslize horizontal: a barra não é tocada
                    }
                }
            }
            Event::Up { x, y } => {
                if self.ignore_touch {
                    self.ignore_touch = false;
                    return out;
                }
                self.last_input = now;
                let gesture = self.recognizer.up(x, y, now);
                if self.drag.take().is_some() {
                    self.pending = None;
                    return out; // arrastar barra nunca vira carinho nem troca de página
                }
                if let Some((s, _, _)) = self.pending.take() {
                    // encostou na barra e soltou sem se mexer: toque = vai para aquela altura
                    if s.adjustable() {
                        self.set_slider(s, layout::points_at_y(y), clock);
                    } else {
                        out.push(Action::Vibrate(Haptic::Denied));
                    }
                    return out;
                }
                if let Some(g) = gesture {
                    self.on_gesture(g, clock, &mut out);
                }
            }
            Event::Button => {
                if self.screen_on {
                    self.screen_on = false;
                    out.push(Action::ScreenOff);
                } else {
                    self.wake(now, &mut out);
                }
            }
            Event::Battery(b) => {
                if self.battery != Some(b) {
                    self.battery = Some(b);
                    self.me_dirty = true;
                }
            }
            Event::PeerState(msg) => {
                self.peer = state::restore(&msg, clock);
                self.peer_known = true;
            }
            Event::PetReceived(msg) => self.on_pet_received(msg, clock, &mut out),
            Event::MessageReceived(msg) => self.on_message_received(msg, clock, &mut out),
            Event::WifiScan(found) => {
                self.settings_ui.set_scan(found);
                self.me_dirty = true;
            }
            Event::Info(info) => {
                self.settings_ui.set_info(info);
                if self.page == Page::Settings {
                    self.me_dirty = true;
                }
            }
        }
        out
    }

    /// Chame com frequência (a cada ~16 ms): segurar, animações, timeout, publicação.
    pub fn tick(&mut self, clock: Clock) -> Vec<Action> {
        let mut out = self.tick_inner(clock);
        self.apply_haptic_settings(&mut out, clock);
        out
    }

    fn tick_inner(&mut self, clock: Clock) -> Vec<Action> {
        let now = clock.now;
        let mut out = Vec::new();
        self.settings_ui.tick(now);
        let dt = now.saturating_duration_since(self.last_tick).as_millis() as u32;
        self.last_tick = now;

        if let Some(g) = self.recognizer.poll(now) {
            if self.screen_on && !self.ignore_touch {
                self.on_gesture(g, clock, &mut out);
            }
        }

        if self.screen_on {
            // abraço: corações saem enquanto dura
            if let Some(until) = self.hug_until {
                if now >= until {
                    self.hug_until = None;
                } else if now >= self.next_hug_heart {
                    self.fx.hearts(2, 80.0, 100.0, 45.0);
                    self.next_hug_heart = now + Duration::from_millis(260);
                }
            }
            // dormindo: um Z de vez em quando
            if self.page == Page::Pet && self.is_peer_sleeping(now) && now >= self.next_z {
                self.fx.zzz(104.0, 44.0);
                self.next_z = now + Duration::from_millis(1500);
            }
            self.fx.update(dt);
            if self.toast.is_some_and(|(_, until)| now >= until) {
                self.toast = None;
            }
            if self.card.is_some_and(|(_, until)| now >= until) {
                self.card = None;
            }
            if self.denied_flash.is_some_and(|until| now >= until) {
                self.denied_flash = None;
                self.me_dirty = true;
            }
            if self.sent_flash.is_some_and(|(_, until)| now >= until) {
                self.sent_flash = None;
                self.me_dirty = true; // o botão volta ao normal
            }
            if self.face_until.is_some_and(|u| now >= u) {
                self.face_until = None;
            }

            if now.saturating_duration_since(self.last_input) >= self.screen_timeout() && !self.recognizer.is_touching() {
                self.screen_on = false;
                out.push(Action::ScreenOff);
            }
        }

        if self.publish_at.is_some_and(|at| now >= at) {
            self.publish_at = None;
            let snap = self.snapshot(clock);
            out.push(Action::PublishState(snap));
            out.push(Action::SaveState(snap));
        }
        out
    }

    // ---- por dentro ---------------------------------------------------------------------

    fn wake(&mut self, now: Instant, out: &mut Vec<Action>) {
        self.screen_on = true;
        self.page = Page::Pet;
        self.last_input = now;
        self.needs_invalidate = true;
        self.me_dirty = true;
        if let Some(phrase) = self.pending_card.take() {
            self.card = Some((phrase, now + MESSAGE_CARD_TIME));
        }
        out.push(Action::ScreenOn);
    }

    fn set_slider(&mut self, slider: Slider, points: u8, clock: Clock) {
        match slider {
            Slider::Energy => self.me.set_energy(points, clock.now),
            Slider::Fire => self.me.set_fire(points, clock.now),
            Slider::Love => return, // só o outro altera
        }
        self.me_dirty = true;
        self.publish_at = Some(clock.now + PUBLISH_DEBOUNCE);
    }

    fn on_gesture(&mut self, g: Gesture, clock: Clock, out: &mut Vec<Action>) {
        match (self.page, g) {
            (Page::Pet, Gesture::Swipe(Direction::Left)) => {
                self.page = Page::Me;
                self.me_dirty = true;
            }
            (Page::Me, Gesture::Swipe(Direction::Left)) => {
                self.page = Page::Messages;
                self.me_dirty = true;
            }
            (Page::Me, Gesture::Swipe(Direction::Right)) => {
                self.page = Page::Pet;
                self.needs_invalidate = true;
            }
            (Page::Messages, Gesture::Swipe(Direction::Left)) => {
                self.page = Page::Help;
                self.me_dirty = true;
            }
            (Page::Messages, Gesture::Swipe(Direction::Right)) => {
                self.page = Page::Me;
                self.me_dirty = true;
            }
            (Page::Help, Gesture::Swipe(Direction::Left)) => {
                self.page = Page::Settings;
                self.settings_ui.open();
                self.me_dirty = true;
            }
            (Page::Help, Gesture::Swipe(Direction::Right)) => {
                self.page = Page::Messages;
                self.me_dirty = true;
            }
            (Page::Settings, Gesture::Swipe(Direction::Right)) => {
                let effects = self.settings_ui.swipe_back();
                self.apply_effects(effects, clock, out);
            }
            (Page::Settings, Gesture::Tap { x, y } | Gesture::DoubleTap { x, y }) => {
                // digitando rápido, dois toques seguidos viram "toque duplo": aqui valem os dois como toque
                let effects = self.settings_ui.tap(x, y, &mut self.settings, clock.now);
                self.apply_effects(effects, clock, out);
            }
            (Page::Messages, Gesture::Tap { x, y }) => {
                if let Some(phrase) = layout::phrase_at(x, y) {
                    self.send_phrase(phrase, clock, out);
                }
            }
            (Page::Pet, Gesture::Tap { .. }) => self.pet_peer(PetGesture::Scratch, clock, out),
            (Page::Pet, Gesture::DoubleTap { .. }) => self.pet_peer(PetGesture::Kiss, clock, out),
            (Page::Pet, Gesture::LongPress { .. }) => self.pet_peer(PetGesture::Hug, clock, out),
            _ => {}
        }
    }

    /// Traduz o que a tela de ajustes pediu em ações para o aparelho.
    fn apply_effects(&mut self, effects: Vec<Effect>, clock: Clock, out: &mut Vec<Action>) {
        for effect in effects {
            match effect {
                Effect::SettingsChanged => {
                    self.settings.sanitize();
                    self.needs_invalidate = true; // o brilho e o cenário podem ter mudado
                    out.push(Action::SaveSettings(self.settings.clone()));
                }
                Effect::Vibrate(h) => out.push(Action::Vibrate(h)),
                Effect::ForceVibrate(h) => self.forced.push(Action::Vibrate(h)),
                Effect::WifiScan => out.push(Action::WifiScan),
                Effect::WifiConnect { ssid, password } => out.push(Action::WifiConnect { ssid, password }),
                Effect::WifiForget => out.push(Action::WifiForget),
                Effect::ResetPet => {
                    self.me = Tamagotchi::new(clock.now);
                    self.me_dirty = true;
                    let snap = self.snapshot(clock);
                    out.push(Action::PublishState(snap));
                    out.push(Action::SaveState(snap));
                }
                Effect::FactoryReset => {
                    // restaura tudo, menos o fuso (voltar a UTC faria a hora e o cenário errarem)
                    let keep = self.settings.utc_offset_min;
                    self.settings = Settings { utc_offset_min: keep, ..Settings::default() };
                    self.needs_invalidate = true;
                    out.push(Action::SaveSettings(self.settings.clone()));
                }
                Effect::Restart => {
                    out.push(Action::SaveState(self.snapshot(clock)));
                    out.push(Action::Restart);
                }
                Effect::LeaveToHelp => {
                    self.page = Page::Help;
                }
            }
        }
        self.me_dirty = true;
    }

    /// Toquei numa frase pronta: manda (no máximo uma a cada 2 s).
    fn send_phrase(&mut self, phrase: Phrase, clock: Clock, out: &mut Vec<Action>) {
        let now = clock.now;
        // o intervalo conta a partir do último envio que DEU CERTO: insistir não o prolonga
        if self.last_message_sent.is_some_and(|t| now.saturating_duration_since(t) < MESSAGE_COOLDOWN) {
            self.denied_flash = Some(now + MESSAGE_DENIED);
            self.me_dirty = true;
            out.push(Action::Vibrate(Haptic::Denied));
            return;
        }
        self.last_message_sent = Some(now);
        self.sent_flash = Some((phrase, now + MESSAGE_FLASH));
        self.me_dirty = true;
        out.push(Action::Vibrate(Haptic::Tap));
        out.push(Action::SendMessage(TextMessage::new(phrase, clock.wall)));
    }

    /// O outro me mandou uma frase: acende a tela, vai para o bichinho e mostra o cartão.
    fn on_message_received(&mut self, msg: TextMessage, clock: Clock, out: &mut Vec<Action>) {
        let now = clock.now;
        out.push(Action::Vibrate(Haptic::Received));
        if !self.screen_on && self.is_quiet(clock) {
            // silêncio: não acende a tela de madrugada; a frase espera você acordar o relógio
            self.pending_card = Some(msg.phrase);
            return;
        }
        if !self.screen_on {
            self.wake(now, out);
        } else {
            self.page = Page::Pet;
            self.last_input = now;
            self.needs_invalidate = true;
        }
        self.card = Some((msg.phrase, now + MESSAGE_CARD_TIME));
        self.fx.hearts(5, 80.0, 60.0, 40.0);
    }

    /// Eu fiz carinho no bichinho do outro.
    fn pet_peer(&mut self, gesture: PetGesture, clock: Clock, out: &mut Vec<Action>) {
        let now = clock.now;
        if !self.peer.pet(now) {
            // o limite por minuto é o mesmo do núcleo: não adianta mandar o que o outro vai recusar
            // o limite é uma janela de 60 s: diz quanto falta para abrir uma vaga
            let wait = self.peer.pet_wait(now).map_or(1, |d| (d.as_secs() + 1).min(99) as u8);
            self.toast = Some((Toast::Tired(wait), now + TOAST_TIME));
            out.push(Action::Vibrate(Haptic::Denied));
            return;
        }
        let sleeping = self.is_peer_sleeping(now);
        let (hearts, face, haptic) = match gesture {
            PetGesture::Scratch => (3, FACE_TAP, Haptic::Tap),
            PetGesture::Kiss => (9, FACE_KISS, Haptic::Kiss),
            PetGesture::Hug => (4, FACE_HUG, Haptic::Hug),
        };
        let hearts = if sleeping { hearts.min(2) } else { hearts };
        let spread = if gesture == PetGesture::Kiss { 40.0 } else { 26.0 };
        self.fx.hearts(hearts, 80.0, 90.0, spread);
        self.face_until = Some(now + face);
        if gesture == PetGesture::Hug {
            self.hug_until = Some(now + HUG_TIME);
            self.next_hug_heart = now + Duration::from_millis(260);
        }
        out.push(Action::Vibrate(haptic));
        out.push(Action::SendPet(PetMessage::new(1, gesture, clock.wall)));
    }

    /// O outro me fez carinho: soma no meu 💗, avisa na tela e republica.
    fn on_pet_received(&mut self, msg: PetMessage, clock: Clock, out: &mut Vec<Action>) {
        let now = clock.now;
        for _ in 0..msg.count {
            self.me.pet(now);
        }
        out.push(Action::Vibrate(Haptic::Received));
        let stay_dark = !self.screen_on && self.is_quiet(clock);
        if stay_dark {
            // silêncio: o 💗 sobe e o outro vê, mas a tela não acende
        } else if !self.screen_on {
            self.wake(now, out);
        } else {
            self.page = Page::Pet;
            self.last_input = now;
            self.needs_invalidate = true;
        }
        self.toast = Some((Toast::Received(msg.gesture), now + TOAST_TIME));
        self.fx.hearts(6, 80.0, 70.0, 45.0);
        self.me_dirty = true;
        // o outro vê o meu 💗 subir: publica já (sem esperar o debounce)
        let snap = self.snapshot(clock);
        out.push(Action::PublishState(snap));
        out.push(Action::SaveState(snap));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn clock() -> Clock {
        Clock { now: Instant::now() + Duration::from_secs(1_000_000), wall: SystemTime::now() }
    }

    fn tap(app: &mut App, c: Clock, x: i32, y: i32) -> Vec<Action> {
        let mut out = app.handle(Event::Down { x, y }, c);
        out.extend(app.handle(Event::Up { x, y }, c.plus_ms(60)));
        out
    }

    fn has_send(actions: &[Action], g: PetGesture) -> bool {
        actions.iter().any(|a| matches!(a, Action::SendPet(m) if m.gesture == g))
    }

    #[test]
    fn tap_on_the_pet_sends_a_scratch_and_vibrates() {
        let c = clock();
        let mut app = App::new(c, None);
        let acts = tap(&mut app, c, 120, 150);
        assert!(has_send(&acts, PetGesture::Scratch));
        assert!(acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Tap))));
        assert!(app.fx().is_active(), "corações");
        // o rosto de 💗 máximo aparece por um instante
        assert!(app.face_override(c.now).is_some());
        assert!(app.face_override(c.plus_ms(2000).now).is_none(), "e some");
    }

    #[test]
    fn double_tap_sends_a_kiss_after_the_first_scratch() {
        let c = clock();
        let mut app = App::new(c, None);
        let a1 = tap(&mut app, c, 100, 100);
        assert!(has_send(&a1, PetGesture::Scratch));
        let c2 = c.plus_ms(200);
        let mut a2 = app.handle(Event::Down { x: 100, y: 100 }, c2);
        a2.extend(app.handle(Event::Up { x: 100, y: 100 }, c2.plus_ms(50)));
        assert!(has_send(&a2, PetGesture::Kiss));
    }

    #[test]
    fn long_press_sends_a_hug_once_and_hearts_keep_coming() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::Down { x: 100, y: 100 }, c);
        let mut sent = 0;
        let mut t = c;
        for _ in 0..40 {
            t = t.plus_ms(30);
            sent += app.tick(t).iter().filter(|a| matches!(a, Action::SendPet(m) if m.gesture == PetGesture::Hug)).count();
        }
        assert_eq!(sent, 1);
        let acts = app.handle(Event::Up { x: 100, y: 100 }, t);
        assert!(!acts.iter().any(|a| matches!(a, Action::SendPet(_))), "soltar depois de segurar não faz mais carinho");
        assert!(app.overlay_active(t.now));
    }

    #[test]
    fn petting_is_limited_per_minute_with_feedback() {
        let c = clock();
        let mut app = App::new(c, None);
        let mut sent = 0;
        let mut denied = false;
        for i in 0..14 {
            let ci = c.plus_ms(i * 700); // dentro de 1 minuto, sem formar toque duplo
            let acts = tap(&mut app, ci, 100, 100);
            sent += acts.iter().filter(|a| matches!(a, Action::SendPet(_))).count();
            denied |= acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Denied)));
            // os taps de 700 ms de distância não viram duplo toque
        }
        assert_eq!(sent as u32, tamagotchi::PET_LIMIT_PER_MINUTE);
        assert!(denied);
        assert!(matches!(app.toast(c.plus_ms(13 * 700 + 100).now), Some(Toast::Tired(s)) if (40..=60).contains(&s)), "mostra quanto falta (cerca de 50 s)");
    }

    #[test]
    fn sleeping_pet_reacts_without_waking() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::PeerState(state::message_from_points([5, 50, 50], c)), c);
        assert!(app.is_peer_sleeping(c.now));
        let before = app.peer_levels(c.now);
        tap(&mut app, c, 100, 100);
        // a pose continua ⚡1 …
        assert_eq!(app.peer_levels(c.now).0, 1);
        assert_eq!(app.peer_levels(c.now).1, before.1);
        // … mas o rosto emprestado é o de 💗5 do mesmo ⚡1
        assert_eq!(app.face_override(c.now), Some(Ui::frame_index(1, 3, 5)));
    }

    #[test]
    fn swipe_left_opens_the_me_page_and_swipe_right_returns() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::Down { x: 200, y: 120 }, c);
        app.handle(Event::Move { x: 140, y: 122 }, c.plus_ms(60));
        app.handle(Event::Up { x: 80, y: 124 }, c.plus_ms(120));
        assert_eq!(app.page(), Page::Me);
        app.take_invalidate();
        app.handle(Event::Down { x: 40, y: 20 }, c.plus_ms(500));
        app.handle(Event::Move { x: 100, y: 22 }, c.plus_ms(560));
        app.handle(Event::Up { x: 170, y: 24 }, c.plus_ms(620));
        assert_eq!(app.page(), Page::Pet);
        assert!(app.take_invalidate(), "voltar ao bichinho repinta a tela");
    }

    fn open_me(app: &mut App, c: Clock) {
        app.handle(Event::Down { x: 200, y: 120 }, c);
        app.handle(Event::Move { x: 140, y: 122 }, c.plus_ms(30));
        app.handle(Event::Up { x: 80, y: 124 }, c.plus_ms(60));
        assert_eq!(app.page(), Page::Me);
    }

    #[test]
    fn dragging_the_energy_bar_sets_energy_and_publishes_after_a_pause() {
        let c = clock();
        let mut app = App::new(c, None);
        open_me(&mut app, c);
        let t = c.plus_ms(500);
        let before = app.me_points(t.now)[0];
        app.handle(Event::Down { x: layout::COLUMN_X[0], y: layout::TRACK_BOTTOM }, t);
        assert_eq!(app.me_points(t.now)[0], before, "encostar não muda nada: espera o primeiro movimento");
        let acts = app.handle(Event::Move { x: layout::COLUMN_X[0] + 3, y: layout::TRACK_TOP }, t.plus_ms(40));
        assert!(acts.is_empty(), "arrastar não publica na hora");
        assert_eq!(app.me_points(t.now)[0], 100);
        assert_eq!(app.drag(), Some(Slider::Energy));
        let up = app.handle(Event::Up { x: layout::COLUMN_X[0], y: layout::TRACK_TOP }, t.plus_ms(80));
        assert!(up.is_empty());
        assert_eq!(app.page(), Page::Me, "arrastar barra não troca de página nem faz carinho");
        // antes do debounce: nada; depois: publica e grava
        assert!(app.tick(t.plus_ms(500)).is_empty());
        let acts = app.tick(t.plus_ms(80 + 1000));
        assert!(acts.iter().any(|a| matches!(a, Action::PublishState(m) if m.energy.points == 100)));
        assert!(acts.iter().any(|a| matches!(a, Action::SaveState(_))));
        assert!(app.tick(t.plus_ms(3000)).iter().all(|a| !matches!(a, Action::PublishState(_))), "só uma vez");
    }

    #[test]
    fn many_moves_publish_once() {
        let c = clock();
        let mut app = App::new(c, None);
        open_me(&mut app, c);
        let t = c.plus_ms(500);
        app.handle(Event::Down { x: layout::COLUMN_X[1], y: 150 }, t);
        for i in 0..20 {
            app.handle(Event::Move { x: layout::COLUMN_X[1], y: 150 - i * 3 }, t.plus_ms(20 * i as u64));
        }
        app.handle(Event::Up { x: layout::COLUMN_X[1], y: 90 }, t.plus_ms(500));
        let mut published = 0;
        for i in 0..40 {
            published += app
                .tick(t.plus_ms(500 + 100 * i))
                .iter()
                .filter(|a| matches!(a, Action::PublishState(_)))
                .count();
        }
        assert_eq!(published, 1);
    }

    #[test]
    fn love_bar_is_read_only() {
        let c = clock();
        let mut app = App::new(c, None);
        open_me(&mut app, c);
        let t = c.plus_ms(500);
        let before = app.me_points(t.now)[2];
        app.handle(Event::Down { x: layout::COLUMN_X[2], y: layout::TRACK_TOP }, t);
        let acts = app.handle(Event::Move { x: layout::COLUMN_X[2], y: layout::TRACK_BOTTOM }, t.plus_ms(30));
        assert!(acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Denied))));
        app.handle(Event::Up { x: layout::COLUMN_X[2], y: layout::TRACK_BOTTOM }, t.plus_ms(60));
        assert_eq!(app.me_points(t.now)[2], before);
        assert_eq!(app.drag(), None);
    }

    #[test]
    fn receiving_a_pet_raises_my_love_wakes_the_screen_and_publishes() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::Button, c); // apaga
        assert!(!app.screen_on());
        let before = app.me_points(c.now)[2];
        let msg = PetMessage::new(1, PetGesture::Kiss, c.wall);
        let acts = app.handle(Event::PetReceived(msg), c.plus_ms(10));
        assert!(app.screen_on());
        assert_eq!(app.page(), Page::Pet);
        assert_eq!(app.me_points(c.now)[2], before + 2);
        assert!(acts.iter().any(|a| matches!(a, Action::ScreenOn)));
        assert!(acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Received))));
        assert!(acts.iter().any(|a| matches!(a, Action::PublishState(m) if m.love.points == before + 2)));
        assert_eq!(app.toast(c.plus_ms(100).now), Some(Toast::Received(PetGesture::Kiss)));
    }

    #[test]
    fn receiving_while_on_the_me_page_goes_back_to_the_pet() {
        let c = clock();
        let mut app = App::new(c, None);
        open_me(&mut app, c);
        app.handle(Event::PetReceived(PetMessage::new(1, PetGesture::Scratch, c.wall)), c.plus_ms(200));
        assert_eq!(app.page(), Page::Pet);
    }

    #[test]
    fn screen_times_out_and_the_waking_touch_is_not_a_pet() {
        let c = clock();
        let mut app = App::new(c, None);
        assert!(app.tick(c.plus_ms(5_000)).is_empty());
        let acts = app.tick(c.plus(SCREEN_TIMEOUT));
        assert!(acts.iter().any(|a| matches!(a, Action::ScreenOff)));
        assert!(!app.screen_on());
        // toca na tela apagada: acende, e esse toque não faz carinho
        let t = c.plus_ms(40_000);
        let acts = tap(&mut app, t, 100, 100);
        assert!(acts.iter().any(|a| matches!(a, Action::ScreenOn)));
        assert!(!acts.iter().any(|a| matches!(a, Action::SendPet(_))));
        assert!(app.screen_on());
        // o próximo já é carinho
        assert!(has_send(&tap(&mut app, t.plus_ms(1000), 100, 100), PetGesture::Scratch));
    }

    #[test]
    fn touching_keeps_the_screen_on() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::Down { x: 100, y: 100 }, c.plus_ms(24_000));
        // segurando por mais que o timeout: não apaga enquanto o dedo está lá
        let acts = app.tick(c.plus(SCREEN_TIMEOUT + Duration::from_secs(5)));
        assert!(!acts.iter().any(|a| matches!(a, Action::ScreenOff)));
    }

    #[test]
    fn button_toggles_the_screen() {
        let c = clock();
        let mut app = App::new(c, None);
        assert!(matches!(app.handle(Event::Button, c).as_slice(), [Action::ScreenOff]));
        assert!(matches!(app.handle(Event::Button, c).as_slice(), [Action::ScreenOn]));
    }

    #[test]
    fn peer_state_changes_the_frame_and_keeps_decaying() {
        let c = clock();
        let mut app = App::new(c, None);
        assert!(!app.peer_known());
        app.handle(Event::PeerState(state::message_from_points([90, 10, 70], c)), c);
        assert!(app.peer_known());
        assert_eq!(app.peer_levels(c.now), (5, 1, 4));
        assert_eq!(app.peer_state_index(c.now), Ui::frame_index(5, 1, 4));
        // 8 h depois ⚡ perdeu 20 pontos: 90 → 70 = nível 4
        assert_eq!(app.peer_levels(c.plus(Duration::from_secs(8 * 3600)).now).0, 4);
    }

    #[test]
    fn saved_state_is_restored_with_the_time_that_passed() {
        let c = clock();
        let saved = state::message_from_points([100, 100, 100], c);
        let later = c.plus(Duration::from_secs(8 * 3600));
        let app = App::new(later, Some(&saved));
        assert_eq!(app.me_points(later.now)[0], 80);
    }

    #[test]
    fn sleeping_peer_emits_z_particles() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::PeerState(state::message_from_points([2, 50, 50], c)), c);
        app.tick(c.plus_ms(20));
        assert!(app.fx().is_active());
    }

    fn swipe_left(app: &mut App, c: Clock) {
        app.handle(Event::Down { x: 200, y: 20 }, c);
        app.handle(Event::Move { x: 140, y: 22 }, c.plus_ms(30));
        app.handle(Event::Up { x: 80, y: 24 }, c.plus_ms(60));
    }

    fn open_messages(app: &mut App, c: Clock) -> Clock {
        swipe_left(app, c);
        let c2 = c.plus_ms(400);
        swipe_left(app, c2);
        assert_eq!(app.page(), Page::Messages);
        c2.plus_ms(400)
    }

    #[test]
    fn pages_chain_pet_me_messages_and_back() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        app.handle(Event::Down { x: 40, y: 20 }, t);
        app.handle(Event::Move { x: 100, y: 22 }, t.plus_ms(30));
        app.handle(Event::Up { x: 170, y: 24 }, t.plus_ms(60));
        assert_eq!(app.page(), Page::Me);
    }

    #[test]
    fn tapping_a_phrase_sends_it_once_and_respects_the_cooldown() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        let (x, y, w, h) = layout::phrase_rect(1); // "Te amo"
        let acts = tap(&mut app, t, x + w / 2, y + h / 2);
        assert!(acts.iter().any(|a| matches!(a, Action::SendMessage(m) if m.phrase == Phrase::LoveYou)));
        assert_eq!(app.sent_flash(t.plus_ms(100).now), Some(Phrase::LoveYou));
        // logo em seguida (dentro de 2 s): negado, não envia
        let again = tap(&mut app, t.plus_ms(500), x + w / 2, y + h / 2);
        assert!(!again.iter().any(|a| matches!(a, Action::SendMessage(_))));
        assert!(again.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Denied))));
        // depois do cooldown, envia de novo
        let later = tap(&mut app, t.plus_ms(3000), x + w / 2, y + h / 2);
        assert!(later.iter().any(|a| matches!(a, Action::SendMessage(_))));
    }

    #[test]
    fn tapping_outside_the_buttons_sends_nothing() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        let acts = tap(&mut app, t, 120, 60); // vão entre colunas
        assert!(!acts.iter().any(|a| matches!(a, Action::SendMessage(_))));
        assert!(!acts.iter().any(|a| matches!(a, Action::SendPet(_))), "na página de mensagens, tocar não faz carinho");
    }

    #[test]
    fn the_flash_expires_and_marks_the_page_dirty() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        let (x, y, w, h) = layout::phrase_rect(0);
        tap(&mut app, t, x + w / 2, y + h / 2);
        app.take_page_dirty();
        app.tick(t.plus_ms(1700));
        assert!(app.take_page_dirty());
        assert_eq!(app.sent_flash(t.plus_ms(1700).now), None);
    }

    #[test]
    fn receiving_a_message_wakes_the_screen_and_shows_the_card_for_a_while() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::Button, c); // apaga
        let msg = TextMessage::new(Phrase::MissYou, c.wall);
        let acts = app.handle(Event::MessageReceived(msg), c.plus_ms(10));
        assert!(app.screen_on());
        assert_eq!(app.page(), Page::Pet);
        assert!(acts.iter().any(|a| matches!(a, Action::ScreenOn)));
        assert!(acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Received))));
        assert_eq!(app.card(c.plus_ms(1000).now), Some(Phrase::MissYou));
        assert!(app.overlay_active(c.plus_ms(1000).now));
        app.tick(c.plus_ms(1000).plus(MESSAGE_CARD_TIME));
        assert_eq!(app.card(c.plus_ms(1000).plus(MESSAGE_CARD_TIME).now), None);
    }

    #[test]
    fn receiving_a_message_while_on_another_page_goes_to_the_pet() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        app.handle(Event::MessageReceived(TextMessage::new(Phrase::GoodNight, t.wall)), t);
        assert_eq!(app.page(), Page::Pet);
    }

    #[test]
    fn swiping_back_from_a_bar_does_not_change_the_value() {
        let c = clock();
        let mut app = App::new(c, None);
        open_me(&mut app, c);
        let t = c.plus_ms(600);
        let before = app.me_points(t.now);
        // dedo cai em cima da barra do ⚡ e desliza para a direita (voltar)
        app.handle(Event::Down { x: layout::COLUMN_X[0], y: 150 }, t);
        app.handle(Event::Move { x: layout::COLUMN_X[0] + 30, y: 152 }, t.plus_ms(30));
        app.handle(Event::Move { x: layout::COLUMN_X[0] + 90, y: 155 }, t.plus_ms(60));
        app.handle(Event::Up { x: layout::COLUMN_X[0] + 150, y: 156 }, t.plus_ms(100));
        assert_eq!(app.me_points(t.now), before, "nenhum status mudou");
        assert_eq!(app.page(), Page::Pet, "e a tela voltou");
        assert!(app.tick(t.plus_ms(3000)).iter().all(|a| !matches!(a, Action::PublishState(_))));
    }

    #[test]
    fn a_light_tap_on_a_bar_sets_it_and_a_tap_on_love_is_denied() {
        let c = clock();
        let mut app = App::new(c, None);
        open_me(&mut app, c);
        let t = c.plus_ms(600);
        app.handle(Event::Down { x: layout::COLUMN_X[1], y: layout::TRACK_TOP + 24 }, t);
        let up = app.handle(Event::Up { x: layout::COLUMN_X[1], y: layout::TRACK_TOP + 24 }, t.plus_ms(60));
        assert!(up.is_empty());
        assert_eq!(app.me_points(t.now)[1], 80);
        app.handle(Event::Down { x: layout::COLUMN_X[2], y: 120 }, t.plus_ms(500));
        let up = app.handle(Event::Up { x: layout::COLUMN_X[2], y: 120 }, t.plus_ms(560));
        assert!(up.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Denied))));
    }

    #[test]
    fn help_is_the_fourth_page_and_swiping_right_goes_back() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        swipe_left(&mut app, t);
        assert_eq!(app.page(), Page::Help);
        // tocar na ajuda não faz carinho nem manda nada
        let acts = tap(&mut app, t.plus_ms(500), 120, 120);
        assert!(acts.is_empty());
        let t2 = t.plus_ms(1000);
        app.handle(Event::Down { x: 40, y: 20 }, t2);
        app.handle(Event::Move { x: 100, y: 22 }, t2.plus_ms(30));
        app.handle(Event::Up { x: 170, y: 24 }, t2.plus_ms(60));
        assert_eq!(app.page(), Page::Messages);
    }

    // ---- ajustes ------------------------------------------------------------------------

    use crate::{
        keyboard::{self, Key, KeyPage},
        settings::HapticMode,
        settings_ui,
        wifi::{AccessPoint, WifiState, WifiStatus},
    };

    fn open_settings(app: &mut App, c: Clock) -> Clock {
        let t = open_messages(app, c);
        swipe_left(app, t);
        let t2 = t.plus_ms(500);
        assert_eq!(app.page(), Page::Help);
        swipe_left(app, t2);
        assert_eq!(app.page(), Page::Settings);
        t2.plus_ms(500)
    }

    /// Toca no centro da linha `i` da tela de ajustes e devolve o relógio 500 ms depois.
    fn tap_row(app: &mut App, c: Clock, i: usize) -> (Vec<Action>, Clock) {
        let (x, y, w, h) = settings_ui::row_rect(i);
        (tap(app, c, x + w / 2, y + h / 2), c.plus_ms(500))
    }

    fn saved(acts: &[Action]) -> Option<&Settings> {
        acts.iter().find_map(|a| if let Action::SaveSettings(s) = a { Some(s) } else { None })
    }

    /// Uma janela de silêncio que contém o minuto atual (fuso dos ajustes).
    fn quiet_now(app: &mut App, c: Clock) {
        let hour = (app.local_minutes(c) / 60) as u8;
        let mut s = app.settings().clone();
        s.quiet = true;
        s.quiet_from = hour;
        s.quiet_to = (hour + 2) % 24;
        app.set_settings(s);
        assert!(app.is_quiet(c));
    }

    #[test]
    fn settings_is_the_fifth_page_and_swiping_right_walks_back_to_help() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_settings(&mut app, c);
        assert_eq!(app.settings_ui().view(), View::Menu);
        // deslizar para a direita no menu volta para a ajuda
        app.handle(Event::Down { x: 40, y: 20 }, t);
        app.handle(Event::Move { x: 100, y: 22 }, t.plus_ms(30));
        app.handle(Event::Up { x: 170, y: 24 }, t.plus_ms(60));
        assert_eq!(app.page(), Page::Help);
    }

    #[test]
    fn changing_the_screen_time_saves_and_takes_effect() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_settings(&mut app, c);
        let (_, t) = tap_row(&mut app, t, 1); // Tela e hora
        assert_eq!(app.settings_ui().view(), View::Display);
        let (acts, t) = tap_row(&mut app, t, 0); // tempo de tela: 25 → 60
        assert_eq!(saved(&acts).map(|s| s.screen_secs), Some(60));
        assert_eq!(app.settings().screen_secs, 60);
        assert!(app.tick(t.plus(Duration::from_secs(30))).iter().all(|a| !matches!(a, Action::ScreenOff)), "30 s depois ainda acesa");
        assert!(app.tick(t.plus(Duration::from_secs(61))).iter().any(|a| matches!(a, Action::ScreenOff)));
    }

    #[test]
    fn ten_seconds_setting_turns_the_screen_off_sooner() {
        let c = clock();
        let mut app = App::new(c, None);
        let mut s = app.settings().clone();
        s.screen_secs = 10;
        app.set_settings(s);
        assert!(app.tick(c.plus(Duration::from_secs(11))).iter().any(|a| matches!(a, Action::ScreenOff)));
    }

    #[test]
    fn typing_a_password_keeps_the_screen_on_longer() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_settings(&mut app, c);
        let (_, t) = tap_row(&mut app, t, 0); // Wi-Fi
        app.handle(Event::WifiScan(vec![AccessPoint { ssid: "casa".into(), rssi: -50, secure: true }]), t);
        let (_, t) = tap_row(&mut app, t, 1);
        assert_eq!(app.settings_ui().view(), View::Password);
        assert!(app.screen_timeout() >= Duration::from_secs(90));
        assert!(app.tick(t.plus(Duration::from_secs(40))).iter().all(|a| !matches!(a, Action::ScreenOff)));
    }

    #[test]
    fn the_wifi_flow_scans_asks_for_the_password_and_connects() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_settings(&mut app, c);
        let (acts, t) = tap_row(&mut app, t, 0);
        assert!(acts.iter().any(|a| matches!(a, Action::WifiScan)), "entrar em Wi-Fi já busca as redes");
        app.handle(Event::WifiScan(vec![AccessPoint { ssid: "casa".into(), rssi: -50, secure: true }]), t);
        let (_, mut t) = tap_row(&mut app, t, 1);
        for ch in "senhasegura".chars() {
            let cell = keyboard::layout(KeyPage::Lower).into_iter().find(|c| c.key == Key::Char(ch)).unwrap();
            tap(&mut app, t, cell.x + cell.w / 2, cell.y + cell.h / 2);
            t = t.plus_ms(500);
        }
        let ok = keyboard::layout(KeyPage::Lower).into_iter().find(|c| c.key == Key::Ok).unwrap();
        let acts = tap(&mut app, t, ok.x + 10, ok.y + 10);
        assert!(acts.iter().any(|a| matches!(a, Action::WifiConnect { ssid, password } if ssid == "casa" && password == "senhasegura")));
        assert_eq!(app.settings_ui().view(), View::Wifi);
    }

    #[test]
    fn forgetting_the_network_asks_twice() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_settings(&mut app, c);
        let (_, t) = tap_row(&mut app, t, 0);
        app.handle(
            Event::Info(SysInfo { wifi: WifiStatus { state: WifiState::Connected, ssid: "casa".into(), ..Default::default() }, ..Default::default() }),
            t,
        );
        let (first, t) = tap_row(&mut app, t, 0);
        assert!(!first.iter().any(|a| matches!(a, Action::WifiForget)));
        let (second, _) = tap_row(&mut app, t, 0);
        assert!(second.iter().any(|a| matches!(a, Action::WifiForget)));
    }

    #[test]
    fn vibration_off_silences_everything_but_the_test_button() {
        let c = clock();
        let mut app = App::new(c, None);
        let mut s = app.settings().clone();
        s.haptics = HapticMode::Off;
        app.set_settings(s);
        let acts = tap(&mut app, c, 120, 150);
        assert!(has_send(&acts, PetGesture::Scratch), "o carinho sai mesmo sem vibrar");
        assert!(!acts.iter().any(|a| matches!(a, Action::Vibrate(_))));
        // o botão de testar passa por cima
        let t = open_settings(&mut app, c.plus_ms(2000));
        let (_, t) = tap_row(&mut app, t, 2); // Avisos
        let (acts, _) = tap_row(&mut app, t, 4); // Testar vibracao
        assert!(acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Received))));
    }

    #[test]
    fn receive_only_keeps_just_the_received_buzz() {
        let c = clock();
        let mut app = App::new(c, None);
        let mut s = app.settings().clone();
        s.haptics = HapticMode::ReceiveOnly;
        app.set_settings(s);
        assert!(!tap(&mut app, c, 120, 150).iter().any(|a| matches!(a, Action::Vibrate(_))));
        let acts = app.handle(Event::PetReceived(PetMessage::new(1, PetGesture::Scratch, c.wall)), c.plus_ms(900));
        assert!(acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Received))));
    }

    #[test]
    fn quiet_hours_keep_the_buzz_and_the_screen_off_but_the_love_still_arrives() {
        let c = clock();
        let mut app = App::new(c, None);
        quiet_now(&mut app, c);
        app.handle(Event::Button, c.plus_ms(10)); // apaga a tela
        let before = app.me_points(c.now)[2];
        let acts = app.handle(Event::PetReceived(PetMessage::new(1, PetGesture::Kiss, c.wall)), c.plus_ms(100));
        assert!(!acts.iter().any(|a| matches!(a, Action::Vibrate(_) | Action::ScreenOn)));
        assert!(!app.screen_on());
        assert_eq!(app.me_points(c.now)[2], before + 2, "o 💗 sobe do mesmo jeito");
        assert!(acts.iter().any(|a| matches!(a, Action::PublishState(_))), "e o outro vê");
    }

    #[test]
    fn a_message_received_in_quiet_hours_waits_for_you_to_wake_the_watch() {
        let c = clock();
        let mut app = App::new(c, None);
        quiet_now(&mut app, c);
        app.handle(Event::Button, c.plus_ms(10));
        let acts = app.handle(Event::MessageReceived(TextMessage::new(Phrase::GoodNight, c.wall)), c.plus_ms(100));
        assert!(!acts.iter().any(|a| matches!(a, Action::ScreenOn | Action::Vibrate(_))));
        assert!(app.card(c.plus_ms(150).now).is_none(), "ainda apagada: nada na tela");
        app.handle(Event::Button, c.plus_ms(30_000));
        assert_eq!(app.card(c.plus_ms(30_100).now), Some(Phrase::GoodNight));
    }

    #[test]
    fn outside_quiet_hours_a_received_message_still_wakes_the_screen() {
        let c = clock();
        let mut app = App::new(c, None);
        let mut s = app.settings().clone();
        s.quiet = true;
        let hour = (app.local_minutes(c) / 60) as u8;
        s.quiet_from = (hour + 5) % 24;
        s.quiet_to = (hour + 7) % 24;
        app.set_settings(s);
        assert!(!app.is_quiet(c));
        app.handle(Event::Button, c.plus_ms(10));
        let acts = app.handle(Event::MessageReceived(TextMessage::new(Phrase::LoveYou, c.wall)), c.plus_ms(100));
        assert!(acts.iter().any(|a| matches!(a, Action::ScreenOn)));
    }

    #[test]
    fn restarting_the_pet_asks_twice_then_goes_back_to_50() {
        let c = clock();
        let mut app = App::new(c, None);
        app.handle(Event::Down { x: layout::COLUMN_X[0], y: 120 }, c); // mexe nas barras antes? não: usa o estado inicial
        app.handle(Event::Up { x: layout::COLUMN_X[0], y: 120 }, c.plus_ms(60));
        let t = open_settings(&mut app, c.plus_ms(1000));
        let (_, t) = tap_row(&mut app, t, 4); // Avancado
        let (first, t) = tap_row(&mut app, t, 0);
        assert!(!first.iter().any(|a| matches!(a, Action::PublishState(_))), "o primeiro toque só pergunta");
        let (second, _) = tap_row(&mut app, t, 0);
        let snap = second.iter().find_map(|a| if let Action::PublishState(m) = a { Some(m) } else { None }).expect("publica o novo estado");
        assert_eq!((snap.energy.points, snap.fire.points, snap.love.points), (50, 50, 50));
        assert!(second.iter().any(|a| matches!(a, Action::SaveState(_))));
    }

    #[test]
    fn restoring_settings_keeps_the_time_zone() {
        let c = clock();
        let mut app = App::new(c, None);
        let mut s = app.settings().clone();
        s.utc_offset_min = -180;
        s.screen_secs = 60;
        s.haptics = HapticMode::Off;
        app.set_settings(s);
        let t = open_settings(&mut app, c);
        let (_, t) = tap_row(&mut app, t, 4);
        tap_row(&mut app, t, 1);
        let (acts, _) = tap_row(&mut app, t, 1);
        let s = saved(&acts).expect("grava os ajustes restaurados");
        assert_eq!(s.screen_secs, 25);
        assert_eq!(s.haptics, HapticMode::All);
        assert_eq!(s.utc_offset_min, -180, "o fuso fica");
    }

    #[test]
    fn restart_saves_the_pet_first() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_settings(&mut app, c);
        let (_, t) = tap_row(&mut app, t, 4);
        tap_row(&mut app, t, 2);
        let (acts, _) = tap_row(&mut app, t, 2);
        let save = acts.iter().position(|a| matches!(a, Action::SaveState(_)));
        let restart = acts.iter().position(|a| matches!(a, Action::Restart));
        assert!(save.is_some() && restart.is_some() && save < restart);
    }

    #[test]
    fn the_time_zone_setting_moves_the_local_time() {
        let c = clock();
        let mut app = App::new(c, None);
        let utc = app.local_minutes(c);
        let mut s = app.settings().clone();
        s.utc_offset_min = 120;
        app.set_settings(s);
        assert_eq!(app.local_minutes(c), (utc + 120) % 1440);
    }

    #[test]
    fn info_updates_only_mark_the_settings_page_dirty_while_it_is_open() {
        let c = clock();
        let mut app = App::new(c, None);
        app.take_page_dirty();
        app.handle(Event::Info(SysInfo { mqtt: Some(true), ..Default::default() }), c);
        assert!(!app.take_page_dirty(), "no bichinho não há o que redesenhar");
        let t = open_settings(&mut app, c.plus_ms(100));
        app.take_page_dirty();
        app.handle(Event::Info(SysInfo { mqtt: Some(false), ..Default::default() }), t);
        assert!(app.take_page_dirty());
    }

    #[test]
    fn insisting_during_the_cooldown_neither_sends_nor_extends_it() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        let (x, y, w, h) = layout::phrase_rect(2);
        let (px, py) = (x + w / 2, y + h / 2);
        assert!(tap(&mut app, t, px, py).iter().any(|a| matches!(a, Action::SendMessage(_))));
        // 3 tentativas em 1,5 s (500 ms entre elas, para não virar toque duplo): nenhuma envia, todas avisam
        for i in 1..=3 {
            let acts = tap(&mut app, t.plus_ms(i * 500), px, py);
            assert!(!acts.iter().any(|a| matches!(a, Action::SendMessage(_))), "tentativa {i}");
            assert!(acts.iter().any(|a| matches!(a, Action::Vibrate(Haptic::Denied))));
            assert!(app.message_denied(t.plus_ms(i * 500 + 70).now));
        }
        // 2 s depois do ÚLTIMO ENVIO (não da última tentativa) já pode mandar
        assert!(tap(&mut app, t.plus_ms(2100), px, py).iter().any(|a| matches!(a, Action::SendMessage(_))));
    }

    #[test]
    fn the_wait_notice_expires_and_redraws_the_page() {
        let c = clock();
        let mut app = App::new(c, None);
        let t = open_messages(&mut app, c);
        let (x, y, w, h) = layout::phrase_rect(0);
        tap(&mut app, t, x + w / 2, y + h / 2);
        tap(&mut app, t.plus_ms(500), x + w / 2, y + h / 2);
        app.take_page_dirty();
        app.tick(t.plus_ms(2500));
        assert!(!app.message_denied(t.plus_ms(2500).now));
        assert!(app.take_page_dirty());
    }

    #[test]
    fn pets_over_the_limit_are_dropped_not_queued_and_free_up_gradually() {
        let c = clock();
        let mut app = App::new(c, None);
        // 10 carinhos em 7 s: todos passam
        for i in 0..10 {
            assert!(tap(&mut app, c.plus_ms(i * 700), 100, 100).iter().any(|a| matches!(a, Action::SendPet(_))), "{i}");
        }
        // insistir não acumula nada: continuam negados
        for i in 0..5 {
            let acts = tap(&mut app, c.plus_ms(8000 + i * 700), 100, 100);
            assert!(!acts.iter().any(|a| matches!(a, Action::SendPet(_))));
        }
        // quando o carinho mais antigo sai da janela de 60 s, abre UMA vaga
        let acts = tap(&mut app, c.plus_ms(60_500), 100, 100);
        assert!(acts.iter().any(|a| matches!(a, Action::SendPet(_))));
        // 100 ms depois ainda não saiu o segundo mais antigo (ele saiu às 60 s + 760 ms): negado
        let again = tap(&mut app, c.plus_ms(60_600), 100, 100);
        assert!(!again.iter().any(|a| matches!(a, Action::SendPet(_))), "só uma vaga abriu");
    }
}

