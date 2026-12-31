//! 武圣断岳。勒马时显出眉眼，金线随视线先行。出刀后沿同一条斜弧推进，
//! 粒子按各自的脱离时刻取位置和速度，冲击、空中碎片与地面尘浪分别衰减。
use super::*;

const CINNABAR: Palette = Palette(0x26031a, 0xf51e0c, 0xffab32);
const GOLDEN: Palette = Palette(0xb32306, 0xff9514, 0xfff6be);
const SOOT: u32 = 0x100911;

impl Skill {
    pub(crate) fn is_sundering(self) -> bool {
        matches!(
            self,
            Self::Spell(Spell {
                form: Form::Sundering,
                ..
            })
        )
    }
}

fn side(i: u32) -> f32 {
    if i % 2 == 0 {
        -1.
    } else {
        1.
    }
}

fn flare(b: &mut Brush, p: Vec2, axis: Vec2, a: f32) {
    let l = axis.length();
    b.mist(p, axis * 0.85, 0.16, 0xfa2e09, a);
    b.spark(p, Vec2::ZERO, l * 0.036, 0xffcc45, a);
    b.glint(p, axis * 0.23, 0xff9a12, a);
    b.ray(p - axis, p + axis, l * 0.013, 0xff8d1b, a);
    b.ray(p - axis * 0.69, p + axis * 0.69, l * 0.006, 0xffffdc, a);
}

// 纸面以格子为尺度，眼神的方向跟随武将。原画中两个瞳孔的坐标以 768 × 1024 为准。
fn portrait(c: &Cast, b: &mut Brush, g: &General, sign: f32) {
    let (u, t) = (c.tile, c.age);
    let open = ease((t - 0.06) / 0.32);
    let burn = ease((t - g.release + 0.11) / 0.24);
    let a = ease((t - 0.04) / 0.20) * (1. - burn * burn);
    if a < 0.005 || b.portrait.is_none() || b.wash.is_none() {
        return;
    }
    let slide = ease((t - 0.09) / 0.69);
    let center =
        c.from.lerp(c.to, 0.43) + vec2(sign * (-0.31 + slide * 0.36), -1.05 - slide * 0.042) * u;
    let size = vec2(sign * 5.95, 2.14) * u * (0.93 + 0.07 * slide);
    let at = |x: f32, y: f32| center + size * vec2(x - 0.5, y * 0.5);
    let streak = |q: f32, y: f32| at(q, y - (q - 0.5) * 0.46);
    b.vapour(center, vec2(size.x * 0.71, -u * 0.28), 0.33, SOOT, a);
    b.paint_ink(|w| {
        // 浓墨先铺底，飞白边缘开出眼神，再由刀风向前撕开。
        for i in 0..14 {
            let x = noise(900 + i);
            let pt = streak(x, side(i) * (0.37 + noise(i + 10) * 0.2));
            let m = pulse(t, 0.06 + x * 0.13, 0.44 + x * 0.2, g.release + 0.19);
            w.smoke(
                pt,
                vec2(sign, -0.12) * u * (0.33 + noise(i + 109) * 0.9),
                0.32,
                noise(i + 512),
                0.42,
                m * a * 0.88,
            );
        }
        for i in 0..6 {
            let k = i as f32;
            let sy = side(i);
            let y = sy * (0.53 + noise(i + 21) * 0.21);
            w.ribbon(
                0.08 * t + 0.11 * k,
                if i < 2 { 0.65 } else { 0.06 },
                a * 0.82 * (1. - burn),
                |q| {
                    let s = burn * 0.56 + q * (open * 1.06 - burn * 0.53);
                    let p = streak(
                        s,
                        y * (1. - 0.73 * (2. * s - 1.).powi(2)) + 0.065 * (q * 6. + k).sin(),
                    );
                    (
                        p,
                        vec2(
                            0.,
                            sy * u * (if i < 2 { 0.09 } else { 0.22 }) * (PI * q).sin(),
                        ),
                    )
                },
            );
        }
        w.gaze(center, size, open, burn, a);
    });
    // 这里只叠加瞳光，面部轮廓、笔触、明暗均来自原立绘。
    let flash = pulse(t, g.wind - 0.06, 0.56, g.release + 0.04);
    for (x, y, k) in [(299., 366., 1.), (170., 391., 0.68)] {
        let eye = at(0.5 + (0.41 - x / 768.) / 1.68, (y / 1024. - 0.355) / 0.26);
        flare(
            b,
            eye,
            vec2(sign, -0.095) * (0.25 + 0.78 * flash) * u * k,
            flash * a,
        );
    }
    // 金箔和墨滴只沿笔触的毛边析出，保留眉眼间的暗部。
    for i in 0..126 {
        let r = noise(300 + i);
        let phase = (t - 0.12 - r * 0.34) / (0.31 + 0.28 * noise(610 + i));
        if !(0.0..1.).contains(&phase) {
            continue;
        }
        let p = streak(r, side(i) * (0.48 + 0.24 * noise(133 + i)))
            + vec2(sign * (phase + burn) * 0.74, side(i) * phase * 0.18) * u;
        let v = vec2(sign, -0.16) * u;
        let alpha = a * (PI * phase).sin();
        if i % 3 == 0 {
            b.spark(
                p,
                v * (0.022 + noise(37 + i) * 0.13),
                u * 0.009,
                0xffb43a,
                alpha,
            );
        } else {
            let z = noise(144 + i);
            b.ray(
                p - v * 0.12 * z,
                p + v * 0.06 * z,
                u * (0.006 + z * 0.026),
                if i % 4 == 0 { 0xffbc4c } else { SOOT },
                alpha,
            );
        }
    }
}

