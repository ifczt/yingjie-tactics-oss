//! Analytic particle emitters. A cast owns its seed and clock, so even skipped frames,
//! replays, and hit stops show the same particles without consuming the battle RNG.
use super::{
    brush::{Brush, Palette},
    ease,
};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Ember,
    Leaf,
    Petal,
    Drop,
    Stone,
    Mist,
    Glyph,
    Feather,
}
#[derive(Copy, Clone, Debug)]
pub struct Emitter {
    pub at: Vec2,
    pub tile: f32,
    pub color: Palette,
    pub kind: Kind,
    pub axis: Vec2,
    pub seed: u32,
    pub count: usize,
    pub life: f32,
}
#[derive(Copy, Clone, Debug, PartialEq)]
struct Particle {
    pos: Vec2,
    tail: Vec2,
    angle: f32,
    size: f32,
    opacity: f32,
    splash: f32,
}

pub fn noise(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^= n >> 16;
    (n >> 8) as f32 / 16777216.
}
pub const TARGET_BUDGET: usize = 112;
pub fn per_target(total: usize) -> usize {
    (TARGET_BUDGET / total.max(1)).min(20)
}
impl Emitter {
    fn sample(self, i: usize, t: f32) -> Option<Particle> {
        if !(0.0..self.life).contains(&t) {
            return None;
        }
        let rand = |j: u32| noise(self.seed.wrapping_add(i as u32 * 97).wrapping_add(j * 541));
        let phase = rand(1);
        let rise = matches!(
            self.kind,
            Kind::Petal | Kind::Feather | Kind::Mist | Kind::Glyph
        );
        let delay = rand(2) * if rise { 0.34 } else { 0.14 };
        let length = (1. - delay) * (0.64 + 0.36 * rand(3));
        let k = (t / self.life - delay) / length;
        if !(0.0..1.).contains(&k) {
            return None;
        }
        let angle = phase * TAU;
        let radius = 0.45 + rand(4) * 0.74;
        let mass = 0.5 + rand(5) * 0.5;
        let spin = if i % 2 == 0 { 1. } else { -1. };
        let axis = self.axis.normalize_or_zero();
        let mut splash = 0.;
        let position = |u: f32| {
            let planar = Vec2::from_angle(angle) * vec2(1., 0.66);
            match self.kind {
                Kind::Petal | Kind::Feather | Kind::Glyph | Kind::Mist => {
                    let a = angle + spin * u * (1.4 + rand(6) * 2.6);
                    let r = radius * (0.24 + 0.47 * u);
                    vec2(
                        r * a.cos(),
                        0.37 + r * 0.36 * a.sin() - u * (0.93 + mass * 0.64),
                    ) + axis * u * 0.19
                }
                Kind::Leaf => {
                    let a = angle + spin * 1.83 * u;
                    Vec2::from_angle(a)
                        * vec2(1., 0.7)
                        * radius
                        * (0.08 + 1.16 * (1. - (1. - u).powi(3)))
                        - Vec2::Y * (u * PI).sin() * 0.32
                }
                Kind::Stone | Kind::Drop => {
                    let x = (angle.cos() * radius + axis.x * 0.3) * u;
                    let floor = 0.33 + 0.21 * angle.sin();
                    let height = if self.kind == Kind::Stone {
                        0.87 - mass * 0.57
                    } else {
                        mass * 1.18
                    };
                    let y = if u <= 0.76 {
                        let v = u / 0.76;
                        floor * v - 4. * height * v * (1. - v)
                    } else {
                        floor - (PI * (u - 0.76) / 0.24).sin() * height * 0.13
                    };
                    vec2(x, y)
                }
                Kind::Ember => {
                    (planar * radius + axis * 0.45) * (1. - (1. - u).powi(3))
                        + Vec2::Y * (u * u * 0.85 * mass - u * 0.49)
                }
            }
        };
        if k >= 0.76 && self.kind == Kind::Drop {
            splash = (k - 0.76) / 0.24;
        }
        Some(Particle {
            pos: self.at + position(k) * self.tile,
            tail: self.at + position((k - 0.07).max(0.)) * self.tile,
            angle: angle + spin * (3.5 + rand(7) * 3.3) * k,
            size: self.tile * (0.034 + mass * 0.056),
            opacity: ease(k * 12.) * (1. - ease((k - 0.56) / 0.44)),
            splash,
        })
    }
    pub fn draw(self, b: &mut Brush, t: f32) {
        if !(0.0..self.life).contains(&t) {
            return;
        }
        for i in 0..self.count {
            let Some(p) = self.sample(i, t) else { continue };
            let (q, r, a, c) = (p.pos, p.size, p.opacity, self.color);
            let long = Vec2::from_angle(p.angle) * r;
            let side = long.perp();
            match self.kind {
                Kind::Ember => {
                    let dir = (q - p.tail).normalize_or_zero();
                    b.ray(
                        p.tail - dir * r * 0.52,
                        q + dir * r * 0.52,
                        r * 0.49,
                        c.1,
                        a,
                    );
                    b.ray(p.tail, q + dir * r * 0.76, r * 0.2, c.2, a);
                    if i % 4 == 0 {
                        b.star(q, r * 1.15, c, a, p.angle)
                    }
                }
                Kind::Stone => b.gem(
                    [q - long, q - side * 0.71, q + long * 1.2, q + side * 0.89],
                    c,
                    a,
                ),
                Kind::Drop if p.splash > 0. => {
                    let w = r * (0.36 + 1.5 * p.splash);
                    b.glow(q, w, w * 0.36, c.2, a);
                    b.ray(q - vec2(w, 0.), q + vec2(w, 0.), r * 0.24, c.2, a);
                }
                Kind::Drop => {
                    b.ray(p.tail, q, r * 0.42, c.1, a);
                    b.glow(q, r * 0.45, r * 0.55, c.2, a);
                }
                Kind::Mist => b.glow(q, r * 3.1, r * 2.4, c.1, a * 0.32),
                Kind::Glyph => {
                    b.gem([q - long, q - side * 0.44, q + long, q + side * 0.44], c, a);
                    b.star(q, r * 0.65, c, a, p.angle);
                }
                _ => {
                    let width = r * (0.16 + 0.41 * (p.angle * 1.3).sin().abs());
                    let curl = |s: f32| q + long * (s * 2. - 1.) + side * (PI * s).sin() * 0.31;
                    b.stroke(6, curl, width, c.1, a);
                    b.stroke(5, |s| curl(s) + side * 0.1, width * 0.45, c.2, a);
                    if i % 5 == 0 {
                        b.star(q, r * 1.28, c, a, p.angle);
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
    fn emitters_seek_deterministically_and_all_finish() {
        for kind in [
            Kind::Ember,
            Kind::Leaf,
            Kind::Petal,
            Kind::Drop,
            Kind::Stone,
            Kind::Mist,
            Kind::Glyph,
            Kind::Feather,
        ] {
            let e = Emitter {
                at: vec2(93., 116.),
                tile: 44.,
                color: super::super::brush::GOLD,
                kind,
                axis: Vec2::X,
                seed: 42,
                count: 20,
                life: 0.8,
            };
            for i in 0..e.count {
                let at = e.sample(i, 0.33).unwrap();
                assert!(at.pos.is_finite() && at.opacity > 0.);
                assert_eq!(None, e.sample(i, 0.8));
                assert_eq!(Some(at), e.sample(i, 0.33));
                assert_ne!(at.pos, e.sample(i, 0.37).unwrap().pos);
            }
        }
        for n in 1..=100 {
            assert!(per_target(n) * n <= TARGET_BUDGET);
        }
    }
}
