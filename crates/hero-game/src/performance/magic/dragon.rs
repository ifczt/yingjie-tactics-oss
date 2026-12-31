//! 青龙偃月刀的普攻横扫。先画真实刃路，再从主目标放出环形冲击和绕阵升起的青龙。
use super::*;

impl Cast<'_> {
    pub(super) fn dragon(&self, b: &mut Brush, trail: Option<Trail>) {
        let (t, u, o) = (self.age, self.tile, self.to);
        let dt = t - self.skill.contact();
        let sign = if self.dir().x < 0. { -1. } else { 1. };
        let edge = |q: f32| match trail {
            Some(p) => p.at(q),
            None => self.from.lerp(o, q) - Vec2::Y * u * (PI * q).sin() * 0.91,
        };
        let swing = pulse(dt, -0.20, 0., 0.21);
        let draw = pulse(dt, -0.51, -0.22, 0.07);
        let h = edge(1.);
        if draw + swing > 0. {
            // 金色逆行星屑贴住刃尖。挥刀的拖尾按过去八帧的刀锋取样，左右镜像共用。
            for i in 0..12 {
                let p = (t * 2.6 + noise(i)).fract();
                let n = Vec2::from_angle(2.4 * i as f32 + 2.8 * t);
                let at = h + n * u * (1. - p) * (0.42 + 0.55 * noise(i + 3));
                b.ray(
                    at,
                    at - n * u * 0.16,
                    0.019 * u,
                    GOLD.2,
                    draw * (p * PI).sin(),
                );
            }
            b.stroke(24, edge, u * 0.071, JADE.1, draw);
            b.fire(24, edge, u * 0.067, JADE, swing);
            for i in 1..=2 {
                let n = i as f32;
                let cut = |q: f32| self.from.lerp(edge(q), 1. - 0.115 * n);
                b.stroke(
                    25,
                    cut,
                    u * 0.018,
                    if i == 1 { GOLD.2 } else { JADE.2 },
                    swing,
                );
            }
            // 纵向攻击同样从实际刃尖出发，在接触帧抵达主目标。
            let k = ease((dt + 0.083) / 0.083);
            let point = h.lerp(o, k);
            b.fire(
                14,
                |s| h.lerp(point, s) - Vec2::Y * (s * PI).sin() * u * 0.12 * k,
                u * 0.09,
                JADE,
                swing,
            );
            b.glint(point, vec2(sign, 0.21) * u * 0.48, JADE.2, swing);
        }
        if dt < 0. {
            return;
        }
        // 外刃在抵达各个格心时闪亮。中心留空，受击和数值始终可辨认。
        let ring = pulse(dt, 0., 0.086, 0.32);
        let r = (dt / WAVE_PER_TILE).min(1.8) * u;
        if ring > 0. {
            // 两道月牙沿波前掠过。尾部的小片以切向脱离，格心留给受击者。
            for side in [-1., 1.] {
                let base = self.dir() * side;
                let radial = |q: f32| base.rotate(Vec2::from_angle((dt * 9.6 - q * 2.46) * sign));
                let cut = |q: f32| o + radial(q) * r * (1. - 0.16 * q * q);
                b.fire(34, cut, u * 0.076, JADE, ring);
                b.stroke(
                    34,
                    |q| cut(q) + radial(q) * u * (0.03 + 0.09 * q),
                    0.022 * u,
                    GOLD.2,
                    ring,
                );
                for i in 0..14 {
                    let q = (i as f32 + 0.5) / 14.;
                    let drift = radial(q).perp() * sign * u;
                    let p = cut(q) - radial(q) * u * q * (0.06 + noise(i) * 0.24);
                    b.spark(
                        p,
                        drift * (0.03 + 0.09 * noise(i + 23)),
                        u * 0.012,
                        GOLD.2,
                        ring,
                    );
                }
            }
        }
    }

    // 龙首领着整条脊线从刀气里游出，收尾从尾梢向颈部消散。
    pub(crate) fn azure_dragon(
        &self,
        b: &mut Brush,
        fx: Option<&effekseer::Renderer>,
        ground: bool,
    ) {
        let dt = self.age - self.skill.contact();
        if !(0.065..0.84).contains(&dt) || !self.targets.iter().any(|h| h.landed) {
            return;
        }
        let u = self.tile;
        let sign = if self.to.x < self.from.x { -1. } else { 1. };
        let alpha = ease((dt - 0.065) / 0.19) * (1. - ease((dt - 0.55) / 0.29));
        let rise = ease((dt - 0.07) / 0.28);
        let exit = ease((dt - 0.46) / 0.38);
        let bank = 0.32 * (dt * 12. - 2.6).cos() - 0.49 * exit;
        let size = u * (0.55 + 0.45 * rise);
        let head = vec2(
            0.65 + 1.36 * ease((dt - 0.07) / 0.37) + 0.66 * exit,
            -0.56 - 0.68 * rise - 0.44 * exit - 0.14 * (dt * 13.).sin(),
        );
        if !ground {
            let center = self.to + head * vec2(sign, 1.) * size;
            let w = size * (2.25 + 0.12 * (dt * 11.).sin());
            dragon_head(b, center, w, sign, bank * sign, dt, alpha);
            return;
        }
        let axis = Vec2::from_angle(bank);
        // 从回卷的尾梢，经腹部、弓背到颈部。颈骨末段与头部共用切线。
        let knots = [
            vec2(0.86, 0.37),
            vec2(1.63, 0.87),
            vec2(0.87, 1.51),
            vec2(-0.53, 1.06),
            vec2(-1.97, 0.71),
            vec2(-2.29, -0.53),
            vec2(-1.43, -1.47),
            vec2(-0.31, -1.07),
            head - axis * 0.78,
            head,
            head + axis * 0.73,
        ];
        let tail = 0.86 * ease((dt - 0.31) / 0.55);
        let spine = |q: f32| {
            let s = (tail + (1. - tail) * q) * 8.;
            let i = (s as usize).min(7);
            let k = s - i as f32;
            let [a, p, r, z] = [knots[i], knots[i + 1], knots[i + 2], knots[i + 3]];
            let tangent = (r - a) * (1. - k) - (z - p) * k;
            let mut pos = p.lerp(r, ease(k)) + tangent * (0.5 * k * (1. - k));
            // 摆动从颈部往尾部传，头先抬起，尾部稍后再追上来。
            let wave = dt * 14. + s * 1.67;
            pos += vec2(0.19 * wave.cos(), 0.31 * wave.sin()) * (1. - ease((s - 5.3) / 2.7));
            self.to + pos * vec2(sign, 1.) * size
        };
        let tangent = |q: f32| (spine(q + 0.001) - spine(q - 0.001)).normalize_or_zero();
        let width =
            |q: f32| size * (0.025 + 0.204 * ease(q / 0.56) + 0.043 * ease((q - 0.84) / 0.16));
        let normal = |q: f32| tangent(q).perp() * sign;
        let crest = |q: f32| spine(q) - normal(q) * width(q);
        b.stroke(76, spine, size * 0.49, 0x1ddba5, alpha * 0.43);
        // 背鳍、鬃焰和末端的三股尾翎，全部沿脊线的局部坐标展开。
        for i in 0..29 {
            let q = 0.05 + i as f32 * 0.031;
            let root = crest(q);
            let forward = tangent(q);
            let up = -normal(q);
            let span = width(q) * (0.86 + noise(232 + i) * 0.81);
            let flick = (q * 26. + dt * 20.).sin();
            let plume = |x: f32| {
                root + span
                    * (up * (x * 0.77 + (x * TAU).sin() * 0.096 - 0.18)
                        - forward * x * (1.32 + 0.37 * flick))
            };
            b.stroke(9, plume, span * 0.57, 0x001e29, alpha);
            b.stroke(9, plume, span * 0.35, 0x05877c, alpha);
            b.stroke(9, plume, span * 0.091, 0x7cffe3, alpha);
        }
        let base = spine(0.037);
        let flow = -tangent(0.037);
        let tuft = size * (1. - 0.57 * ease(tail / 0.52));
        for i in 0..7 {
            let side = (i as f32 - 3.) / 3.;
            let len = 1.04 - 0.43 * side.abs() + 0.17 * noise(i + 433);
            let feather = |q: f32| {
                base + flow * tuft * q * len
                    + flow.perp()
                        * sign
                        * tuft
                        * q
                        * (side * 0.37 + 0.16 * (q * 7. - dt * 19. + side).sin())
            };
            b.stroke(18, feather, size * 0.16, 0x002b36, alpha);
            b.stroke(18, feather, size * 0.089, 0x03bc9b, alpha);
            b.stroke(
                18,
                feather,
                size * 0.021,
                if i == 4 { GOLD.2 } else { 0x9dffda },
                alpha,
            );
        }
        if let Some(fx) = fx {
            fx.dragon_scales(b, dt, size, alpha, tail, |q| {
                (spine(q), normal(q) * width(q))
            });
        } else {
            b.fire(72, spine, size * 0.21, JADE, alpha);
        }
        // 肩和胯跟随各自的脊骨，收尾经过关节时才隐去爪子。
        for (joint, phase) in [(0.41, 2.7), (0.81, 0.)] {
            let q = (joint - tail) / (1. - tail);
            if q > 0.1 {
                let f = tangent(q) * size;
                let n = normal(q) * size;
                dragon_claw(
                    b,
                    spine(q),
                    f,
                    n,
                    dt * 13. + phase,
                    alpha * ease((q - 0.1) / 0.38),
                );
            }
        }
    }
}

