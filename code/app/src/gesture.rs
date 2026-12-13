//! Reconhecedor de gestos: de pontos de toque (descer, mover, subir) para
//! toque, toque duplo, segurar e deslizar.

use std::time::{Duration, Instant};

const TAP_SLOP: i32 = 14; // quanto o dedo pode andar e ainda ser "toque"
const TAP_MAX: Duration = Duration::from_millis(450);
const DOUBLE_TAP_WINDOW: Duration = Duration::from_millis(350);
const DOUBLE_TAP_DISTANCE: i32 = 50;
const LONG_PRESS: Duration = Duration::from_millis(600);
const SWIPE_MIN: i32 = 45;
const SWIPE_MAX_TIME: Duration = Duration::from_millis(900);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Tap { x: i32, y: i32 },
    /// O segundo toque de um par rápido (o primeiro já saiu como `Tap`).
    DoubleTap { x: i32, y: i32 },
    /// Dedo parado por 600 ms (sai enquanto ainda está apertando).
    LongPress { x: i32, y: i32 },
    Swipe(Direction),
}

#[derive(Clone, Copy)]
struct Touch {
    x0: i32,
    y0: i32,
    t0: Instant,
    moved: bool,
    long_fired: bool,
}

#[derive(Default)]
pub struct Recognizer {
    touch: Option<Touch>,
    last_tap: Option<(Instant, i32, i32)>,
}

