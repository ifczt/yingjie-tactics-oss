//! 虎牢关。合围两面合刃、连矢一快一慢、白马踏雪。赈济长出麦穗，换马留下蹄印。
use super::*;

impl General {
    pub(super) fn is_pass_skill(&self) -> bool {
        matches!(
            self.form,
            Form::Pincer
                | Form::LetterArrow
                | Form::TwinArrows
                | Form::Granary
                | Form::Remount
                | Form::WhiteHorse
        )
    }
}

// 马蹄内外缘和蹄钉，开口朝向行进方向。
fn hoof(b: &mut Brush, p: Vec2, f: Vec2, u: f32, c: Palette, a: f32) {
    let arc = |q: f32| {
        let r = q * 4.48 - 2.24;
        p + u * (f * r.cos() + f.perp() * r.sin() * 0.79)
    };
    b.stroke(24, arc, u * 0.37, c.0, a);
    b.fire(24, arc, u * 0.14, c, a);
    for q in [0.10, 0.25, 0.38, 0.62, 0.75, 0.90] {
        b.ray(arc(q), arc(q) + u * 0.026 * f, u * 0.10, c.2, a);
    }
}

// 银鬃、面甲和缰绳分开绘制，镜像时马首仍朝冲击方向。
fn steed(b: &mut Brush, p: Vec2, sign: f32, u: f32, c: Palette, a: f32, age: f32) {
    let at = |x: f32, y: f32| p + u * vec2(sign * x, y);
    let rim = [
        (-0.42, 0.37),
        (-0.35, -0.03),
        (-0.16, -0.37),
        (-0.25, -0.62),
        (-0.04, -0.51),
        (0.12, -0.64),
        (0.10, -0.44),
        (0.26, -0.33),
        (0.55, 0.03),
        (0.47, 0.17),
        (0.32, 0.14),
        (0.02, 0.01),
        (-0.05, 0.16),
        (-0.02, 0.33),
    ];
    for pair in rim.windows(2) {
        let [(x, y), (r, s)] = [pair[0], pair[1]];
        b.ray(at(x, y), at(r, s), u * 0.074, c.0, a);
        b.ray(at(x, y), at(r, s), u * 0.024, c.2, a);
    }
    for j in 0..6 {
        let k = j as f32;
        let mane = |q: f32| {
            at(
                -0.14 - k * 0.052 - q * (0.75 - k * 0.048),
                -0.4 + k * 0.122 + q * 0.20 + q * (age * 16. + q * 6. + k * 0.51).sin() * 0.06,
            )
        };
        b.fire(18, mane, u * (0.033 - k * 0.003), c, a);
    }
    b.fire(
        12,
        |q| at(0.43 - q * 0.47, 0.05 - q * 0.19 + 0.14 * (q * PI).sin()),
        u * 0.018,
        GOLD,
        a,
    );
    b.gem(
        [
            at(0.01, -0.25),
            at(0.17, -0.23),
            at(0.23, -0.29),
            at(0.14, -0.19),
        ],
        GOLD,
        a,
    );
    b.star(at(0.15, -0.22), u * 0.13, GOLD, a, 0.3);
}

