//! 关羽与张飞的兵刃。光带与 Effekseer 拖尾共用一条曲线，零点是受击格心。
use super::*;
use crate::performance::{Weapon, CONTACT};

struct Strike {
    weapon: Weapon,
    axis: Vec2,
    wind: Vec2,
    to: Vec2,
    tile: f32,
}

/// 刃口光源和缎带头部取样同一段挥击，纵向或反向出招时也不偏离。
pub(crate) fn melee_head(
    weapon: Weapon,
    from: Vec2,
    to: Vec2,
    tile: f32,
    time: f32,
    wind: Vec2,
) -> Vec2 {
    let strike = Strike {
        weapon,
        axis: (to - from).normalize_or_zero(),
        wind,
        to,
        tile,
    };
    strike.point(strike.phase((time - CONTACT) / super::MELEE_WINDUP))
}

impl Strike {
    fn point(&self, phase: f32) -> Vec2 {
        let d = self.axis;
        let u = self.tile;
        if self.weapon == Weapon::Spear {
            // 抬矛、压平、贯出。命中后矛气沿进攻方向穿出，不再跟着马头退回。
            let height = self.wind - self.to;
            let start = height.lerp(d * height.dot(d).min(-0.54 * u), ease((phase + 0.7) / 0.66));
            return self.to + start * (-phase).max(0.) + d * u * phase.max(0.);
        }
        if d.y.abs() < 0.001 {
            // 侧身出刀时，提刀点和命中点决定椭圆的两条半轴。原画压马后刃尖
            // 只高出半身，固定一格高的光弧会从手上脱开，悬在头顶。
            let span = self.wind - self.to;
            let (y, x) = (phase * std::f32::consts::FRAC_PI_2).sin_cos();
            return self.to + vec2(span.x * (1. - x), -span.y * y);
        }
        let side = d.perp() * if d.x < 0. { -1. } else { 1. };
        let arc = |q: f32| {
            let (y, x) = (q * 1.74).sin_cos();
            self.to + (d * (x - 1.) * 0.91 + side * y * 1.05) * u
        };
        // 角色只有左右两套朝向。纵劈时从实刃过渡到朝向目标的弧面。
        arc(phase) + (self.wind - arc(-1.)) * ease((-phase - 0.47) / 0.53)
    }

    fn phase(&self, t: f32) -> f32 {
        if self.weapon == Weapon::Glaive && self.axis.y.abs() < 0.001 {
            // 触刃前后角速度相同。命中以后带动刀锋继续下切，再徐徐收势。
            if t < 0. {
                let k = (1. + t).max(0.);
                return k * (0.9 + 0.1 * k) - 1.;
            }
            let travel = 0.72;
            return travel * (1. - (1. - t * 1.1 / (2. * travel)).max(0.).powi(2));
        }
        if t < 0. {
            let k = (1. + t).max(0.);
            if self.weapon == Weapon::Glaive {
                k * k - 1.
            } else {
                k * (0.6 + 0.4 * k) - 1.
            }
        } else {
            let end = if self.weapon == Weapon::Glaive {
                0.68
            } else {
                0.53
            };
            end * (1. - (1. - t / end).max(0.).powi(2))
        }
    }

    fn tangent(&self, phase: f32) -> Vec2 {
        (self.point(phase + 0.002) - self.point(phase - 0.002))
            .try_normalize()
            .unwrap_or(self.axis)
    }

