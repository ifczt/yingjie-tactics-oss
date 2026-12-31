//! 无双乱舞。两道戟芒从实际出手帧分开，合在锁定格，再向四邻破开。
use super::*;

const LACQUER: Palette = Palette(0x160622, 0x881838, 0xff4560);
const AXES: [Vec2; 4] = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y];

/// 方天画戟有一根中锋和左右两道月牙。逐段构造弧刃，让刃腹的宽度和边缘高光独立。
fn halberd(b: &mut Brush, tip: Vec2, axis: Vec2, u: f32, a: f32) {
    if a < 0.01 {
        return;
    }
    let at = |x: f32, y: f32| tip + (axis * x + axis.perp() * y) * u;
    b.bloom(at(0.53, 0.), u * 0.80, u * 0.83, 0x9f0029, a * 0.66);
    b.fire(18, |q| at(0.19 + 1.94 * q, 0.), u * 0.070, LACQUER, a);
    b.fire(18, |q| at(0.1 + 1.84 * q, 0.), u * 0.024, GOLD, a);
    for x in [0.51, 0.59, 0.93, 1.04, 1.66] {
        b.ray(at(x, -0.109), at(x, 0.109), 0.031 * u, GOLD.2, a);
    }
    b.gem(
        [tip, at(0.45, 0.132), at(0.69, 0.), at(0.45, -0.132)],
        GOLD,
        a,
    );
    b.ray(tip, at(0.68, 0.), u * 0.038, 0xfffdf4, a);
    b.gem(
        [at(0.56, 0.), at(0.72, 0.10), at(0.88, 0.), at(0.72, -0.10)],
        LACQUER,
        a,
    );
    b.star(at(0.72, 0.), u * 0.24, GOLD, a, 0.75);
    for side in [-1., 1.] {
        // 戟缨落后于戟身，向两侧翻卷。
        let silk = |q: f32| at(0.85 + q * 0.83, side * q * (0.42 + 0.15 * (q * TAU).sin()));
        b.fire(23, silk, u * 0.046, BLOOD, a);
        b.stroke(
            22,
            |q| silk(q) + axis.perp() * side * q * u * 0.092,
            u * 0.018,
            GOLD.1,
            a * 0.8,
        );
        let edge = |q: f32| at(0.17 + 0.97 * q, side * (0.22 + 0.19 * (q * PI).sin()));
        b.fire(
            12,
            |q| at(0.57 + q * 0.15, side * 0.37 * q),
            u * 0.044,
            GOLD,
            a,
        );
        for j in 0..3 {
            let curve =
                |q: f32| edge(q) - axis.perp() * side * (PI * q).sin() * u * 0.054 * j as f32;
            b.stroke(20, curve, u * 0.070, [0xfff5be, 0xffbd46, 0xef331f][j], a);
        }
        b.fire(28, edge, u * 0.026, GOLD, a);
        b.star(edge(0.), u * 0.16, GOLD, a, 0.77);
    }
}