impl Recognizer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_touching(&self) -> bool {
        self.touch.is_some()
    }

    pub fn down(&mut self, x: i32, y: i32, now: Instant) {
        self.touch = Some(Touch { x0: x, y0: y, t0: now, moved: false, long_fired: false });
    }

    pub fn moved(&mut self, x: i32, y: i32) {
        if let Some(t) = &mut self.touch {
            if (x - t.x0).abs() > TAP_SLOP || (y - t.y0).abs() > TAP_SLOP {
                t.moved = true;
            }
        }
    }

    /// Dedo levantado em (x, y): devolve o gesto que terminou, se algum.
    pub fn up(&mut self, x: i32, y: i32, now: Instant) -> Option<Gesture> {
        let t = self.touch.take()?;
        if t.long_fired {
            return None;
        }
        let (dx, dy) = (x - t.x0, y - t.y0);
        let held = now.saturating_duration_since(t.t0);
        if t.moved || dx.abs() > TAP_SLOP || dy.abs() > TAP_SLOP {
            if held > SWIPE_MAX_TIME {
                return None;
            }
            return if dx.abs() >= SWIPE_MIN && dx.abs() * 2 >= dy.abs() * 3 {
                Some(Gesture::Swipe(if dx < 0 { Direction::Left } else { Direction::Right }))
            } else if dy.abs() >= SWIPE_MIN && dy.abs() * 2 >= dx.abs() * 3 {
                Some(Gesture::Swipe(if dy < 0 { Direction::Up } else { Direction::Down }))
            } else {
                None
            };
        }
        if held > TAP_MAX {
            return None; // apertou devagar e soltou sem 600 ms: nem toque nem segurar
        }
        if let Some((tt, lx, ly)) = self.last_tap.take() {
            let close = (x - lx).abs() <= DOUBLE_TAP_DISTANCE && (y - ly).abs() <= DOUBLE_TAP_DISTANCE;
            if close && now.saturating_duration_since(tt) <= DOUBLE_TAP_WINDOW {
                return Some(Gesture::DoubleTap { x, y });
            }
        }
        self.last_tap = Some((now, x, y));
        Some(Gesture::Tap { x, y })
    }

    /// Chame de vez em quando: é aqui que "segurar" é reconhecido (sem esperar soltar).
    pub fn poll(&mut self, now: Instant) -> Option<Gesture> {
        let t = self.touch.as_mut()?;
        if !t.moved && !t.long_fired && now.saturating_duration_since(t.t0) >= LONG_PRESS {
            t.long_fired = true;
            return Some(Gesture::LongPress { x: t.x0, y: t.y0 });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }
    fn ms(base: Instant, n: u64) -> Instant {
        base + Duration::from_millis(n)
    }

    #[test]
    fn quick_press_is_a_tap() {
        let b = t0();
        let mut r = Recognizer::new();
        r.down(100, 100, b);
        assert_eq!(r.up(102, 99, ms(b, 120)), Some(Gesture::Tap { x: 102, y: 99 }));
        assert!(!r.is_touching());
    }

    #[test]
    fn two_quick_taps_make_a_double_tap_and_the_third_is_a_new_tap() {
        let b = t0();
        let mut r = Recognizer::new();
        r.down(100, 100, b);
        assert!(matches!(r.up(100, 100, ms(b, 80)), Some(Gesture::Tap { .. })));
        r.down(104, 102, ms(b, 200));
        assert!(matches!(r.up(104, 102, ms(b, 260)), Some(Gesture::DoubleTap { .. })));
        r.down(100, 100, ms(b, 300));
        assert!(matches!(r.up(100, 100, ms(b, 340)), Some(Gesture::Tap { .. })), "o par já foi consumido");
    }

    #[test]
    fn slow_second_tap_is_just_a_tap() {
        let b = t0();
        let mut r = Recognizer::new();
        r.down(100, 100, b);
        r.up(100, 100, ms(b, 80));
        r.down(100, 100, ms(b, 900));
        assert!(matches!(r.up(100, 100, ms(b, 950)), Some(Gesture::Tap { .. })));
    }

    #[test]
    fn far_apart_taps_are_not_a_double_tap() {
        let b = t0();
        let mut r = Recognizer::new();
        r.down(20, 20, b);
        r.up(20, 20, ms(b, 80));
        r.down(200, 200, ms(b, 200));
        assert!(matches!(r.up(200, 200, ms(b, 250)), Some(Gesture::Tap { .. })));
    }

    #[test]
    fn holding_fires_long_press_once_and_release_is_silent() {
        let b = t0();
        let mut r = Recognizer::new();
        r.down(120, 150, b);
        assert_eq!(r.poll(ms(b, 300)), None);
        assert_eq!(r.poll(ms(b, 650)), Some(Gesture::LongPress { x: 120, y: 150 }));
        assert_eq!(r.poll(ms(b, 900)), None, "só uma vez");
        assert_eq!(r.up(120, 150, ms(b, 1000)), None);
    }

    #[test]
    fn moving_cancels_long_press() {
        let b = t0();
        let mut r = Recognizer::new();
        r.down(120, 150, b);
        r.moved(160, 150);
        assert_eq!(r.poll(ms(b, 700)), None);
    }

    #[test]
    fn horizontal_swipes() {
        let b = t0();
        let mut r = Recognizer::new();
        r.down(200, 120, b);
        r.moved(150, 125);
        assert_eq!(r.up(100, 130, ms(b, 200)), Some(Gesture::Swipe(Direction::Left)));
        r.down(40, 120, ms(b, 500));
        r.moved(90, 120);
        assert_eq!(r.up(160, 118, ms(b, 700)), Some(Gesture::Swipe(Direction::Right)));
    }

    #[test]
    fn diagonal_or_short_or_slow_drags_are_not_swipes() {
        let b = t0();
        let mut r = Recognizer::new();
        // diagonal
        r.down(100, 100, b);
        r.moved(150, 150);
        assert_eq!(r.up(150, 150, ms(b, 200)), None);
        // curto demais
        r.down(100, 100, ms(b, 300));
        r.moved(130, 100);
        assert_eq!(r.up(130, 100, ms(b, 400)), None);
        // lento demais
        r.down(200, 100, ms(b, 500));
        r.moved(120, 100);
        assert_eq!(r.up(100, 100, ms(b, 2000)), None);
    }

    #[test]
    fn up_without_down_is_ignored() {
        let mut r = Recognizer::new();
        assert_eq!(r.up(1, 1, t0()), None);
        assert_eq!(r.poll(t0()), None);
    }
}