    // 16、17 是精灵材质的连续纹理。相邻四边形共享边缘和纹理坐标。
    fn ribbon(&self, b: &mut Brush, t: f32, width: f32, ink: Palette, alpha: f32) {
        if alpha < 0.005 || !(-1.0..1.48).contains(&t) {
            return;
        }
        let blade = self.weapon == Weapon::Glaive;
        let last = self.phase(t);
        let first = -1. + (last + 1.) * ease((t + 0.055) / 1.55);
        let [_, r, g, blue] = ink.1.to_be_bytes();
        let color = [r, g, blue, 255];
        let normal = vec4(if blade { 16. } else { 17. }, 0., (t + 1.) * 0.4, alpha);
        let pair = |q: f32| {
            let (p, tangent) = if blade {
                let s = first + q * (last - first);
                (self.point(s), self.tangent(s))
            } else {
                let head = self.point(last);
                let len = 0.13 + 0.94 * ease((t + 0.71) / 0.8) - 0.95 * ease((t - 0.18) / 1.22);
                (head - self.axis * self.tile * len * (1. - q), self.axis)
            };
            let cross = tangent.perp() * if self.axis.x < 0. { -1. } else { 1. };
            [-1., 1.].map(|y| Vertex {
                position: (p + cross * y * width * self.tile).extend(0.),
                uv: vec2(q, y),
                color,
                normal,
            })
        };
        let mut prev = pair(0.);
        let steps = if blade { 54 } else { 1 };
        for i in 1..=steps {
            let next = pair(i as f32 / steps as f32);
            b.quad([prev[0], next[0], prev[1], next[1]]);
            prev = next;
        }
    }

    fn swing(&self, b: &mut Brush, dt: f32, hand: Vec2) {
        let t = dt / super::MELEE_WINDUP;
        let blade = self.weapon == Weapon::Glaive;
        let pal = if blade { JADE } else { FLAME };
        let fade = ease((t + 1.) / 0.65) * (1. - ease((t - 0.24) / 1.04));
        self.ribbon(b, t, if blade { 0.34 } else { 0.28 }, pal, fade);
        attack::weapon_sprites(self.weapon, dt, self.tile, self.axis, false, |mut s| {
            match s.layer {
                3 => s.draw(b, hand),
                4 => {
                    let phase = self.phase((dt - s.age) / super::MELEE_WINDUP);
                    let p = self.point(phase);
                    let tangent = self.tangent(phase);
                    // 以出生点切线旋转火星和光晕，随时间从内刃剥离。
                    s.rotate(vec2(self.axis.dot(tangent), self.axis.perp_dot(tangent)));
                    if s.brush == 8 {
                        s.opacity *= 0.18;
                        s.x *= 1.45;
                    } else if s.brush == 6 {
                        s.opacity *= 0.23;
                    } else {
                        s.offset += tangent.perp() * self.tile * (s.seed - 0.5) * s.life * 0.49;
                        if s.seed > 0.46 {
                            s.color = [255, 195, 87, s.color[3]];
                        }
                    }
                    s.draw(b, p);
                }
                _ => {} // 原工程的圆弧由贴合兵器的光带替代。
            }
        });
    }
}

// 只在确实受击时进入，挥空不会产生碎片。刀刃向下切，矛沿前轴凿穿。
pub(super) fn impact(b: &mut Brush, weapon: Weapon, axis: Vec2, at: Vec2, u: f32, age: f32) {
    let blade = weapon == Weapon::Glaive;
    let cross = axis.perp() * if axis.x < 0. { -1. } else { 1. };
    let cut = if blade { cross } else { axis };
    let heat = 1. - ease(age / 0.135);
    if heat > 0. {
        for (d, len) in [(cut, 0.58), (cut.perp(), 0.26)] {
            quad(
                b,
                at,
                d * u * len,
                d.perp() * u * 0.037,
                [255, 235, 158, 255],
                vec4(3., 0.4, 0.25, heat),
            );
        }
    }
    attack::weapon_sprites(weapon, age, u, axis, true, |mut s| {
        match s.brush {
            7 => return, // 刀光沿切线散开，不在目标脸上再套一个圆环。
            8 => {
                s.x = cut * u * 0.52;
                s.y = cut.perp() * u * 0.29;
                s.opacity = 0.72;
            }
            12 => {
                s.brush = 13;
                s.offset = s.offset * 0.74 + cross * u * (0.14 - s.life) * s.life * 0.33;
                s.y *= 0.64;
                if s.seed < 0.32 {
                    s.color = [255, 191, 61, s.color[3]];
                }
            }
            3 if s.x.length() > 0.5 * u => {
                // 破甲光束从命中处向前缩短，末端沿惯性飘散。
                s.x *= 0.72;
                s.y *= 0.46;
                s.offset += axis * u * s.life * 0.31;
                s.opacity = 0.76;
            }
            3 => {
                let dir =
                    (cut * (0.43 + s.seed) + cut.perp() * (s.seed * 31.).sin()).normalize_or_zero();
                s.offset = dir * (s.offset.length() * 1.16 + u * s.life * 0.18)
                    + Vec2::Y * u * s.life.powi(2) * 0.23;
                s.x = dir * s.x.length() * (1. - s.life * 0.65);
                s.y = dir.perp() * s.y.length();
                if s.seed < 0.61 {
                    s.color = if blade {
                        [63, 240, 200, 233]
                    } else {
                        [255, 112, 25, 245]
                    };
                }
            }
            _ => {}
        }
        s.draw(b, at);
    });
}