// 出刀瞬间的切线朝前，斩至脚下时切线接近垂直。q=0 恒为被击中格。
#[derive(Clone, Copy)]
struct Edge {
    center: Vec2,
    sign: f32,
    u: f32,
}
impl Edge {
    fn at(self, q: f32) -> Vec2 {
        self.center + vec2(self.sign * q * (1.89 - 1.29 * q), q * (2.15 + 0.54 * q)) * self.u
    }
    fn tangent(self, q: f32) -> Vec2 {
        vec2(self.sign * (1.89 - 2.58 * q), 2.15 + 1.08 * q).normalize_or_zero()
    }
    fn normal(self, q: f32) -> Vec2 {
        self.tangent(q).perp() * self.sign
    }
    // 从肩后到接触点加速，命中后仍有一次短促的随动，避免提前穿过目标。
    fn front(self, t: f32, g: &General) -> f32 {
        let k = ((t - g.release) / (g.impact - g.release)).clamp(0., 1.);
        -1.02 * (1. - k * k) + 0.306 * ease((t - g.impact) / 0.066)
    }
}

impl Cast<'_> {
    pub(super) fn blade_point(&self, t: f32, g: &General) -> Vec2 {
        let edge = Edge {
            center: self.to,
            sign: self.facing(),
            u: self.tile,
        };
        edge.at(edge.front(t, g))
    }

    fn facing(&self) -> f32 {
        if self.to.x < self.from.x {
            -1.
        } else {
            1.
        }
    }

    // 地裂随刃口从中心向四邻推进。只向实际受击的队伍延伸，脚下的亮点和扣血同拍。
    pub(super) fn sundering_faults(&self, b: &mut Brush, g: &General) {
        let u = self.tile;
        let foot = self.to + Vec2::Y * u * 0.38;
        let t = self.age - g.impact;
        let reach = (t / g.spread).clamp(0., 1.);
        let fade = 1. - ease((t - g.spread) / 0.46);
        if reach <= 0. || fade <= 0. {
            return;
        }
        for h in self.targets.iter().filter(|h| h.landed) {
            let delta = h.pos - self.to;
            if delta.length() < u * 0.5 {
                continue;
            }
            let across = delta.perp();
            let seed = (h.id % 257) * 11;
            let end = reach + 0.26 * ease((t - g.spread) / 0.10);
            let crack = |q: f32| {
                let x = q * end;
                let k = (x * 8.).floor() as u32;
                let bend = (noise(seed + k) - 0.5) * (1. - (2. * x - 1.).powi(2)).max(0.);
                foot + delta * x + across * bend * 0.19
            };
            b.mist(
                foot + delta * reach * 0.56,
                delta * reach * 0.95,
                0.26,
                0xe81d02,
                fade,
            );
            b.stroke(16, crack, 0.115 * u, SOOT, fade);
            b.stroke(16, crack, 0.059 * u, 0xff3204, fade);
            b.stroke(16, crack, 0.018 * u, 0xffe48c, fade);
            for i in 0..6 {
                let q = 0.18 + i as f32 * 0.13;
                if q > reach {
                    break;
                }
                let base = crack(q / end);
                let r = noise(seed + 31 + i);
                let tip = base
                    + (delta * 0.12 + across * side(i) * (0.06 + 0.20 * r))
                        * ease((reach - q) / 0.17);
                b.ray(base, tip, 0.048 * u, SOOT, fade);
                b.ray(base, tip, 0.015 * u, 0xff6818, fade);
            }
            b.bloom(foot + delta * reach, 0.40 * u, 0.19 * u, 0xff5c08, fade);
        }
    }

    // 裂隙冲到脚边再挑起短刃和金屑，保留头顶飘字的空间。
    fn sundering_bursts(&self, b: &mut Brush, g: &General) {
        let u = self.tile;
        for h in self.targets.iter().filter(|h| h.landed) {
            let d = (h.pos - self.to) / u;
            if d.length() < 0.5 {
                continue;
            }
            let t = self.age - g.arrival(d.length());
            if !(0.0..0.46).contains(&t) {
                continue;
            }
            let side = if d.x.abs() > 0.5 {
                d.x
            } else {
                self.facing() * d.y
            };
            let foot = h.pos + Vec2::Y * u * 0.34;
            let flash = 1. - ease(t / 0.17);
            let slash = vec2(side * 0.31, -0.41) * u;
            let o = foot - Vec2::Y * u * 0.21;
            b.glint(o, slash, 0xffca65, flash);
            b.bloom(o, u * 0.34, u * 0.26, 0xff4308, flash * 0.77);
            let tail = ease(t / 0.23);
            let head = 0.58 + 0.42 * ease(t / 0.082);
            let arc = |q: f32| {
                let x = tail + (head - tail) * q;
                o + slash * (2. * x - 1.) + vec2(side, 0.3) * u * 0.10 * (PI * x).sin()
            };
            b.fire(14, arc, 0.078 * u, CINNABAR, 1. - tail);
            b.stroke(14, arc, 0.018 * u, GOLDEN.2, 1. - tail);
            for i in 0..26 {
                let j = 8500 + (h.id % 257) * 119 + i * 4;
                let age = t + 0.018 - 0.073 * noise(j);
                let k = age / (0.14 + 0.26 * noise(j + 1));
                if !(0.0..1.).contains(&k) {
                    continue;
                }
                let v = vec2((noise(j + 2) - 0.5) * 3.6, -1.3 - noise(j + 3) * 2.4) + d * 0.61;
                let pos = foot + u * age * (v + Vec2::Y * age * 6.7);
                let velocity = v + Vec2::Y * age * 13.4;
                b.spark(
                    pos,
                    velocity * u * 0.038 * (1. - k),
                    0.012 * u,
                    if i % 3 == 0 { 0xff6108 } else { 0xffe697 },
                    1. - k * k,
                );
            }
        }
    }

    pub(super) fn sundering_ground(&self, b: &mut Brush, g: &General) {
        let (u, t, sign) = (self.tile, self.age, self.facing());
        let foot = self.from + Vec2::Y * 0.42 * u;
        let dt = t - g.impact;
        let press = pulse(t, 0., g.release - 0.11, g.impact + 0.22);
        b.vapour(foot, Vec2::X * u * 1.51, 0.27, SOOT, press * 0.76);
        b.bloom(foot, u * 0.93, u * 0.31, 0xeb2704, press * 0.71);
        portrait(self, b, g, sign);
        // 马蹄踢起的烟先向后滚，再被腾空的热流带起。
        b.paint_ink(|w| {
            for i in 0..15 {
                let age = (t - 0.32 - noise(i + 41) * 0.41) / 0.62;
                if !(0.0..1.).contains(&age) {
                    continue;
                }
                let d = noise(i + 90);
                let p = foot
                    + u * vec2(
                        sign * (0.15 - 0.8 * d - (0.6 + d) * age),
                        -age * age * (0.11 + 0.43 * d) + noise(70 + i) * 0.17,
                    );
                w.smoke(
                    p,
                    vec2(-sign, -0.13) * u * (0.28 + age * 0.58),
                    0.43,
                    noise(i + 28),
                    0.11 + 0.30 * d,
                    (PI * age).sin() * 0.92,
                );
            }
        });
        if dt < 0. || !self.targets.iter().any(|v| v.landed) {
            return;
        }
        self.sundering_faults(b, g);
        let foot = self.to + Vec2::Y * 0.43 * u;
        let fall = 1. - ease(dt / (g.life - g.impact));
        b.bloom(foot, u * 1.38, u * 0.31, 0xff2d03, fall);
        // 赤痕压在地面，余烬沿落刀方向滑出后熄灭。
        for i in 0..74 {
            let j = 3369 + i * 3;
            let age = dt - 0.08 - noise(j) * 0.12;
            let k = age / (0.24 + noise(j + 2) * 0.38);
            if !(0.0..1.).contains(&k) {
                continue;
            }
            let d = vec2(
                side(i) * (0.57 + noise(j + 1) * 1.64),
                0.44 * noise(j + 2) - 0.16,
            );
            let pt = foot
                + u * (d * (1. - (1. - k).powi(3)) - Vec2::Y * (PI * k).sin() * noise(j) * 0.14);
            b.spark(
                pt,
                u * d * (1. - k).powi(2) * 0.16,
                0.011 * u,
                0xff590a,
                (PI * k).sin(),
            );
        }
        // 破土从刀尖入地点向两翼依次发生，尘浪和焦痕不随被击退的单位移动。
        b.paint_ink(|w| {
            for i in 0..24 {
                let r = noise(i + 260);
                let phase = (dt - 0.105 * r) / (0.43 + 0.28 * noise(i + 77));
                if !(0.0..1.).contains(&phase) {
                    continue;
                }
                let v = side(i);
                let reach = 1. - (1. - phase).powi(3);
                let at = foot
                    + vec2(
                        v * (0.36 + r * 1.37) * reach,
                        0.08 - 0.24 * phase - noise(712 + i) * 0.19,
                    ) * u;
                w.smoke(
                    at,
                    vec2(v, -0.12 - 0.47 * noise(i + 77)) * u * (0.28 + 0.56 * phase),
                    0.56,
                    noise(i + 483),
                    0.68 * (1. - phase),
                    pulse(phase, 0., 0.24, 1.),
                );
            }
            for i in 0..8 {
                let v = side(i);
                let axis = vec2(
                    v * (0.72 + noise(i + 42) * 1.23),
                    noise(i + 17) * 0.59 - 0.22,
                );
                let reach = ease((dt - noise(i + 53) * 0.064) / 0.18);
                w.ribbon(noise(i + 23), 0.67 * fall, fall, |q| {
                    let s = reach * q;
                    let at = foot
                        + u * (axis * s
                            + axis.perp()
                                * 0.023
                                * s
                                * ((s * 12. + i as f32).sin() + (s * 27.).cos()));
                    (at, axis.perp() * u * 0.065 * (1. - q) * reach)
                });
            }
        });
    }

    pub(super) fn sundering_foreground(&self, b: &mut Brush, trail: Option<Trail>, g: &General) {
        let (u, t, sign) = (self.tile, self.age, self.facing());
        let tip = trail.map_or(self.from - Vec2::Y * u * 0.37, |p| p.at(1.));
        let edge = Edge {
            center: self.to,
            sign,
            u,
        };
        let dt = t - g.impact;
        let a = pulse(t, 0.06, g.release - 0.076, g.release + 0.11);
        // 蓄势的金流先从身后吸向刃尖，出手前最后一瞬收紧。
        if a > 0. {
            let heat = ease((t - g.wind) / 0.31);
            let root = self.from + vec2(-sign * 0.74, 0.39) * u;
            let gather = |q: f32, i: f32| {
                let s = (q * PI).sin();
                root.lerp(tip, q)
                    + vec2(
                        sign * (-0.5 + 0.14 * (i + q * 5. - t * 4.).cos()),
                        -0.53 + (i + t * 6. + q * 5.).sin() * 0.28,
                    ) * s
                        * u
            };
            for i in 0..5 {
                let k = i as f32 * 1.37;
                b.stroke(33, |q| gather(q, k), u * 0.028, 0xfa3508, a * 0.59);
                b.stroke(33, |q| gather(q, k), u * 0.008, GOLDEN.2, a * 0.75);
            }
            for i in 0..126 {
                let k = noise(i + 20) * TAU;
                let x = (noise(i + 343) + t * (0.86 + noise(i + 396) * 0.69)).fract();
                let pos = gather(x, k);
                let v = (pos - gather(x - 0.028, k)) * (0.6 + heat * 0.84);
                let d = noise(i + 13);
                b.spark(
                    pos,
                    v,
                    (0.005 + d * 0.009) * u,
                    if i % 4 == 0 { 0xfff4a1 } else { 0xff600d },
                    a * (x * PI).sin(),
                );
            }
            if let Some(h) = trail {
                b.fire(18, |q| h.at(q), u * 0.061, GOLDEN, a);
            }
            flare(b, tip, vec2(sign, -0.18) * u * (0.25 + 0.58 * heat), a);
            b.bloom(tip, u * 0.44, u * 0.39, 0xff5a01, a * 0.75);
        }
        let recover = pulse(t, g.recover - 0.06, g.recover + 0.068, g.life);
        b.spark(tip, Vec2::ZERO, u * 0.018, 0xffad33, recover);
        if !self.targets.iter().any(|v| v.landed) {
            return;
        }
        // 由真实出手姿势牵出刀背到弧顶，斩击开始后锁住出手格，收刀不拉回余光。
        let release = trail.map_or(self.from, |p| p.1);
        let lift = pulse(t, g.release - 0.13, g.release + 0.015, g.release + 0.18);
        if lift > 0. {
            let grip = if t < g.release { tip } else { release };
            // 发力从手中出，刀风在身后挑起，一笔接到下斩的切线。
            let lead = ease((t - g.release + 0.134) / 0.16);
            let tail = ease((t - g.release - 0.055) / 0.13);
            let top = edge.at(-1.);
            let bring = |q: f32| {
                let s = tail + (lead - tail) * q;
                let w = 1. - s;
                grip * w * w * w
                    + (grip + vec2(-sign * 1.69, 0.11) * u) * (3. * s * w * w)
                    + (top - vec2(sign * 0.65, -0.01) * u) * (3. * w * s * s)
                    + top * s * s * s
            };
            // 抡刀的残影沿弧线内侧逐层消散，过刃时只留一道细亮边。
            for n in 1..7 {
                let a = n as f32 / 7.;
                let silk = |q: f32| {
                    let d = bring(q + 0.003) - bring(q - 0.003);
                    bring(q)
                        + d.normalize_or_zero().perp()
                            * u
                            * sign
                            * (0.031 + 0.26 * a * a)
                            * (PI * q).sin()
                };
                b.stroke(
                    28,
                    silk,
                    u * (0.045 + 0.028 * a),
                    0xeb1606,
                    lift * (1. - a * 0.84),
                );
                b.stroke(28, silk, u * 0.009, 0xffb41b, lift * (1. - a));
            }
            b.stroke(36, bring, u * 0.054, 0xff2d03, lift * 0.85);
            b.stroke(36, bring, u * 0.012, 0xffd76c, lift);
            for i in 0..53 {
                let q = noise(i + 9);
                let offset =
                    Vec2::from_angle(noise(i + 63) * TAU) * u * (0.011 + 0.12 * q * noise(i + 3));
                let p = bring(q);
                b.spark(
                    p + offset,
                    (p - bring(q - 0.03)) * 0.88,
                    0.012 * u,
                    0xff800c,
                    lift,
                );
            }
            flare(b, grip, vec2(1., 0.13) * u * 0.71, lift);
        }
        if t < g.release {
            return;
        }
        edge.slash(b, t, g, self.rank);
        if dt >= 0. {
            edge.impact(b, dt, self.rank);
            self.sundering_bursts(b, g);
        }
    }
}