fn dragon_claw(b: &mut Brush, root: Vec2, f: Vec2, n: Vec2, t: f32, a: f32) {
    let u = f.length();
    let elbow = root - f * (0.22 + 0.066 * t.sin()) + n * 0.27;
    let palm = elbow + f * (0.31 + 0.08 * t.cos()) + n * (0.19 + 0.11 * t.sin());
    let arm = |q: f32| {
        let p = root.lerp(elbow, (q * 2.).min(1.));
        p.lerp(palm, (q * 2. - 1.).max(0.))
    };
    b.stroke(12, arm, u * 0.21, 0x001d28, a);
    b.stroke(12, arm, u * 0.147, 0x00876a, a);
    b.stroke(12, |q| arm(q) - n * 0.048, u * 0.04, 0x64f8c0, a);
    b.gem(
        [elbow, palm - n * 0.121, palm + f * 0.104, palm + n * 0.123],
        Palette(0x003437, 0x008468, 0x3fe49a),
        a,
    );
    for s in [-1., 0., 1.] {
        let knuckle = palm + f * (0.12 - s * s * 0.05) + n * (0.115 * s + 0.035);
        let finger = |q: f32| palm.lerp(knuckle, q) - n * 0.047 * (q * PI).sin();
        b.stroke(8, finger, u * 0.083, 0x00372f, a);
        b.stroke(8, finger, u * 0.048, 0x39d9a7, a);
        let nail = |q: f32| {
            knuckle + f * (0.29 * q - 0.16 * q * q - 0.021) + n * (0.18 * q * q - 0.053 * q)
        };
        b.stroke(8, nail, u * 0.063, 0x351e09, a);
        b.stroke(8, nail, u * 0.042, 0xf4b43c, a);
        b.stroke(8, nail, u * 0.021, 0xfff2b7, a);
    }
}

// 盘身穿过后景，只有龙首与长须掠过前景，保持受击队伍可见。
fn dragon_head(b: &mut Brush, center: Vec2, w: f32, sign: f32, yaw: f32, dt: f32, alpha: f32) {
    let local = |x: f32, y: f32| center + Vec2::from_angle(yaw).rotate(vec2(sign * x, y)) * w;
    b.bloom(center, w * 0.63, w * 0.38, 0x17cf9e, alpha * 0.67);
    for j in [-1., 1.] {
        let curl = |q: f32| {
            local(
                0.37 - 0.96 * q,
                0.005 + j * q * (0.21 + 0.095 * (q * 9. - dt * 13. + j).sin()),
            )
        };
        b.stroke(28, curl, 0.014 * w, 0x7c4a13, alpha);
        b.stroke(28, curl, 0.008 * w, 0xffe287, alpha);
    }
    b.beast(center, vec2(w, w * 0.5), 0., yaw, sign < 0., alpha);
    b.glint(
        local(0.199, -0.019),
        vec2(sign, 0.) * w * 0.113,
        0xffcc4b,
        alpha * 0.89,
    );
}