// 复用横扫、破阵工程的轨迹层。蓄势时动作队列还没有受击者，接触后只认实战事件。
pub(super) fn technique(b: &mut Brush, c: &Cast, trail: Option<Trail>, art: Option<trio::TrioArt>) {
    let dt = c.age - c.skill.contact();
    let windup = c.skill.contact() - c.skill.weapon_wind();
    let t = dt / windup;
    if !(-1.0..1.5).contains(&t) || dt >= 0. && !c.targets.iter().any(|h| h.landed) {
        return;
    }
    let blade = c.skill == Skill::Sweep;
    let (ink, scale, iron) = art.map_or((c.skill.palette(), 1., false), trio::TrioArt::spear_trail);
    let axis = c.dir();
    let u = c.tile;
    let wind = trail.map_or(c.from + (axis * 0.21 - Vec2::Y * 0.48) * u, |p| p.1);
    let strike = Strike {
        weapon: if blade { Weapon::Glaive } else { Weapon::Spear },
        axis,
        wind,
        to: c.to,
        tile: u,
    };
    let fade = ease((t + 1.) / 0.51) * (1. - ease((t - 0.08) / 1.31));
    let width = if blade { 0.48 } else { 0.45 * scale };
    strike.ribbon(b, t, width, ink, fade * 0.91);
    let at = battle::frame(c, c.skill.contact());
    let flip = if axis.x < 0. { -1. } else { 1. };
    for p in baked_frame(battle::track(c.skill), 36 + at).chunks_exact(20) {
        if p[0] / 16 != 4 {
            continue;
        }
        let mut s = Sprite::decode(p, vec2(1., flip) * (u * scale / 4096.));
        let birth = (at as f32 - (s.age * 60.).round()) / 18.;
        let q = strike.phase(birth);
        let anchor = strike.point(q);
        let tangent = strike.tangent(q);
        s.rotate(tangent);
        s.palette(ink);
        s.opacity = fade
            * match s.brush {
                1 => {
                    // 蛇矛焰尾沿两股交错的枪劲撕开，铁壁专精换成冰蓝电弧。
                    s.offset += axis.perp() * u * (s.seed - 0.5) * (0.17 + s.life * 0.39);
                    if iron {
                        s.brush = 6;
                        s.color = [74, 200, 255, s.color[3]];
                    }
                    0.49
                }
                8 => 0.21,
                _ => {
                    s.offset += tangent.perp() * u * (s.seed - 0.5) * s.life * 0.76;
                    0.88
                }
            };
        s.draw(b, anchor);
    }
}

impl Renderer {
    // 鳞片坐标与脊骨绑定，脱落的金鳞沿用横扫工程中叶片的旋转和重力。
    pub(crate) fn dragon_scales(
        &self,
        b: &mut Brush,
        dt: f32,
        size: f32,
        alpha: f32,
        tail: f32,
        spine: impl Fn(f32) -> (Vec2, Vec2),
    ) {
        self.batch(b, |b| {
            let pair = |q: f32| {
                let (p, n) = spine(q);
                [-1., 1.].map(|y| Vertex {
                    position: (p + n * y).extend(0.),
                    uv: vec2(tail + q * (1. - tail), y),
                    color: [255; 4],
                    normal: vec4(18., q, dt, alpha),
                })
            };
            let mut prev = pair(0.);
            for i in 1..=96 {
                let next = pair(i as f32 / 96.);
                b.quad([prev[0], next[0], prev[1], next[1]]);
                prev = next;
            }
            for j in 0..3 {
                let at = ((dt - 0.1 - j as f32 * 0.17) * 60.).floor() as i32;
                if at < 0 {
                    continue;
                }
                for p in baked_frame(battle::track(Skill::Sweep), 36 + at).chunks_exact(20) {
                    if p[0] != 7 * 16 + 12 {
                        continue;
                    }
                    let mut s = Sprite::decode(p, Vec2::splat(size * 0.57 / 4096.));
                    let q = (s.seed * 0.85 + 0.27 * j as f32).fract();
                    let (anchor, n) = spine(q);
                    s.brush = 13;
                    s.palette(if s.seed > 0.52 { JADE } else { GOLD });
                    s.opacity = alpha * 0.91;
                    s.draw(b, anchor - n);
                }
            }
        });
    }

