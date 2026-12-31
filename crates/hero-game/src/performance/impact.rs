//! 战场命中层。旋风沿地面扫过，刀光、火星和受击者共用屏幕坐标。
//! 用战斗时钟采样轨迹，不消耗战斗随机数。
use super::{
    brush::{Brush, BLOOD, FLAME, GOLD, JADE},
    ease,
    particles::{per_target, Emitter, Kind},
};
use macroquad::prelude::*;
use std::f32::consts::PI;

pub const IMPACT_LIFE: f32 = 0.68;
pub(crate) fn ink(rgb: u32, alpha: f32) -> Color {
    Color {
        a: alpha.clamp(0., 1.),
        ..Color::from_hex(rgb)
    }
}

// 首尾收尖的曲线，外层着色，内层留一条亮刃。所有宽度都按战场当前缩放计算。
pub(crate) fn stroke(n: usize, path: impl Fn(f32) -> Vec2, width: f32, color: Color) {
    let mut prev = path(0.);
    let mut pair = (prev, prev);
    for i in 1..=n {
        let u = i as f32 / n as f32;
        let p = path(u);
        let off = (p - prev).normalize_or_zero().perp() * (width * (PI * u).sin().max(0.));
        draw_triangle(pair.0, pair.1, p + off, color);
        draw_triangle(pair.1, p - off, p + off, color);
        pair = (p + off, p - off);
        prev = p;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImpactArt {
    Sweep,
    Spear,
    Cleave,
}

#[derive(Debug, Clone)]
pub struct Impact {
    pub caster: hero_core::battle::UnitId,
    pub art: ImpactArt,
    pub direction: Vec2,
    pub age: f32,
    pub defender: hero_core::battle::UnitId,
    pub primary: bool,
}
impl Impact {
    pub fn draw(&self, b: &mut Brush, at: Vec2, tile: f32, total: usize) {
        use ImpactArt::*;
        let hit = self;
        let t = hit.age;
        if !(0.0..IMPACT_LIFE).contains(&t) {
            return;
        }
        let d = hit.direction;
        let k = ease(t / 0.36);
        let (c, axis, kind) = match self.art {
            Sweep => (
                JADE,
                (d * 0.77 - d.perp() * (1.13 - k * 0.61)).normalize_or_zero(),
                Kind::Leaf,
            ),
            Spear => (FLAME, d, Kind::Ember),
            Cleave => (
                BLOOD,
                (d * 0.52 + d.perp()).normalize_or_zero(),
                Kind::Ember,
            ),
        };
        let r = tile * if hit.primary { 1. } else { 0.73 };
        let alpha = 1. - ease((t - 0.09) / 0.35);
        let flash = 1. - ease(t / 0.23);
        let span = r * (0.31 + 0.38 * ease(t / 0.16));
        let side = axis.perp();
        // 初始白芯只在接触点短暂出现，尾迹与碎屑约三十帧后收束。
        b.glow(at, r * 0.48, r * 0.48, c.0, 0.47 * alpha);
        let shape = |s: f32| {
            let x = s * 2. - 1.;
            let bend = match self.art {
                Sweep => 0.24 * x * x,
                Cleave => -0.12 * x * x,
                Spear => 0.,
            };
            at + axis * (span * x + 0.23 * k * r) + side * bend * r
        };
        b.fire(17, shape, r * 0.124 * alpha, c, alpha);
        match self.art {
            Sweep => {
                b.stroke(
                    19,
                    |q| shape(q * 0.89) + side * r * (0.19 + 0.12 * k) * (1. - q),
                    r * 0.036,
                    c.2,
                    alpha,
                );
            }
            Spear => {
                for n in [-1., 1.] {
                    b.ray(
                        at,
                        at + (axis + side * 0.54 * n) * span,
                        r * 0.06,
                        c.2,
                        flash,
                    );
                }
            }
            Cleave => {
                b.fire(
                    10,
                    |s| at + (side - axis * 0.22) * span * (s - 0.5) * 1.4,
                    r * 0.068,
                    GOLD,
                    alpha,
                );
            }
        }
        b.star(at, r * 0.46, c, flash, t * 2. + 0.26);
        Emitter {
            at,
            tile: r,
            axis: d,
            kind,
            color: c,
            seed: hit.defender as u32 * 43 + 77,
            count: per_target(total),
            life: IMPACT_LIFE,
        }
        .draw(b, t);
    }
}
