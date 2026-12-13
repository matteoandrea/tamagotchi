//! Partículas (corações subindo, "Zzz"): desenhadas por código em cima do bichinho.
//! Coordenadas **locais** da região do bichinho (160×160).

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use ui::{Canvas, glyphs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Heart,
    Z,
}

#[derive(Clone, Copy)]
struct Particle {
    kind: Kind,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age_ms: f32,
    life_ms: f32,
    size: f32,
    color: Rgb565,
    phase: f32,
}

const HEART_COLORS: [Rgb565; 4] = [
    Rgb565::new(31, 14, 20),
    Rgb565::new(31, 22, 26),
    Rgb565::new(28, 8, 22),
    Rgb565::new(31, 30, 20),
];
const MAX_PARTICLES: usize = 40;

pub struct Fx {
    particles: Vec<Particle>,
    rng: u32,
}

impl Fx {
    pub fn new(seed: u32) -> Self {
        Self { particles: Vec::new(), rng: seed.max(1) }
    }

    fn rand(&mut self) -> f32 {
        // xorshift32: barato e previsível (bom para teste)
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / (1u32 << 24) as f32
    }

    fn push(&mut self, p: Particle) {
        if self.particles.len() >= MAX_PARTICLES {
            self.particles.remove(0);
        }
        self.particles.push(p);
    }

    /// `n` corações saindo ao redor de (`cx`, `cy`), espalhados por `spread` pixels.
    pub fn hearts(&mut self, n: usize, cx: f32, cy: f32, spread: f32) {
        for _ in 0..n {
            let (a, b, c, d, e, f) = (self.rand(), self.rand(), self.rand(), self.rand(), self.rand(), self.rand());
            self.push(Particle {
                kind: Kind::Heart,
                x: cx + (a - 0.5) * 2.0 * spread,
                y: cy + (b - 0.5) * spread * 0.6,
                vx: (c - 0.5) * 24.0,
                vy: -(34.0 + d * 36.0),
                age_ms: 0.0,
                life_ms: 1100.0 + e * 900.0,
                size: 11.0 + f * 9.0,
                color: HEART_COLORS[((a * 4.0) as usize).min(3)],
                phase: c * 6.28,
            });
        }
    }

    /// Um "Z" de sono saindo de (`x`, `y`).
    pub fn zzz(&mut self, x: f32, y: f32) {
        let f = self.rand();
        self.push(Particle {
            kind: Kind::Z,
            x,
            y,
            vx: 9.0,
            vy: -13.0,
            age_ms: 0.0,
            life_ms: 2600.0,
            size: 6.0,
            color: Rgb565::new(24, 50, 31),
            phase: f * 6.28,
        });
    }

    pub fn update(&mut self, dt_ms: u32) {
        let dt = dt_ms.min(250) as f32; // depois de uma pausa longa não "teleporta"
        for p in &mut self.particles {
            p.age_ms += dt;
            p.x += p.vx * dt / 1000.0;
            p.y += p.vy * dt / 1000.0;
        }
        self.particles.retain(|p| p.age_ms < p.life_ms);
    }

    pub fn is_active(&self) -> bool {
        !self.particles.is_empty()
    }

    pub fn len(&self) -> usize {
        self.particles.len()
    }

    pub fn clear(&mut self) {
        self.particles.clear();
    }

    pub fn draw(&self, canvas: &mut Canvas<'_>) {
        for p in &self.particles {
            let t = p.age_ms / p.life_ms; // 0 → 1
            let sway = (p.age_ms / 260.0 + p.phase).sin() * 5.0;
            let pos = Point::new((p.x + sway) as i32, p.y as i32);
            match p.kind {
                Kind::Heart => {
                    // cresce rápido no começo e encolhe no fim (não há transparência)
                    let grow = (t * 8.0).min(1.0);
                    let shrink = if t > 0.7 { 1.0 - (t - 0.7) / 0.3 } else { 1.0 };
                    let w = (p.size * grow * shrink) as i32;
                    if w >= 6 {
                        let _ = glyphs::heart(canvas, pos, w, p.color);
                    }
                }
                Kind::Z => {
                    let s = (p.size + t * 8.0) as i32;
                    let shrink = if t > 0.8 { 1.0 - (t - 0.8) / 0.2 } else { 1.0 };
                    if (s as f32 * shrink) >= 4.0 {
                        let _ = glyphs::zzz(canvas, pos, (s as f32 * shrink) as i32, p.color);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hearts_appear_move_up_and_expire() {
        let mut fx = Fx::new(7);
        assert!(!fx.is_active());
        fx.hearts(5, 80.0, 90.0, 20.0);
        assert_eq!(fx.len(), 5);
        let y0: Vec<f32> = fx.particles.iter().map(|p| p.y).collect();
        fx.update(200);
        assert!(fx.particles.iter().zip(&y0).all(|(p, y)| p.y < *y), "sobem");
        for _ in 0..30 {
            fx.update(200);
        }
        assert!(!fx.is_active(), "todos expiram");
    }

    #[test]
    fn never_exceeds_the_particle_cap() {
        let mut fx = Fx::new(1);
        for _ in 0..20 {
            fx.hearts(10, 80.0, 80.0, 30.0);
        }
        assert_eq!(fx.len(), MAX_PARTICLES);
    }

    #[test]
    fn draw_paints_something_and_stays_inside_the_buffer() {
        let mut fx = Fx::new(3);
        fx.hearts(6, 80.0, 80.0, 40.0);
        fx.zzz(110.0, 40.0);
        fx.update(300);
        let mut buf = vec![0u8; Canvas::required_len(160, 160)];
        let mut canvas = Canvas::new(&mut buf, 160, 160);
        fx.draw(&mut canvas);
        assert!(canvas.bytes().iter().any(|&b| b != 0));
        // partículas fora da região não derrubam nada
        fx.hearts(3, -50.0, 400.0, 10.0);
        fx.draw(&mut canvas);
    }

    #[test]
    fn same_seed_same_result() {
        let mut a = Fx::new(42);
        let mut b = Fx::new(42);
        a.hearts(4, 50.0, 50.0, 10.0);
        b.hearts(4, 50.0, 50.0, 10.0);
        assert!(a.particles.iter().zip(&b.particles).all(|(p, q)| p.x == q.x && p.size == q.size));
    }
}
