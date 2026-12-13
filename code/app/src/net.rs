//! A parte da rede que não depende de hardware: nomes dos tópicos, o que vira publicação,
//! o que chega vira `Event`, e descarte de mensagens repetidas (QoS 1 pode entregar 2×).
//!
//! ```text
//!  amuleto/<dono>/estado    (retido, QoS 1)   ⚡🔥💗 de <dono>; quem entra depois recebe o último
//!  amuleto/<dono>/carinho   (QoS 1)           cafuné / abraço / beijo de <dono> para o outro
//!  amuleto/<dono>/mensagem  (QoS 1)           frase pronta de <dono> para o outro
//!  amuleto/<dono>/online    (retido, QoS 1)   "online" / "offline" (o "offline" é o Last Will)
//! ```
//! Cada relógio publica só nos tópicos do próprio dono e assina os do outro.

use std::time::SystemTime;

use tamagotchi::message::{PetMessage, StateMessage, TextMessage};

use crate::app::{Action, Event};

/// De quem é este relógio. (Ele mostra o bichinho do OUTRO.)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// a coelhinha 🐰 (o relógio dela mostra a raposa)
    Rabbit,
    /// a raposa 🦊 (o relógio dele(a) mostra a coelhinha)
    Fox,
}

impl Owner {
    pub fn name(self) -> &'static str {
        match self {
            Owner::Rabbit => "coelhinha",
            Owner::Fox => "raposa",
        }
    }

    pub fn other(self) -> Owner {
        match self {
            Owner::Rabbit => Owner::Fox,
            Owner::Fox => Owner::Rabbit,
        }
    }

    pub fn parse(text: &str) -> Option<Owner> {
        match text.trim().to_lowercase().as_str() {
            "coelhinha" | "bunny" | "coelha" => Some(Owner::Rabbit),
            "raposa" | "fox" => Some(Owner::Fox),
            _ => None,
        }
    }

    /// Qual arte este relógio carrega (a do outro): `fox` ou `bunny`.
    pub fn art_shown(self) -> &'static str {
        match self.other() {
            Owner::Rabbit => "bunny",
            Owner::Fox => "fox",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topics {
    pub me: Owner,
    pub state_out: String,
    pub pet_out: String,
    pub text_out: String,
    pub online_out: String,
    pub state_in: String,
    pub pet_in: String,
    pub text_in: String,
    pub online_in: String,
}

fn topic(owner: Owner, leaf: &str) -> String {
    format!("amuleto/{}/{leaf}", owner.name())
}

impl Topics {
    pub fn new(me: Owner) -> Self {
        let other = me.other();
        Self {
            me,
            state_out: topic(me, "estado"),
            pet_out: topic(me, "carinho"),
            text_out: topic(me, "mensagem"),
            online_out: topic(me, "online"),
            state_in: topic(other, "estado"),
            pet_in: topic(other, "carinho"),
            text_in: topic(other, "mensagem"),
            online_in: topic(other, "online"),
        }
    }

    /// Os tópicos do outro, para assinar.
    pub fn subscriptions(&self) -> [&str; 4] {
        [&self.state_in, &self.pet_in, &self.text_in, &self.online_in]
    }

    /// Client id fixo (sessão persistente: o broker guarda o que chegar enquanto dormimos).
    pub fn client_id(&self) -> String {
        format!("amuleto-{}", self.me.name())
    }
}

/// Uma publicação MQTT pronta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outbound {
    pub topic: String,
    pub payload: String,
    pub retain: bool,
}

/// O que uma `Action` do app vira na rede (a maioria das ações não vai para a rede).
pub fn outbound_for(action: &Action, topics: &Topics) -> Option<Outbound> {
    match action {
        Action::SendPet(m) => Some(Outbound { topic: topics.pet_out.clone(), payload: m.encode().ok()?, retain: false }),
        Action::SendMessage(m) => Some(Outbound { topic: topics.text_out.clone(), payload: m.encode().ok()?, retain: false }),
        Action::PublishState(m) => outbound_state(m, topics),
        _ => None,
    }
}

pub fn outbound_state(state: &StateMessage, topics: &Topics) -> Option<Outbound> {
    Some(Outbound { topic: topics.state_out.clone(), payload: state.encode().ok()?, retain: true })
}

pub fn online_message(topics: &Topics, online: bool) -> Outbound {
    Outbound { topic: topics.online_out.clone(), payload: (if online { "online" } else { "offline" }).into(), retain: true }
}