impl Edge {
    fn slash(self, b: &mut Brush, t: f32, g: &General, rank: usize) {
        let dt = t - g.impact;
        if dt > 0.56 {
            return;
        }
        let head = self.front(t, g);
        let tail = -1.02 + 1.20 * ease((dt + 0.06) / 0.38);
        let line = |q: f32| tail + (head - tail) * q;
        let u = self.u;
        let shell = pulse(t, g.release, g.impact + 0.017, g.impact + 0.43);
        let alpha = ease((t - g.release) / 0.095) * (1. - ease((dt - 0.06) / 0.29));
        let glow = pulse(dt, -0.112, 0.012, 0.235);
        if head <= tail || alpha < 0.004 {
            return;
        }
        let growth = ease((head - tail) / 0.55);
        let width = |s: f32| {
            u * growth
                * ease(s / 0.27).sqrt()
                * (0.09 + 0.29 * shell)
                * (1. - s).max(0.).powf(0.53)
                * (0.53 + 0.91 * s)
        };
        let path = |x: f32| self.at(line(x));
        // 刀口迎风的一面保持光滑。背风一面放出参差的飞白和细火舌。
        b.paint_ink(|w| {
            for i in 0..18 {
                let j = 1607 + i * 6;
                let z = noise(j);
                let ahead = i % 5 == 0;
                let k = if ahead { -0.57 } else { 1. };
                let heat = if i % 3 == 0 { 0.89 } else { 0.18 };
                let low = noise(j + 1) * 0.26;
                let high = 0.51 + 0.48 * noise(j + 2);
                let base = 0.11 + 0.57 * noise(j + 3);
                w.ribbon(
                    0.69 * (t - g.release) + noise(j + 4) * 0.52,
                    heat,
                    alpha * (0.61 + 0.39 * z),
                    |x| {
                        let s = low + (high - low) * x;
                        let q = line(s);
                        let shift = width(s)
                            * k
                            * ((0.16 + 1.70 * z) * (1. - 0.72 * x)
                                + 0.091 * (s * 13. + i as f32 + dt * 7.).sin());
                        let normal = self.normal(q);
                        let r = width(s) * base * (x * PI).sin().max(0.).sqrt();
                        (path(s) + normal * shift, normal * r)
                    },
                );
            }
            w.ribbon(0.83 * (t - g.release), 1., alpha, |x| {
                (path(x), self.normal(line(x)) * width(x) * 1.13)
            });
        });
        b.fire(48, path, u * 0.128, CINNABAR, alpha * 0.84);
        b.fire(48, path, u * 0.064, GOLDEN, alpha);
        b.stroke(48, path, u * 0.037, 0xffffe2, alpha);
        for i in 0..(25 + rank as u32 * 3) {
            let k = i as f32;
            let r = noise(908 + i);
            let d = if i % 4 == 0 {
                -0.24 - 0.67 * r
            } else {
                0.19 + 1.34 * r
            };
            let start = noise(1270 + i) * 0.56;
            let length = 0.11 + noise(i + 1127) * 0.40;
            let silk = |x: f32| {
                let s = start + x * length;
                let q = line(s);
                let shift = width(s) * d * (1. - 0.53 * x + 0.030 * (14. * s + 21. * dt + k).sin());
                path(s) + self.normal(q) * shift
            };
            b.stroke(16, silk, u * 0.024, 0xfc3705, alpha);
            b.stroke(
                16,
                silk,
                u * 0.010,
                if i % 4 == 0 { GOLDEN.2 } else { 0xff910c },
                alpha,
            );
        }
        b.glint(path(0.96), self.tangent(head) * u * 0.5, 0xffde62, shell);
        for i in 1..10 {
            let s = i as f32 / 10.;
            b.mist(
                path(s),
                self.tangent(line(s)) * u * 0.83,
                0.36,
                0xff3204,
                alpha * 0.41,
            );
        }
        b.bloom(self.center, 1.42 * u, 0.96 * u, 0xff4104, glow * 0.84);

        // 火舌离开刃口向背风侧翻起，明暗由自身相位控制。
        for i in 0..46 {
            let j = 9418 + i * 4;
            let r = noise(j);
            let q = line(r);
            let v = self.tangent(q);
            let d = self.normal(q);
            let turn = noise(j + 2) * TAU + dt * 19.;
            let a = alpha * (0.42 + 0.36 * turn.sin());
            let l = (0.042 + noise(j + 1) * 0.42) * u * growth;
            let drop = width(r) * (0.3 + 1.11 * noise(j + 3));
            let p = path(r) + d * drop;
            let curl = |x: f32| p - v * l * x + d * l * x * (0.31 + 0.18 * (x * 5. + turn).sin());
            b.stroke(10, curl, u * 0.041, 0xff2203, a);
            b.stroke(10, curl, u * 0.012, 0xffdb43, a);
        }

        // 由出生时的刀尖位置和切线计算拖尾，收刀后火花按重力落下。
        for i in 0..(181 + rank as u32 * 16) {
            let r = noise(i + 593).powf(0.68);
            let birth = g.release + 0.285 * r;
            let age = t - birth;
            let z = noise(i + 314);
            let k = age / (0.135 + 0.19 * z);
            if !(0.0..1.).contains(&k) {
                continue;
            }
            let q = self.front(birth, g);
            let v = self.tangent(q) * (1.39 + noise(i + 733) * 3.78)
                + self.normal(q) * side(i) * (1.41 + noise(i + 863) * 4.4);
            let pos = self.at(q) + u * (v * age * (1. - k * 0.46) + Vec2::Y * age * age * 2.38);
            let a = (1. - k * k) * ease((t - g.release) / 0.07);
            let tail = (v * (1. - k * 0.82) + Vec2::Y * age * 4.76) * u;
            if i % 4 == 2 {
                b.ray(
                    pos - tail * 0.056,
                    pos + tail * 0.01,
                    u * (0.02 + z * 0.031),
                    SOOT,
                    a,
                );
            } else {
                b.spark(
                    pos,
                    tail * (0.014 + 0.037 * z),
                    u * (0.006 + z * 0.013),
                    if i % 3 == 0 { 0xffce52 } else { 0xff3909 },
                    a,
                );
            }
        }
    }

