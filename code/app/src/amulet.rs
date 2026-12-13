//! `Amulet` = lógica (`App`) + desenho (`Scene` do bichinho e a segunda tela).
//! É o que o simulador e o firmware usam, do mesmo jeito.

use std::time::Instant;

use embedded_graphics::{image::Image, image::ImageRaw, pixelcolor::Rgb565, prelude::*};
use tamagotchi::message::StateMessage;
use ui::{Canvas, Pack, PackError, Scene, ShowError, Sprites};

use crate::{
    app::{Action, App, Event, Page},
    clock::Clock,
    daypart, pages, settings_draw,
    settings::Settings,
};

pub struct Amulet<'a> {
    app: App,
    scene: Scene<'a>,
    start: Instant,
    /// Quadro inteiro da segunda tela (240×240×2 bytes).
    page_buf: Vec<u8>,
    drawn_page: Option<Page>,
    last_me_signature: Option<([u8; 3], Option<crate::app::Battery>)>,
    /// O minuto que a tela de ajustes mostrou por último (a linha "Agora" só muda a cada minuto).
    last_settings_minute: Option<u32>,
}

impl<'a> Amulet<'a> {
    /// `backgrounds`/`sprites`: os bytes dos `.pack` do bicho que ESTE relógio mostra.
    pub fn new(backgrounds: &'a [u8], sprites: &'a [u8], clock: Clock, saved: Option<&StateMessage>) -> Result<Self, PackError> {
        let scene = Scene::new(Pack::parse(backgrounds)?, Sprites::parse(sprites)?)?;
        Ok(Self {
            app: App::new(clock, saved),
            scene,
            start: clock.now,
            page_buf: vec![0; Canvas::required_len(240, 240)],
            drawn_page: None,
            last_me_signature: None,
            last_settings_minute: None,
        })
    }

    pub fn app(&self) -> &App {
        &self.app
    }

    pub fn handle(&mut self, event: Event, clock: Clock) -> Vec<Action> {
        self.app.handle(event, clock)
    }

    pub fn tick(&mut self, clock: Clock) -> Vec<Action> {
        self.app.tick(clock)
    }

    /// Quanto o laço principal pode dormir até o próximo quadro: rápido enquanto algo anima
    /// ou o dedo está na tela, devagar quando o bichinho só respira.
    pub fn frame_interval_ms(&self, clock: Clock) -> u64 {
        if !self.app.screen_on() {
            50
        } else if self.app.overlay_active(clock.now) || self.app.drag().is_some() {
            33
        } else {
            20
        }
    }

    /// Brilho da luz da tela (%) agora: o fixo dos ajustes, ou (automático) o da hora do dia, baixo à noite.
    pub fn backlight_percent(&self, clock: Clock) -> u8 {
        let automatic = daypart::brightness_for(self.app.local_minutes(clock));
        self.app.settings().backlight_percent(automatic)
    }

    /// Troca os ajustes (na partida: os gravados) e redesenha tudo.
    pub fn set_settings(&mut self, settings: Settings) {
        self.app.set_settings(settings);
    }