    pub(crate) fn spear_trail(
        &self,
        b: &mut Brush,
        c: &Cast,
        trail: Option<Trail>,
        art: trio::TrioArt,
    ) {
        self.batch(b, |b| technique(b, c, trail, Some(art)));
    }

    pub(crate) fn melee(
        &self,
        weapon: Weapon,
        from: Vec2,
        to: Vec2,
        tile: f32,
        t: f32,
        [hand, wind]: [Vec2; 2],
    ) {
        let Some(axis) = (to - from).try_normalize() else {
            return;
        };
        if !(0.04..0.49).contains(&t) {
            return;
        }
        let strike = Strike {
            weapon,
            axis,
            wind,
            to,
            tile,
        };
        self.batch(&mut Brush::new(None), |b| {
            strike.swing(b, t - CONTACT, hand)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn melee_tracks_start_at_the_weapon_and_pass_through_contact() {
        for weapon in [Weapon::Glaive, Weapon::Spear] {
            for axis in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y, vec2(-0.6, 0.8)] {
                let tile = 64.;
                let to = vec2(223., 146.);
                let wind = to - axis * tile + vec2(14., -33.);
                let strike = Strike {
                    weapon,
                    axis,
                    wind,
                    to,
                    tile,
                };
                assert!(strike.point(strike.phase(-1.)).distance(wind) < 0.001);
                assert_eq!(strike.point(strike.phase(0.)), to);
                let sample = |dt| {
                    let mut b = Brush::new(None);
                    strike.swing(&mut b, dt, wind);
                    b.flush();
                    b.signature
                };
                let contact = sample(0.);
                assert_ne!(contact, 0);
                for i in -12..=15 {
                    sample(i as f32 / 60.);
                }
                assert_eq!(contact, sample(0.));
                assert_eq!(sample(0.24), 0);
                let mut b = Brush::new(None);
                impact(&mut b, weapon, axis, to, tile, 0.08);
                b.flush();
                assert_ne!(b.signature, 0);
            }
        }
    }

    #[test]
    fn weapon_skills_wait_for_real_recipients() {
        for skill in [Skill::Sweep, Skill::Spear] {
            let to = vec2(187., 135.);
            let sample = |dt: f32, targets: &[Target]| {
                let c = Cast {
                    rank: 0,
                    skill,
                    from: to - Vec2::X * 64.,
                    to,
                    tile: 64.,
                    age: skill.contact() + dt,
                    targets,
                };
                let mut b = Brush::new(None);
                for ground in [true, false] {
                    battle::sprites(&mut b, &c, ground, None);
                    if skill == Skill::Sweep {
                        c.azure_dragon(&mut b, None, ground);
                    }
                }
                b.flush();
                b.signature
            };
            let hit = Target {
                id: 2,
                pos: to,
                landed: true,
            };
            assert_ne!(sample(-0.075, &[]), 0);
            assert_eq!(sample(0.06, &[]), 0);
            assert_eq!(
                sample(
                    0.34,
                    &[Target {
                        landed: false,
                        ..hit
                    }]
                ),
                0
            );
            assert_ne!(sample(0.06, &[hit]), 0);
            assert_ne!(sample(0.34, &[hit]), 0);
            assert_eq!(sample(skill.life() - skill.contact(), &[hit]), 0);
        }
    }
}