impl Cast<'_> {
    pub(super) fn moon_point(&self, start: Vec2, side: f32, s: f32) -> Vec2 {
        start.lerp(self.to, s)
            + self.tile
                * (s * PI).sin()
                * (self.dir().perp() * side * (0.73 + 0.25 * (s * TAU).sin()) - 0.31 * Vec2::Y)
    }

    pub(super) fn peerless_ground(&self, b: &mut Brush, g: &General) {
        let (t, u, p, c) = (self.age, self.tile, self.to, self.skill.palette());
        self.atmosphere(b, g);
        let feet = self.from + Vec2::Y * u * 0.38;
        // 赤兔踏地时马蹄下的旋纹收束，随后以较小的第二次踏地呼应反手劈击。
        for (at, size) in [(g.release, 1.), (g.impact, 0.69)] {
            let a = pulse(t, at - 0.53, at - 0.07, at + 0.29);
            let r = u
                * size
                * (1.26 - 0.65 * ease((t - at + 0.53) / 0.49) + 0.70 * ease((t - at) / 0.29));
            b.glow(feet, r, r * 0.41, c.0, 0.94 * a);
            b.ring(feet, r, 0.4, c, a, 4.7 * t);
            b.ring(feet, r * 0.8, 0.4, GOLD, a * 0.71, -3.9 * t);
        }
        let dt = t - g.impact;
        if t < g.release {
            return;
        }
        let a = pulse(dt, g.release - g.impact, 0., 0.48);
        b.glow(p, 1.68 * u, 1.51 * u, c.0, a * 0.87);
        for axis in AXES {
            let center = p + axis * u;
            let s = pulse(dt, -0.42, 0.07, 0.50);
            for side in [-1., 1.] {
                let end = center + axis * u * 0.45;
                let line = |q: f32| end - axis * q * u * 0.35 + axis.perp() * q * side * u * 0.30;
                b.fire(8, line, 0.027 * u, GOLD, s * 0.9);
            }
            if dt < 0. {
                continue;
            }
            // 落戟后按冲击波速度撕开四道裂痕，尾焰先暗，裂痕最后收掉。
            let front = (dt / g.spread).min(1.57);
            let k = 1. - ease(dt / 0.91);
            for side in [-1., 1.] {
                let slit = |q: f32| {
                    let x = front * q;
                    p + u
                        * (axis * x + axis.perp() * side * (0.05 * (18. * x).sin() + 0.17 * x * x))
                };
                b.stroke(22, slit, 0.11 * u, 0x230820, k);
                b.stroke(22, slit, 0.033 * u, c.1, k);
                b.stroke(22, slit, 0.009 * u, GOLD.2, k * k);
            }
        }
        if dt >= 0. {
            let f = ease(dt / 0.56);
            b.ring(p, u * (0.12 + 1.9 * f), 0.77, c, 1. - f, t * 4.);
            b.bloom(p, u * 1.72, u * 0.57, 0xfb3024, 0.84 * (1. - f));
        }
    }

    pub(super) fn peerless_foreground(&self, b: &mut Brush, trail: Option<Trail>, g: &General) {
        let (t, u, p, c) = (self.age, self.tile, self.to, self.skill.palette());
        let tip = trail.map_or(self.from, |path| path.at(1.));
        self.charge(b, g, tip, trail);
        if let Some(edge) = trail {
            for at in [g.release, g.impact] {
                let a = pulse(t, at - 0.23, at + 0.01, at + 0.32);
                for i in 0..5 {
                    let stroke = |q: f32| edge.at(q).lerp(self.from, 0.063 * i as f32);
                    b.fire(
                        28,
                        stroke,
                        u * 0.054,
                        if i == 0 { GOLD } else { c },
                        a * (1. - 0.17 * i as f32),
                    );
                }
                b.star(tip, u * 0.50, GOLD, a, t * 4.3);
            }
        }
        if t < g.release {
            return;
        }
        let start = trail.map_or(self.from, |edge| edge.1);
        let dt = t - g.impact;
        let k = ((t - g.release) / (g.impact - g.release)).clamp(0., 1.);
        // 两道弯月描出雉翎的弧度，释放后固定起点，收戟不会把刃气拉回。
        if dt < 0.23 {
            let head = 1. - (1. - k).powi(2);
            let a = pulse(dt, g.release - g.impact, g.release - g.impact + 0.075, 0.23);
            for side in [-1., 1.] {
                let curve = |s| self.moon_point(start, side, s);
                let ribbon = |q: f32| curve(head * q);
                b.stroke(38, ribbon, 0.18 * u, LACQUER.0, a * 0.74);
                b.fire(38, ribbon, u * 0.091, c, a);
                for j in 0..3 {
                    let d = self.dir().perp() * u * side * (0.057 + 0.058 * j as f32);
                    let plume = |q: f32| {
                        ribbon(q) + d * (q * PI).sin() * (1. + 0.34 * (q * TAU + 1.6 * t).cos())
                    };
                    b.stroke(28, plume, 0.018 * u, GOLD.2, a * 0.73);
                }
                b.star(curve(head), u * 0.34, GOLD, a, k * 5.);
                for j in 0..39 {
                    let phase = (noise(58 + j) + t * 1.96).fract();
                    let s = head * (1. - phase * 0.69);
                    let drift = phase * side * u * self.dir().perp() * (0.15 + noise(j) * 0.53);
                    b.spark(
                        curve(s) + drift,
                        curve(s) - curve(s - 0.035),
                        0.011 * u,
                        GOLD.2,
                        a * (1. - phase),
                    );
                }
            }
        }
        // 戟影顺着第二记下劈钉入地格。只在这里生成全场唯一的主耀斑。
        let plunge = ease((dt + 0.23) / 0.23);
        let axis = vec2(-(0.87 - 0.49 * plunge) * self.dir().x.signum(), -1.).normalize();
        let blade = p + axis * u * (1.73 * (1. - plunge) - 0.25);
        let strength = pulse(dt, -0.235, -0.016, 0.49);
        halberd(b, blade, axis, u * (0.36 + 0.64 * plunge), strength);
        if dt < 0. {
            return;
        }
        let flash = pulse(dt, -0.02, 0.018, 0.21);
        b.glint(p, u * Vec2::X * 1.95, 0xffea98, flash);
        b.bloom(p, 0.74 * u, 0.74 * u, 0xffd563, 0.79 * flash);
        // 刃尖在第 spread 秒抵达邻格，与扣血、震屏和受击共用同一时间轴。
        let radius = (dt / g.spread).min(1.62);
        let a = pulse(dt, 0., 0.085, 0.46);
        if a > 0. {
            for dir in AXES {
                let arc = |q: f32| {
                    let x = q * 2. - 1.;
                    p + u * (dir * (radius - 0.46 * x * x) + dir.perp() * x * 0.47)
                };
                b.stroke(24, arc, 0.14 * u, LACQUER.0, a);
                b.fire(24, arc, 0.073 * u, c, a);
                b.fire(18, |q| arc(q) - dir * 0.13 * u, 0.024 * u, GOLD, 0.83 * a);
            }
        }
        for h in self.targets.iter().filter(|h| h.landed) {
            let age = t - g.arrival(h.pos.distance(p) / u);
            if age < 0. {
                continue;
            }
            self.shatter(b, g, h, age);
            let slash = pulse(age, -0.01, 0.055, 0.28);
            for side in [-1., 1.] {
                let d = vec2(0.72, side * 0.66);
                b.fire(
                    18,
                    |q| h.pos + u * (d * (q - 0.5) * 1.19 + d.perp() * 0.09 * (q * PI).sin()),
                    0.053 * u,
                    c,
                    slash,
                );
            }
        }
    }
}
