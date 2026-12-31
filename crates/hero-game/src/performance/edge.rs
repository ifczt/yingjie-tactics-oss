//! 普通兵刃的轨迹与破甲碎光。挥空保留出手，只有真实受击事件才能产生火星。
use super::{brush::Brush, ease, pulse, Reaction, Swing, Weapon, CONTACT};
use macroquad::prelude::*;

#[derive(Clone, Copy)]
pub(crate) enum Stroke {
    Cut,
    Pike,
    Lance,
    MountedCut,
    MountedThrust,
}

pub(crate) struct Edge {
    start: Vec2,
    end: Vec2,
    axis: Vec2,
    cross: Vec2,
    tile: f32,
    thrust: bool,
    heavy: bool,
}

impl Weapon {
    // 图集脚底在格底，平端的长枪比刀口低。撞击碎屑、照明和轨迹共用此高度。
    pub(crate) fn contact_y(self) -> f32 {
        match self {
            Self::Pike => 0.628,
            Self::Other => 0.538,
            _ => 0.5,
        }
    }

    pub(crate) fn steel(self) -> bool {
        matches!(self, Self::Pike | Self::Charge | Self::Other)
    }
}

impl Edge {
    const WIND: f32 = 0.118;
    pub fn new(s: Swing, origin: Vec2, target: Vec2, tile: f32, stroke: Stroke) -> Self {
        let axis = (target - origin).normalize_or_zero();
        let cross = axis.perp() * if axis.x < 0. { -1. } else { 1. };
        let end = target + Vec2::Y * (s.weapon.contact_y() - 0.5) * tile;
        // 蓄势点取出手前的位置，不把已经扫过的光带系回手腕。
        let (along, across, thrust) = match stroke {
            Stroke::Cut => (0.075, -0.36, false),
            Stroke::Pike => (0.54, 0.121, true),
            Stroke::Lance => (0.47, -0.225, true),
            Stroke::MountedCut => (0.29, -0.345, false),
            Stroke::MountedThrust => (0.51, 0.021, true),
        };
        let raised = axis * along + cross * across;
        let start = origin + (s.step(axis, CONTACT - Self::WIND) + raised) * tile;
        Self {
            start,
            end,
            axis,
            cross,
            tile,
            thrust,
            heavy: s.heavy,
        }
    }

    pub fn tip(&self, t: f32) -> Vec2 {
        let rise = if self.thrust { 0.006 } else { 0.22 };
        let speed = if self.thrust { 0.86 } else { 0.68 } * if self.heavy { 1.32 } else { 1. };
        if t < CONTACT {
            let u = (1. + (t - CONTACT) / Self::WIND).clamp(0., 1.);
            let q = u * u * (3. - speed - (2. - speed) * u);
            return self.start.lerp(self.end, q)
                - self.cross * self.tile * (4. * rise * q * (1. - q));
        }
        // 出锋后沿切线减速，刀向下压、长枪直送。接触前后速度连续。
        let through = if self.thrust { 0.083 } else { 0.102 } * if self.heavy { 0.78 } else { 1. };
        let q = ((t - CONTACT) / through).clamp(0., 1.);
        let tangent = self.end - self.start + self.cross * self.tile * (4. * rise);
        self.end + tangent * (speed * through / (2. * Self::WIND) * q * (2. - q))
    }

    pub fn draw(&self, t: f32, light: Option<&Material>) {
        let fade = pulse(t, 0.155, CONTACT, CONTACT + 0.121);
        if fade < 0.005 {
            return;
        }
        let mut b = Brush::new(light);
        let strength = if self.heavy { 1.18 } else { 0.87 };
        let width = self.tile * strength * if self.thrust { 0.076 } else { 0.111 };
        let tail = if self.thrust { 0.077 } else { 0.095 };
        let path = |x: f32| self.tip(t - tail * (1. - x));
        let edge = if self.thrust { 0x98d9ed } else { 0xffcf7c };
        b.stroke(14, path, width, edge, 0.45 * fade);
        b.stroke(14, path, width * 0.31, 0xfffbe6, 0.96 * fade);
        b.stroke(
            12,
            |x| path(x) - self.cross * width * (1. - x) * 0.93,
            width * 0.12,
            edge,
            0.68 * fade,
        );
        let tip = self.tip(t);
        let tangent = (tip - self.tip(t - 0.013))
            .try_normalize()
            .unwrap_or(self.axis);
        b.spark(
            tip,
            tangent * self.tile * 0.16,
            width * 0.20,
            0xfff5c9,
            0.74 * fade,
        );
        b.flush();
    }
}