    fn impact(self, b: &mut Brush, dt: f32, rank: usize) {
        let u = self.u;
        let o = self.center;
        let hit = (1. - ease(dt / 0.155)).powi(2);
        let foot = o + Vec2::Y * u * 0.39;
        // 起始帧随命中停顿冻结，爆闪只出现一次。远端碎金随后超过近处的碎石。
        let axis = self.tangent(0.);
        flare(b, o, vec2(self.sign, -0.13) * u * 1.68, hit * 0.72);
        b.glint(o, axis * u * 0.94, 0xffc148, hit * 0.68);
        b.bloom(o, 0.54 * u, 0.51 * u, 0xffd65b, hit * 0.55);
        b.mist(
            foot,
            Vec2::X * u * 2.04,
            0.11,
            0xff390a,
            1. - ease(dt / 0.39),
        );
        for i in 0..23 {
            let d = Vec2::from_angle(TAU * noise(134 + i)) * vec2(1., 0.81);
            let reach = 0.49 + 1.38 * noise(322 + i);
            let k = dt / (0.096 + noise(441 + i) * 0.11);
            if k > 1. {
                continue;
            }
            let a = o + d * u * (0.152 + 0.43 * k);
            let z = o + d * u * reach * (0.46 + k);
            b.ray(a, z, u * 0.036, 0xff4506, 1. - k);
            b.ray(a, z, u * 0.011, 0xffffce, 1. - k);
        }
        // 熔金先高速溅开、受阻减速，余烬在空中翻转明灭。落点向两翼分，避开飘字。
        for i in 0..(236 + rank as u32 * 19) {
            let j = 2018 + i * 6;
            let r = noise(j);
            let age = dt + 0.045 - 0.24 * r * r;
            let z = noise(j + 1);
            let k = age / (0.21 + 0.46 * z);
            if !(0.0..1.).contains(&k) {
                continue;
            }
            let v = vec2(
                side(i) * (0.47 + 1.29 * noise(j + 2)),
                -(0.12 + 1.02 * noise(j + 3)),
            );
            let speed = 3.26 + noise(j + 4) * 6.9;
            let damping = (-4.9 * age).exp();
            let pos = foot.lerp(o, noise(j + 5) * 0.83)
                + u * (v * speed * (1. - damping) / 4.9 + Vec2::Y * age * age * 2.31);
            let tangent = v * (speed * damping) + Vec2::Y * age * 4.62;
            let a = (1. - k * k) * (0.78 + 0.22 * (r * 86. + k * 17.).cos());
            let col = if i % 5 == 0 {
                0xff3408
            } else if i % 3 == 0 {
                0xffe69e
            } else {
                0xff970c
            };
            b.spark(
                pos,
                tangent * u * (0.014 + r * 0.027),
                u * (0.004 + z * z * 0.016),
                col,
                a,
            );
            if i % 11 == 0 {
                b.glint(
                    pos,
                    Vec2::from_angle(z * TAU + age * 3.) * u * 0.104,
                    col,
                    a,
                );
            }
        }
        // 金屑从高速火花中分离，越远越细，翩转的背面只有一点反光。
        for i in 0..68 {
            let j = 8000 + i * 5;
            let k = (dt - noise(j) * 0.13) / (0.35 + noise(j + 2) * 0.34);
            if !(0.0..1.).contains(&k) {
                continue;
            }
            let dir = side(i);
            let z = noise(j + 3);
            let spin = k * 6. + TAU * z;
            let p = o + vec2(
                dir * (0.57 + noise(j + 1) * 1.83) * (1. - (1. - k).powi(4)),
                0.12 - (3.21 + 1.72 * z) * k * (1. - k) + k * 0.39,
            ) * u;
            let d = Vec2::from_angle(dir * spin) * u * (0.016 + 0.043 * noise(j + 4));
            let w = d.perp() * (spin * 2.).sin() * 0.49;
            let a = pulse(k, 0., 0.14, 1.) * 0.87;
            b.facet(
                [p - d, p - w, p + d, p + w],
                [0xff4506, 0xffa612, 0xffffbc, 0xff8300],
                [a; 4],
            );
        }
        for i in 0..38 {
            let j = 4081 + i * 4;
            let r = noise(j);
            let age = dt + 0.017 - 0.10 * noise(j + 1);
            let life = 0.22 + r * 0.45;
            let k = age / life;
            if !(0.0..1.).contains(&k) {
                continue;
            }
            let v = vec2(side(i) * (1.3 + noise(j + 2) * 2.1), -life * 10.8);
            let pos = foot + u * age * (v + Vec2::Y * age * 10.8);
            let z = noise(j + 3);
            let a = pulse(k, 0., 0.18, 1.);
            let d = Vec2::from_angle(r * TAU + age * (7. + r * 5.)) * u * (0.019 + 0.068 * z * z);
            let pts = [
                pos - d,
                pos + d.perp() * 0.41,
                pos + d * 0.71,
                pos - d.perp() * 0.74,
            ];
            b.facet(pts, [0x240f17, SOOT, 0x250411, 0x881712], [a; 4]);
            b.ray(pts[3], pts[2], u * 0.014, 0xffaf34, a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blade_reaches_the_target_at_contact_from_either_side() {
        let g = Skill::strategy("crescent").unwrap().general().unwrap();
        for sign in [-1., 1.] {
            let edge = Edge {
                center: vec2(730., 415.),
                sign,
                u: 72.,
            };
            assert_eq!(edge.at(edge.front(g.impact, g)), edge.center);
            let mut previous = edge.front(g.release, g);
            for i in 1..=120 {
                let t = g.release + (g.life - g.release) * i as f32 / 120.;
                let q = edge.front(t, g);
                let offset = edge.at(q) - edge.center;
                assert!(q >= previous && offset.y <= edge.u);
                assert_eq!(offset.x * sign < 0., t < g.impact);
                assert_eq!(offset.y < 0., t < g.impact);
                previous = q;
            }
        }
    }

    #[test]
    fn missed_strike_has_no_impact_burst() {
        let skill = Skill::strategy("crescent").unwrap();
        let g = skill.general().unwrap();
        for landed in [false, true] {
            let to = vec2(228., 172.);
            let cast = Cast {
                rank: 4,
                skill,
                from: vec2(84., 172.),
                to,
                tile: 72.,
                age: g.impact + 0.08,
                targets: &[Target {
                    pos: to,
                    id: 3,
                    landed,
                }],
            };
            let mut b = Brush::new(None);
            cast.sundering_foreground(&mut b, None, g);
            b.flush();
            assert_eq!(b.signature != 0, landed);
        }
    }
}
