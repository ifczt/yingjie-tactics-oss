//! 裂关斩的地表层和刀刃层。前锋距离、逐格命中和消散使用同一时间轴。
use super::camera::Camera;
use crate::performance::{
    ease,
    impact::{ink, stroke},
    pulse,
};
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

pub const LIFE: f32 = 1.40;
pub const RELEASE: f32 = 0.49;
const PER_TILE: f32 = 0.069;
pub fn arrival(distance: f32) -> f32 {
    RELEASE + PER_TILE * distance
}

#[derive(Debug, Clone, Copy)]
pub struct CleaveFx {
    pub caster: hero_core::battle::UnitId,
    pub from: Vec2,
    pub end: Vec2,
    pub age: f32,
}
impl CleaveFx {
    pub fn draw(
        self,
        camera: &Camera,
        tile: f32,
        ground: bool,
        trail: Option<crate::performance::magic::Trail>,
        gfx: &crate::gfx::Gfx,
        rank: usize,
    ) {
        let t = self.age;
        let tip = trail.map(|v| v.at(1.));
        let axis = (self.end - self.from).normalize_or_zero();
        if axis == Vec2::ZERO {
            return;
        }
        let side = axis.perp();
        let length = self.from.distance(self.end);
        let travel = ((t - RELEASE) / PER_TILE).clamp(0., length);
        let origin = camera.map_to_screen(self.from);
        let path = |s: f32| origin + axis * tile * s;
        let wind = pulse(t, 0., 0.42, 0.62);
        let embers = pulse(t, RELEASE - 0.044, RELEASE + 0.083, arrival(length) + 0.24);
        let mut brush = crate::performance::brush::Brush::new(gfx.skill_light.as_ref());
        if let Some(fx) = &gfx.effekseer {
            fx.cleave(
                &mut brush,
                origin,
                path(length),
                tip,
                tile,
                t - RELEASE,
                PER_TILE,
                ground,
            );
        }
        if ground {
            let feet = origin + Vec2::Y * tile * 0.36;
            // 马蹄下逆旋的朱砂环只在起手时亮起。
            if wind > 0. {
                let radius = tile * (0.94 - 0.34 * ease(t / RELEASE));
                draw_ellipse(
                    feet.x,
                    feet.y,
                    radius,
                    radius * 0.46,
                    0.,
                    ink(0x4e0713, 0.55 * wind),
                );
                for i in 0..3 {
                    let spiral = |s: f32| {
                        let a = i as f32 * TAU / 3. + 1.97 * s - 5.7 * t;
                        feet + vec2(a.cos(), a.sin() * 0.46) * radius * (0.74 + 0.29 * s)
                    };
                    stroke(20, spiral, tile * 0.062, ink(0xdf2517, wind));
                    stroke(20, spiral, tile * 0.019, ink(0xffcf65, wind));
                }
            }
            // 刀锋经过后才在地面留下短暂的灼痕。
            for i in 0..(length * 5.) as i32 {
                let s = 0.26 + i as f32 * 0.20;
                let age = t - arrival(s);
                if !(0.0..0.49).contains(&age) {
                    continue;
                }
                let alpha = 1. - ease(age / 0.49);
                let sign = if i % 2 == 0 { 1. } else { -1. };
                let start = path(s) + Vec2::Y * tile * 0.26;
                let crack = |u: f32| {
                    start
                        + tile
                            * (axis * (0.48 * u)
                                + side * sign * (0.33 * u * u + 0.044 * (u * 11.).sin()))
                };
                stroke(9, crack, tile * 0.062, ink(0x390810, alpha));
                stroke(9, crack, tile * 0.021, ink(0xff6c19, alpha));
            }
            return;
        }
        // 收束的火星预告蓄力。刀气出手后只保留一条行进的明刃。
        if wind > 0. {
            let motes = 24 + 8 * rank.min(4);
            for i in 0..motes {
                let angle = i as f32 * 2.4 + 1.5 * t;
                let k = (t * 2.7 + i as f32 / motes as f32).fract();
                let drift = vec2(angle.cos(), angle.sin());
                let p = tip.unwrap_or(origin) + drift * tile * (1.09 - 0.81 * k);
                draw_circle(p.x, p.y, tile * 0.032, ink(0xffbe55, wind * (k * PI).sin()));
            }
            let edge = |s: f32| {
                if let Some(path) = trail {
                    return path.at(s);
                }
                let a = -2.46 + s * 1.45 + t * 1.14;
                origin + tile * (axis * a.cos() + side * a.sin()) * 0.75
            };
            stroke(24, edge, tile * 0.069, ink(0x9e1216, wind));
            stroke(24, edge, tile * 0.028, ink(0xffd774, wind));
        }

        if let Some(tip) = tip {
            use crate::performance::brush::FLAME;
            brush.star(tip, tile * 0.27, FLAME, wind, t * 6.);
            let a = pulse(t, RELEASE - 0.03, RELEASE + 0.04, RELEASE + 0.17);
            brush.fire(12, |s| tip.lerp(path(travel), s), tile * 0.094, FLAME, a);
        }
        use crate::performance::{
            brush::{BLOOD, GOLD},
            particles::{Emitter, Kind},
        };
        // 收拢的星火只沿真实枪锋移动，留出头脸和坐骑的剪影。
        if let Some(edge) = trail {
            let fire = pulse(t, 0.24, RELEASE, 0.66);
            brush.fire(23, |s| edge.at(s), tile * 0.055, BLOOD, fire);
        }
        for i in 1..=length as i32 {
            let age = t - arrival(i as f32);
            let at = path(i as f32);
            if (0.0..0.52).contains(&age) {
                let ease_out = 1. - ease(age / 0.45);
                brush.glow(
                    at + Vec2::Y * tile * 0.26,
                    tile * 0.82,
                    tile * 0.24,
                    0xff5919,
                    0.35 * ease_out,
                );
                Emitter {
                    kind: Kind::Ember,
                    at,
                    tile: tile * 0.68,
                    axis,
                    color: BLOOD,
                    life: 0.52,
                    seed: i as u32 * 31,
                    count: 13 + 5 * rank.min(4),
                }
                .draw(&mut brush, age);
            }
        }
        if embers > 0. {
            let tip = path(travel);
            brush.glow(tip, tile * 0.76, tile * 0.76, BLOOD.1, embers * 0.56);
            for i in [-1., 1.] {
                let trail = |s: f32| {
                    path((travel - s * 2.81).max(0.52_f32.min(travel)))
                        + side * i * tile * (0.15 + (s * 7.1 - 12. * t).sin() * 0.16 + s * 0.27)
                };
                brush.fire(28, trail, tile * 0.094, BLOOD, embers);
                brush.star(tip + side * i * tile * 0.51, tile * 0.26, GOLD, embers, t);
            }
            let tail = (travel - 2.26).max(0.52_f32.min(travel));
            for i in [-1., 1.] {
                let trail = |s: f32| {
                    path(tail + (travel - tail) * s)
                        + side * i * tile * (0.13 + 0.28 * (1. - s).powi(2))
                };
                stroke(19, trail, tile * 0.104, ink(0x990912, embers * 0.8));
                stroke(19, trail, tile * 0.034, ink(0xff6c12, embers));
            }
            let blade = |s: f32| {
                let k = s * 2. - 1.;
                tip + tile * (side * (k * 0.76) - axis * k * k * 0.61)
            };
            for (width, col) in [
                (0.175, 0x800314),
                (0.116, 0xe52a10),
                (0.06, 0xff9e22),
                (0.024, 0xfff4cc),
            ] {
                stroke(29, blade, tile * width, ink(col, embers));
            }
            for j in 1..=rank.min(4) {
                let f = j as f32;
                let echo = |q: f32| blade(q) - axis * tile * (0.19 * f + 0.07 * (q * PI).sin());
                brush.fire(
                    21,
                    echo,
                    tile * 0.041,
                    if j % 2 == 0 { GOLD } else { BLOOD },
                    embers * 0.81,
                );
            }
            for i in 0..21 {
                let k = (i as f32 / 21. + t * 3.8).fract();
                let spread = if i % 2 == 0 { 1. } else { -1. };
                let v = side * spread * (0.33 + 0.55 * (i % 5) as f32 / 5.)
                    - axis * (0.26 + (i % 4) as f32 * 0.39);
                let p = tip + tile * v * k;
                draw_triangle(
                    p,
                    p - axis * tile * 0.18 + side * tile * 0.031,
                    p - axis * tile * 0.14 - side * tile * 0.016,
                    ink(0xffde7d, embers * (1. - k)),
                );
            }
        }
        brush.flush();
    }
}