impl Reaction {
    pub(crate) fn metal_hit(self, at: Vec2, tile: f32, age: f32, light: Option<&Material>) {
        if !(0.0..0.32).contains(&age) {
            return;
        }
        let mut b = Brush::new(light);
        let axis = self.direction;
        let cross = axis.perp() * if axis.x < 0. { -1. } else { 1. };
        let thrust = self.weapon != Weapon::Other;
        let cut = if thrust {
            axis
        } else {
            axis * 0.54 + cross * 0.84
        };
        let shock = self.shock();
        let size = tile * (0.69 + 0.44 * self.force);
        let flash = 1. - ease(age / 0.099);
        if flash > 0. {
            b.bloom(at, size * 0.49, size * 0.36, 0xffb94e, 0.39 * flash);
            b.glint(
                at,
                cut * size * (0.42 + 0.19 * shock),
                0xffe7ac,
                0.88 * flash,
            );
            let reach = cut * size * (0.33 + shock * 0.18);
            b.ray(at - reach * 0.52, at + reach, size * 0.061, 0xffffdf, flash);
        }
        // 粗屑飞得慢，细屑略有延迟，起点留在碰撞处。按绝对时间采样以兼容顿帧与快进。
        let count = 6 + (5. * shock) as usize;
        for i in 0..count {
            let seed = (i * 7 % 11) as f32 / 11.;
            let u = (age - seed * 0.028) / (0.146 + 0.122 * seed + 0.027 * shock);
            if !(0.0..1.).contains(&u) {
                continue;
            }
            let side = if i % 2 == 0 { 1. } else { -1. };
            let front = if i % 4 == 0 {
                -0.41
            } else {
                0.22 + seed * 0.84
            };
            let v =
                axis * front + cross * side * (0.21 + (i * 3 % 7) as f32 * 0.11) - Vec2::Y * 0.14;
            let g = Vec2::Y * 0.48;
            let p = at + size * (v * u * (1.34 - 0.46 * u) + g * u * u);
            let tail = size * (v * (1.34 - 0.92 * u) + 2. * g * u) * (0.19 - 0.115 * u);
            let color = if i % 3 == 0 && thrust {
                0xbcecff
            } else if i % 3 == 1 {
                0xffb044
            } else {
                0xfff2ad
            };
            let a = (1. - ease(u)) * (0.84 + 0.16 * shock);
            b.spark(p, tail, size * (0.011 + 0.012 * seed), color, a);
            b.ray(p - tail, p, size * 0.014, 0xfffad7, a);
        }
        b.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steel_tracks_meet_on_contact_in_both_directions() {
        for (weapon, stroke) in [
            (Weapon::Pike, Stroke::Pike),
            (Weapon::Charge, Stroke::Lance),
            (Weapon::Charge, Stroke::MountedCut),
            (Weapon::Charge, Stroke::MountedThrust),
            (Weapon::Other, Stroke::Cut),
        ] {
            for dir in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y, vec2(-1., 1.)] {
                let tile = 64.;
                let target = dir * tile;
                let end = target + Vec2::Y * (weapon.contact_y() - 0.5) * tile;
                let swing = Swing {
                    weapon,
                    heavy: true,
                    target: dir,
                };
                let hit = Reaction {
                    direction: dir.normalize(),
                    force: 0.86,
                    weapon,
                    special: false,
                };
                let edge = Edge::new(swing, Vec2::ZERO, target, tile, stroke);
                let before = end - edge.tip(CONTACT - 0.0001);
                let after = edge.tip(CONTACT + 0.0001) - end;
                assert_eq!(edge.tip(CONTACT), end);
                assert!(before.dot(dir) > 0. && after.dot(dir) > 0.);
                assert!(before.normalize().dot(after.normalize()) > 0.999);
                assert!((before.length() / after.length() - 1.).abs() < 0.02);
                for t in [0.0, 0.181, 0.225, CONTACT, 0.339, 0.45] {
                    edge.draw(t, None);
                    hit.metal_hit(end, tile, t - CONTACT, None);
                }
            }
        }
    }
}