impl Cast<'_> {
    pub(super) fn pass_ground(&self, b: &mut Brush, g: &General) {
        let (t, u, o, p, c) = (
            self.age,
            self.tile,
            self.from,
            self.to,
            self.skill.palette(),
        );
        let k = ease((t - g.release) / (g.impact - g.release));
        if g.form == Form::LetterArrow {
            return self.letter_ground(b, g);
        }
        self.atmosphere(b, g);
        let feet = o + Vec2::Y * u * 0.39;
        let wind = pulse(t, 0., g.wind, g.impact);
        b.glow(feet, u * 0.94, u * 0.4, c.0, wind);
        let dt = t - g.impact;
        let f = (p - o).try_normalize().unwrap_or(Vec2::X);
        let a = pulse(t, g.wind, g.impact, g.life - 0.03);
        let floor = p + Vec2::Y * u * 0.39;
        match g.form {
            Form::WhiteHorse | Form::Remount => {
                for i in 0..6 {
                    let q = (i as f32 + 1.) / 7.;
                    let at =
                        feet.lerp(floor, q) + f.perp() * u * if i % 2 == 0 { 0.13 } else { -0.13 };
                    hoof(b, at, f, 0.12 * u, c, a * ease((k - q) * 6.));
                }
                if g.form == Form::WhiteHorse {
                    for side in [-1., 1.] {
                        for j in 0..4 {
                            let v = j as f32;
                            let stroke = |q: f32| {
                                o.lerp(p, q * k)
                                    + f.perp()
                                        * u
                                        * side
                                        * (0.14 + v * 0.10 + 0.20 * (q * PI).sin())
                            };
                            b.stroke(18, stroke, u * 0.019, c.1, a * (0.78 - v * 0.12));
                        }
                    }
                }
            }
            Form::Pincer => {
                for s in [-1., 1.] {
                    let at = p + f * u * s * (0.94 - 0.67 * k);
                    for d in [-1., 1.] {
                        b.fire(
                            10,
                            |q| at + (s * f + d * f.perp()) * q * 0.32 * u,
                            0.037 * u,
                            c,
                            a,
                        );
                    }
                }
            }
            Form::Granary => {
                for i in 0..9 {
                    let d = Vec2::from_angle(i as f32 * TAU / 9. + t);
                    let at = |r: f32, y: f32| floor + vec2(1., 0.38) * (d * r + d.perp() * y) * u;
                    b.gem(
                        [
                            at(0.28, 0.),
                            at(0.51, 0.13),
                            at(0.68 + 0.26 * k, 0.),
                            at(0.57, -0.10),
                        ],
                        c,
                        a * 0.85,
                    );
                }
            }
            Form::TwinArrows => {
                for j in 0..3 {
                    let at = o.lerp(p, 0.38 + 0.19 * j as f32);
                    for d in [-1., 1.] {
                        b.ray(
                            at,
                            at + u * (d * f.perp() - f) * 0.134,
                            u * 0.025,
                            c.1,
                            a * (1. - k),
                        );
                    }
                }
            }
            _ => unreachable!(),
        }
        if dt > 0. && self.targets.iter().any(|h| h.landed) {
            let r = ease(dt / 0.59);
            b.ring(floor, u * (0.27 + 0.85 * r), 0.42, c, 1. - r, t * 4.);
        }
    }

    pub(super) fn pass_foreground(&self, b: &mut Brush, trail: Option<Trail>, g: &General) {
        let (t, u, o, p, c) = (
            self.age,
            self.tile,
            self.from,
            self.to,
            self.skill.palette(),
        );
        let tip = trail.map_or(o, |e| e.at(1.));
        let release = trail.map_or(o, |e| e.1);
        let f = (p - o).try_normalize().unwrap_or(Vec2::X);
        let sign = if f.x < 0. { -1. } else { 1. };
        if g.form != Form::LetterArrow {
            self.charge(b, g, tip, trail);
        }
        let wind = pulse(t, g.wind, g.release, g.release + 0.23);
        if let Some(edge) = trail {
            b.fire(19, |q| edge.at(q), 0.055 * u, c, wind);
        }
        let dt = t - g.impact;
        let age = (t - g.release) / (g.impact - g.release);
        let k = ease(age);
        let a = pulse(t, g.wind, g.release + 0.08, g.impact + 0.22);
        let landed = self.targets.iter().any(|h| h.landed);
        match g.form {
            Form::LetterArrow => self.letter(b, trail, g),
            Form::TwinArrows => {
                // 第二箭稍后离弦，走短弧追上第一箭，同一时刻命中。
                for side in [-1., 1.] {
                    let q = if side < 0. { age } else { (age - 0.26) / 0.74 };
                    if !(0.0..=1.1).contains(&q) {
                        continue;
                    }
                    let path = |v: f32| {
                        release.lerp(p, v)
                            + f.perp()
                                * side
                                * (v * PI).sin()
                                * u
                                * if side < 0. { 0.39 } else { 0.23 }
                    };
                    let at = path(q);
                    let d = (at - path(q - 0.04)).normalize_or_zero();
                    b.fire(24, |x| path((q - x * 0.59).max(0.)), 0.04 * u, c, a);
                    b.ray(at, at - d * 0.47 * u, 0.025 * u, c.2, a);
                    for r in [-1., 1.] {
                        b.ray(
                            at,
                            at + u * (-d * 0.17 + d.perp() * r * 0.067),
                            0.044 * u,
                            GOLD.2,
                            a,
                        );
                        b.ray(
                            at - d * u * 0.36,
                            at + u * (-d * 0.46 + d.perp() * r * 0.064),
                            0.032 * u,
                            c.1,
                            a,
                        );
                    }
                }
            }
            Form::Pincer => {
                for side in [-1., 1.] {
                    let arc = |q: f32| {
                        let w = q - 0.5;
                        p + u * side * (f * (0.87 - k * 1.12 + w * w * 1.48) + f.perp() * 1.39 * w)
                    };
                    b.fire(28, arc, 0.094 * u, c, a);
                    b.stroke(26, |q| arc(q) + u * side * f * 0.08, 0.023 * u, GOLD.2, a);
                    b.star(arc(0.45), 0.22 * u, c, a, 3. * t);
                }
            }
            Form::WhiteHorse => {
                let head = o.lerp(p, k * 0.88) + vec2(0., -0.39 - 0.35 * (k * PI).sin()) * u;
                b.bloom(head, 0.74 * u, 0.58 * u, c.0, a);
                steed(b, head, sign, u * (0.72 + 0.51 * k), c, a, t);
                b.fire(
                    22,
                    |q| release.lerp(p, q * k) - Vec2::Y * 0.22 * u * (q * k * PI).sin(),
                    0.047 * u,
                    c,
                    a,
                );
            }
            Form::Granary | Form::Remount => {
                let high =
                    |x: f32| release.lerp(p, x) - Vec2::Y * u * (0.48 * x + 0.74 * (x * PI).sin());
                if age >= 0. {
                    let end = high(k);
                    for side in [-1., 1.] {
                        b.fire(
                            24,
                            |q| high(q * k) + Vec2::X * u * side * 0.12 * (q * TAU).sin(),
                            u * 0.026,
                            c,
                            a,
                        );
                    }
                    b.star(end, u * 0.36, GOLD, a, t * 3.);
                }
                if dt >= 0. && landed {
                    let h = pulse(dt, -0.01, 0.13, g.life - g.impact);
                    let mid = p - Vec2::Y * u * (0.59 + 0.23 * ease(dt / 0.52));
                    if g.form == Form::Remount {
                        hoof(b, mid, Vec2::Y, u * 0.41, c, h);
                        b.star(mid, u * 0.32, GOLD, h, t * 5.);
                    } else {
                        // 双穗自下而上展开，金色谷粒与翠色叶片交错。
                        for side in [-1., 1.] {
                            let dir = vec2(0.67 * side, -0.74);
                            let stalk = |q: f32| {
                                mid + vec2(side * (0.29 + 0.36 * q - 0.18 * q * q), 0.94 - 1.15 * q)
                                    * u
                            };
                            b.fire(25, stalk, u * 0.018, c, h);
                            for j in 0..10 {
                                let r = (j as f32 + 1.) / 11.;
                                let base = stalk(r);
                                let d = if j % 2 == 0 {
                                    dir
                                } else {
                                    vec2(-0.26 * side, -0.96)
                                };
                                let at = |x: f32, y: f32| {
                                    base + (d * x + d.perp() * y) * u * ease((dt - 0.16 * r) / 0.14)
                                };
                                b.gem(
                                    [base, at(0.13, 0.05), at(0.25, 0.), at(0.14, -0.06)],
                                    if j > 3 { GOLD } else { c },
                                    h,
                                );
                            }
                        }
                    }
                    for i in 0..54 {
                        let f = (dt * 1.38 - noise(i) * 0.73).clamp(0., 1.);
                        let v = vec2(
                            (t * 3. + i as f32).cos() * 0.23 + noise(i + 19) * 1.1 - 0.55,
                            0.53 - f * 1.67,
                        );
                        b.spark(
                            p + v * u,
                            Vec2::Y * (-0.05 * u),
                            0.017 * u,
                            if i % 2 == 0 { c.2 } else { GOLD.1 },
                            h * (PI * f).sin(),
                        );
                    }
                }
            }
            _ => unreachable!(),
        }
        if !self.skill.friendly() && dt >= 0. {
            for h in self.targets.iter().filter(|h| h.landed) {
                self.shatter(b, g, h, dt);
                let flash = pulse(dt, -0.014, 0.027, 0.27);
                b.glint(h.pos, f.perp() * 0.74 * u, c.2, flash);
            }
        }
    }
}