    /// Desenha o que mudou. Devolve `true` se mandou algo para a tela.
    pub fn draw<D>(&mut self, screen: &mut D, clock: Clock) -> Result<bool, ShowError<D::Error>>
    where
        D: DrawTarget<Color = Rgb565>,
    {
        if !self.app.screen_on() {
            return Ok(false);
        }
        let now = clock.now;
        let invalidated = self.app.take_invalidate();
        match self.app.page() {
            Page::Pet => {
                if invalidated || self.drawn_page != Some(Page::Pet) {
                    self.scene.invalidate();
                    self.drawn_page = Some(Page::Pet);
                }
                let tint = if self.app.settings().scenery_by_time {
                    daypart::tint_for(self.app.local_minutes(clock))
                } else {
                    ui::Tint::NONE
                };
                self.scene.set_tint(tint);
                self.scene.set_state(self.app.peer_state_index(now))?;
                self.scene.set_face_override(self.app.face_override(now))?;
                let elapsed = now.saturating_duration_since(self.start).as_millis() as u32;
                let animating = self.app.overlay_active(now);
                let app = &self.app;
                let toast = app.toast(now);
                let card = app.card(now);
                self.scene.draw_with(screen, elapsed, animating, |canvas| {
                    app.fx().draw(canvas);
                    if let Some(t) = toast {
                        pages::draw_toast(canvas, t);
                    }
                    if let Some(p) = card {
                        pages::draw_card(canvas, p);
                    }
                })
            }
            Page::Help => {
                let dirty = self.app.take_page_dirty() || invalidated || self.drawn_page != Some(Page::Help);
                if !dirty {
                    return Ok(false);
                }
                pages::draw_help_page(&mut Canvas::new(&mut self.page_buf, 240, 240));
                let raw = ImageRaw::<Rgb565>::new(&self.page_buf, 240);
                Image::new(&raw, Point::zero()).draw(screen).map_err(ShowError::Draw)?;
                self.drawn_page = Some(Page::Help);
                Ok(true)
            }
            Page::Settings => {
                let dirty = self.app.take_page_dirty()
                    | self.app.settings_ui_mut().take_dirty()
                    || invalidated
                    || self.drawn_page != Some(Page::Settings)
                    || self.last_settings_minute != Some(self.app.local_minutes(clock));
                if !dirty {
                    return Ok(false);
                }
                let minutes = self.app.local_minutes(clock);
                settings_draw::draw_settings(
                    &mut Canvas::new(&mut self.page_buf, 240, 240),
                    self.app.settings_ui(),
                    self.app.settings(),
                    minutes,
                    self.app.battery(),
                    now,
                );
                let raw = ImageRaw::<Rgb565>::new(&self.page_buf, 240);
                Image::new(&raw, Point::zero()).draw(screen).map_err(ShowError::Draw)?;
                self.drawn_page = Some(Page::Settings);
                self.last_settings_minute = Some(minutes);
                Ok(true)
            }
            Page::Messages => {
                let dirty = self.app.take_page_dirty() || invalidated || self.drawn_page != Some(Page::Messages);
                if !dirty {
                    return Ok(false);
                }
                pages::draw_messages_page(
                    &mut Canvas::new(&mut self.page_buf, 240, 240),
                    self.app.sent_flash(now),
                    self.app.message_denied(now),
                );
                let raw = ImageRaw::<Rgb565>::new(&self.page_buf, 240);
                Image::new(&raw, Point::zero()).draw(screen).map_err(ShowError::Draw)?;
                self.drawn_page = Some(Page::Messages);
                Ok(true)
            }
            Page::Me => {
                let points = self.app.me_points(now);
                let signature = (points, self.app.battery());
                let dirty = self.app.take_page_dirty()
                    || invalidated
                    || self.drawn_page != Some(Page::Me)
                    || self.last_me_signature != Some(signature);
                if !dirty {
                    return Ok(false);
                }
                pages::draw_me_page(
                    &mut Canvas::new(&mut self.page_buf, 240, 240),
                    points,
                    self.app.battery(),
                    self.app.drag(),
                );
                let raw = ImageRaw::<Rgb565>::new(&self.page_buf, 240);
                Image::new(&raw, Point::zero()).draw(screen).map_err(ShowError::Draw)?;
                self.drawn_page = Some(Page::Me);
                self.last_me_signature = Some(signature);
                Ok(true)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state;
    use core::convert::Infallible;
    use embedded_graphics::Pixel;
    use std::time::{Duration, SystemTime};

    struct Fb {
        px: Vec<Rgb565>,
        writes: usize,
    }
    impl Fb {
        fn new() -> Self {
            Self { px: vec![Rgb565::BLACK; 240 * 240], writes: 0 }
        }
    }
    impl OriginDimensions for Fb {
        fn size(&self) -> Size {
            Size::new(240, 240)
        }
    }
    impl DrawTarget for Fb {
        type Color = Rgb565;
        type Error = Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), Infallible> {
            for Pixel(p, c) in pixels {
                if (0..240).contains(&p.x) && (0..240).contains(&p.y) {
                    self.px[p.y as usize * 240 + p.x as usize] = c;
                    self.writes += 1;
                }
            }
            Ok(())
        }
    }

    fn clock() -> Clock {
        Clock { now: Instant::now() + Duration::from_secs(1_000_000), wall: SystemTime::now() }
    }

    fn amulet(c: Clock) -> Amulet<'static> {
        Amulet::new(
            include_bytes!("../../ui/assets/fox_bg.pack"),
            include_bytes!("../../ui/assets/fox_sprites.pack"),
            c,
            None,
        )
        .unwrap()
    }

    #[test]
    fn first_draw_shows_the_pet_then_idles() {
        let c = clock();
        let mut a = amulet(c);
        let mut fb = Fb::new();
        assert!(a.draw(&mut fb, c).unwrap());
        assert!(fb.writes >= 240 * 240);
        assert!(!a.draw(&mut fb, c.plus_ms(30)).unwrap(), "mesma fase, nada anima");
    }

    #[test]
    fn peer_state_change_repaints() {
        let c = clock();
        let mut a = amulet(c);
        let mut fb = Fb::new();
        a.draw(&mut fb, c).unwrap();
        a.handle(Event::PeerState(state::message_from_points([90, 90, 90], c)), c);
        let mut fb2 = Fb::new();
        assert!(a.draw(&mut fb2, c.plus_ms(10)).unwrap());
        assert!(fb.px != fb2.px);
    }

    #[test]
    fn tap_animates_hearts_over_the_pet_and_they_finish() {
        let c = clock();
        let mut a = amulet(c);
        let mut fb = Fb::new();
        a.draw(&mut fb, c).unwrap();
        a.handle(Event::Down { x: 120, y: 150 }, c.plus_ms(10));
        a.handle(Event::Up { x: 120, y: 150 }, c.plus_ms(60));
        // com corações ativos, redesenha mesmo dentro da mesma fase
        let mut t = c.plus_ms(80);
        let mut redraws = 0;
        for _ in 0..10 {
            t = t.plus_ms(33);
            a.tick(t);
            if a.draw(&mut fb, t).unwrap() {
                redraws += 1;
            }
        }
        assert!(redraws >= 8, "overlay anima a cada quadro: {redraws}");
        // 5 s depois tudo acabou e voltou a só respirar
        for _ in 0..200 {
            t = t.plus_ms(33);
            a.tick(t);
            a.draw(&mut fb, t).unwrap();
        }
        assert!(!a.app().overlay_active(t.now));
    }

    #[test]
    fn me_page_draws_once_and_redraws_on_change() {
        let c = clock();
        let mut a = amulet(c);
        let mut fb = Fb::new();
        a.draw(&mut fb, c).unwrap();
        // abre "Eu"
        a.handle(Event::Down { x: 200, y: 120 }, c.plus_ms(10));
        a.handle(Event::Move { x: 140, y: 120 }, c.plus_ms(40));
        a.handle(Event::Up { x: 80, y: 120 }, c.plus_ms(70));
        assert!(a.draw(&mut fb, c.plus_ms(80)).unwrap());
        assert!(!a.draw(&mut fb, c.plus_ms(100)).unwrap(), "parada: não reenvia");
        // arrasta ⚡
        a.handle(Event::Down { x: crate::layout::COLUMN_X[0], y: 120 }, c.plus_ms(200));
        a.handle(Event::Move { x: crate::layout::COLUMN_X[0], y: 100 }, c.plus_ms(230));
        assert!(a.draw(&mut fb, c.plus_ms(240)).unwrap());
        a.handle(Event::Up { x: crate::layout::COLUMN_X[0], y: 120 }, c.plus_ms(260));
        // volta ao bichinho: repinta o fundo inteiro
        a.handle(Event::Down { x: 40, y: 20 }, c.plus_ms(400));
        a.handle(Event::Move { x: 100, y: 20 }, c.plus_ms(430));
        a.handle(Event::Up { x: 170, y: 20 }, c.plus_ms(470));
        let mut fb2 = Fb::new();
        assert!(a.draw(&mut fb2, c.plus_ms(480)).unwrap());
        assert!(fb2.writes >= 240 * 240);
    }

    #[test]
    fn nothing_is_drawn_with_the_screen_off() {
        let c = clock();
        let mut a = amulet(c);
        let mut fb = Fb::new();
        a.draw(&mut fb, c).unwrap();
        a.handle(Event::Button, c.plus_ms(10));
        let mut fb2 = Fb::new();
        assert!(!a.draw(&mut fb2, c.plus_ms(20)).unwrap());
        assert_eq!(fb2.writes, 0);
        // ao acordar, repinta tudo (a tela do relógio perdeu o conteúdo)
        a.handle(Event::Button, c.plus_ms(30));
        assert!(a.draw(&mut fb2, c.plus_ms(40)).unwrap());
        assert!(fb2.writes >= 240 * 240);
    }

    fn swipe_left(a: &mut Amulet<'_>, t: Clock) {
        a.handle(Event::Down { x: 200, y: 20 }, t);
        a.handle(Event::Move { x: 140, y: 22 }, t.plus_ms(30));
        a.handle(Event::Up { x: 80, y: 24 }, t.plus_ms(60));
    }

    #[test]
    fn settings_page_draws_once_and_redraws_when_a_setting_changes() {
        let c = clock();
        let mut a = amulet(c);
        let mut fb = Fb::new();
        a.draw(&mut fb, c).unwrap();
        for i in 0..5u64 {
            swipe_left(&mut a, c.plus_ms(500 * (i + 1)));
        }
        assert_eq!(a.app().page(), Page::Settings);
        let t = c.plus_ms(3000);
        assert!(a.draw(&mut fb, t).unwrap(), "primeira vez: desenha");
        assert!(!a.draw(&mut fb, t.plus_ms(30)).unwrap(), "parada: não reenvia");
        // abre "Tela e hora" e troca o tempo de tela
        let (x, y, w, h) = crate::settings_ui::row_rect(1);
        a.handle(Event::Down { x: x + w / 2, y: y + h / 2 }, t.plus_ms(100));
        a.handle(Event::Up { x: x + w / 2, y: y + h / 2 }, t.plus_ms(160));
        assert!(a.draw(&mut fb, t.plus_ms(200)).unwrap());
        let before = fb.px.clone();
        let (x, y, w, h) = crate::settings_ui::row_rect(0);
        a.handle(Event::Down { x: x + w / 2, y: y + h / 2 }, t.plus_ms(800));
        a.handle(Event::Up { x: x + w / 2, y: y + h / 2 }, t.plus_ms(860));
        assert!(a.draw(&mut fb, t.plus_ms(900)).unwrap());
        assert!(fb.px != before, "o valor na linha mudou");
    }

    #[test]
    fn brightness_and_scenery_follow_the_settings() {
        let c = clock();
        let mut a = amulet(c);
        let auto = a.backlight_percent(c);
        assert!((1..=100).contains(&auto));
        let mut s = a.app().settings().clone();
        s.brightness = 25;
        a.set_settings(s);
        assert_eq!(a.backlight_percent(c), 25);
        // cenário "sempre dia": à meia-noite não escurece
        let mut night = a.app().settings().clone();
        night.utc_offset_min = 0;
        a.set_settings(night);
        let midnight = Clock { now: c.now, wall: std::time::UNIX_EPOCH + Duration::from_secs(86_400 * 20_000 + 2 * 3600) };
        let mut dark = Fb::new();
        a.draw(&mut dark, midnight).unwrap();
        let mut s = a.app().settings().clone();
        s.scenery_by_time = false;
        a.set_settings(s);
        let mut day = Fb::new();
        a.draw(&mut day, midnight).unwrap();
        assert!(dark.px != day.px, "com o cenário fixo de dia a imagem de madrugada é outra");
    }

    /// O aviso "cafune!/abraco!/beijo!" precisa aparecer para os TRÊS gestos recebidos.
    #[test]
    fn the_received_toast_is_drawn_for_every_gesture() {
        use tamagotchi::message::{Gesture, PetMessage};
        for g in [Gesture::Scratch, Gesture::Hug, Gesture::Kiss] {
            let c = clock();
            let mut a = amulet(c);
            let mut fb = Fb::new();
            a.draw(&mut fb, c).unwrap();
            let before = fb.px.clone();
            a.handle(Event::PetReceived(PetMessage::new(1, g, c.wall)), c.plus_ms(10));
            // alguns quadros depois (os corações já saíram da frente), o aviso precisa estar lá
            let mut t = c.plus_ms(10);
            for _ in 0..10 {
                t = t.plus_ms(33);
                a.tick(t);
                a.draw(&mut fb, t).unwrap();
            }
            assert!(a.app().toast(t.now).is_some(), "{g:?}: o app não tem aviso");
            // faixa do aviso: y de tela 80+126..80+154, x 40+8..40+152
            let mut changed = 0;
            for y in 206..234usize {
                for x in 48..192usize {
                    if fb.px[y * 240 + x] != before[y * 240 + x] {
                        changed += 1;
                    }
                }
            }
            assert!(changed > 1500, "{g:?}: o aviso não apareceu na tela ({changed} pixels mudaram)");
        }
    }
}