/// O que chegou da rede.
#[derive(Debug)]
pub enum Inbound {
    Event(Event),
    Online(bool),
}

/// Lembra das últimas mensagens vistas para ignorar a segunda entrega do QoS 1.
#[derive(Default)]
pub struct Dedup {
    seen: Vec<(u8, SystemTime, u8)>,
}

impl Dedup {
    const KEEP: usize = 32;

    /// `true` se é a primeira vez que vejo (e passa a lembrar).
    fn first_time(&mut self, kind: u8, at: SystemTime, tag: u8) -> bool {
        let key = (kind, at, tag);
        if self.seen.contains(&key) {
            return false;
        }
        if self.seen.len() >= Self::KEEP {
            self.seen.remove(0);
        }
        self.seen.push(key);
        true
    }
}

/// Lê o que chegou. `Ok(None)` = ignorar (repetida, ou tópico que não é meu); `Err` = lixo (só registrar).
pub fn inbound(topics: &Topics, topic: &str, payload: &[u8], dedup: &mut Dedup) -> Result<Option<Inbound>, String> {
    let text = || std::str::from_utf8(payload).map_err(|e| format!("payload não é texto: {e}"));
    if topic == topics.state_in {
        let m = StateMessage::decode(text()?).map_err(|e| e.to_string())?;
        Ok(Some(Inbound::Event(Event::PeerState(m))))
    } else if topic == topics.pet_in {
        let m = PetMessage::decode(text()?).map_err(|e| e.to_string())?;
        // o gesto entra na chave: dois gestos no mesmo instante não se confundem
        let tag = m.gesture as u8;
        Ok(dedup.first_time(1, m.sent_at, tag).then_some(Inbound::Event(Event::PetReceived(m))))
    } else if topic == topics.text_in {
        let m = TextMessage::decode(text()?).map_err(|e| e.to_string())?;
        let tag = m.phrase as u8;
        Ok(dedup.first_time(2, m.sent_at, tag).then_some(Inbound::Event(Event::MessageReceived(m))))
    } else if topic == topics.online_in {
        Ok(Some(Inbound::Online(text()?.trim() == "online")))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, UNIX_EPOCH};
    use tamagotchi::message::{Gesture, Phrase};

    fn t(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_800_000_000 + secs)
    }

    #[test]
    fn each_watch_publishes_its_own_topics_and_subscribes_to_the_others() {
        let rabbit = Topics::new(Owner::Rabbit);
        let fox = Topics::new(Owner::Fox);
        assert_eq!(rabbit.state_out, "amuleto/coelhinha/estado");
        assert_eq!(rabbit.text_in, "amuleto/raposa/mensagem");
        // o que um publica é exatamente o que o outro assina
        assert_eq!(rabbit.state_out, fox.state_in);
        assert_eq!(rabbit.pet_out, fox.pet_in);
        assert_eq!(rabbit.text_out, fox.text_in);
        assert_eq!(rabbit.online_out, fox.online_in);
        assert_eq!(fox.pet_out, rabbit.pet_in);
        assert_ne!(rabbit.client_id(), fox.client_id());
    }

    #[test]
    fn owner_parsing_and_shown_art() {
        assert_eq!(Owner::parse(" Coelhinha "), Some(Owner::Rabbit));
        assert_eq!(Owner::parse("fox"), Some(Owner::Fox));
        assert_eq!(Owner::parse(""), None);
        assert_eq!(Owner::Rabbit.art_shown(), "fox", "o relógio da coelhinha mostra a raposa");
        assert_eq!(Owner::Fox.art_shown(), "bunny");
    }

    #[test]
    fn actions_become_the_right_publications() {
        let topics = Topics::new(Owner::Rabbit);
        let pet = Action::SendPet(PetMessage::new(1, Gesture::Kiss, t(0)));
        let o = outbound_for(&pet, &topics).unwrap();
        assert_eq!(o.topic, "amuleto/coelhinha/carinho");
        assert!(!o.retain && o.payload.contains("kiss"));

        let msg = Action::SendMessage(TextMessage::new(Phrase::LoveYou, t(0)));
        let o = outbound_for(&msg, &topics).unwrap();
        assert_eq!(o.topic, "amuleto/coelhinha/mensagem");
        assert!(o.payload.contains("love_you"));

        let state = Action::PublishState(crate::state::message_from_points([10, 20, 30], crate::Clock { now: std::time::Instant::now(), wall: t(0) }));
        let o = outbound_for(&state, &topics).unwrap();
        assert_eq!(o.topic, "amuleto/coelhinha/estado");
        assert!(o.retain, "o estado é retido: quem entra depois recebe o último");

        assert!(outbound_for(&Action::ScreenOff, &topics).is_none());
        assert!(outbound_for(&Action::Vibrate(crate::Haptic::Tap), &topics).is_none());
    }

    #[test]
    fn what_one_watch_sends_the_other_receives() {
        let rabbit = Topics::new(Owner::Rabbit);
        let fox = Topics::new(Owner::Fox);
        let sent = outbound_for(&Action::SendMessage(TextMessage::new(Phrase::MissYou, t(5))), &rabbit).unwrap();
        let got = inbound(&fox, &sent.topic, sent.payload.as_bytes(), &mut Dedup::default()).unwrap();
        assert!(matches!(got, Some(Inbound::Event(Event::MessageReceived(m))) if m.phrase == Phrase::MissYou));

        let sent = outbound_for(&Action::SendPet(PetMessage::new(1, Gesture::Hug, t(6))), &fox).unwrap();
        let got = inbound(&rabbit, &sent.topic, sent.payload.as_bytes(), &mut Dedup::default()).unwrap();
        assert!(matches!(got, Some(Inbound::Event(Event::PetReceived(m))) if m.gesture == Gesture::Hug));
    }

    #[test]
    fn my_own_topics_are_not_accepted_back() {
        let rabbit = Topics::new(Owner::Rabbit);
        let sent = outbound_for(&Action::SendMessage(TextMessage::new(Phrase::MissYou, t(5))), &rabbit).unwrap();
        assert!(inbound(&rabbit, &sent.topic, sent.payload.as_bytes(), &mut Dedup::default()).unwrap().is_none());
    }

    #[test]
    fn a_repeated_delivery_is_dropped_but_a_new_message_is_not() {
        let fox = Topics::new(Owner::Fox);
        let mut dedup = Dedup::default();
        let m = TextMessage::new(Phrase::GoodNight, t(1)).encode().unwrap();
        assert!(inbound(&fox, &fox.text_in, m.as_bytes(), &mut dedup).unwrap().is_some());
        assert!(inbound(&fox, &fox.text_in, m.as_bytes(), &mut dedup).unwrap().is_none(), "QoS 1 entregou duas vezes");
        let m2 = TextMessage::new(Phrase::GoodNight, t(9)).encode().unwrap();
        assert!(inbound(&fox, &fox.text_in, m2.as_bytes(), &mut dedup).unwrap().is_some());

        let p = PetMessage::new(1, Gesture::Scratch, t(2)).encode().unwrap();
        assert!(inbound(&fox, &fox.pet_in, p.as_bytes(), &mut dedup).unwrap().is_some());
        assert!(inbound(&fox, &fox.pet_in, p.as_bytes(), &mut dedup).unwrap().is_none());
    }

    #[test]
    fn the_peer_state_is_never_deduplicated() {
        let fox = Topics::new(Owner::Fox);
        let mut dedup = Dedup::default();
        let s = crate::state::message_from_points([10, 20, 30], crate::Clock { now: std::time::Instant::now(), wall: t(0) }).encode().unwrap();
        for _ in 0..3 {
            assert!(inbound(&fox, &fox.state_in, s.as_bytes(), &mut dedup).unwrap().is_some());
        }
    }

    #[test]
    fn garbage_is_an_error_and_unknown_topics_are_ignored() {
        let fox = Topics::new(Owner::Fox);
        let mut dedup = Dedup::default();
        assert!(inbound(&fox, &fox.text_in, b"{nao e json", &mut dedup).is_err());
        assert!(inbound(&fox, &fox.text_in, &[0xFF, 0xFE], &mut dedup).is_err());
        assert!(inbound(&fox, &fox.state_in, br#"{"version":99}"#, &mut dedup).is_err());
        assert!(inbound(&fox, "outra/coisa", b"x", &mut dedup).unwrap().is_none());
    }

    #[test]
    fn online_flag_is_read_from_the_payload() {
        let fox = Topics::new(Owner::Fox);
        let mut d = Dedup::default();
        assert!(matches!(inbound(&fox, &fox.online_in, b"online", &mut d), Ok(Some(Inbound::Online(true)))));
        assert!(matches!(inbound(&fox, &fox.online_in, b"offline", &mut d), Ok(Some(Inbound::Online(false)))));
        let rabbit = Topics::new(Owner::Rabbit);
        assert_eq!(online_message(&rabbit, false).payload, "offline");
        assert!(online_message(&rabbit, true).retain);
    }
}
