//! 陆逊 · 火烧连营。五路火种落进中军帐，左右两营先后失火。
//! 帐篷、营旗和烟柱均在人物后面。燃烧次序不改变九宫格的受击时钟。
use super::*;

impl Cast<'_> {
    pub(super) fn campfire(&self, b: &mut Brush, ground: bool) {
        let Some(g) = self.skill.general() else {
            return;
        };
        let dt = self.age - g.impact;
        let count = self.targets.iter().filter(|h| h.landed).count();
        if count == 0 || dt < -0.55 || self.age >= g.life {
            return;
        }
        let wind = if self.to.x < self.from.x { -1. } else { 1. };
        let u = self.tile;
        if !ground {
            for h in self.targets.iter().filter(|h| h.landed) {
                let age = self.age - g.arrival(h.pos.distance(self.to) / u);
                if !(0.0..0.64).contains(&age) {
                    continue;
                }
                // 火从鞋边反卷，两侧各亮一次，中央给人物、兵力和士气数字留空。
                let foot = h.pos + Vec2::Y * u * 0.38;
                let hit = pulse(age, 0., 0.045, 0.34);
                b.bloom(foot, u * 0.81, u * 0.25, 0xff5010, hit * 0.79);
                for side in [-1., 1.] {
                    let arc = |q: f32| {
                        let k = q * ease(age / 0.13);
                        let x = side
                            * (0.51 * (k * 2.2).sin() + 0.074 * (k * 9. - age * 23.).sin() * k);
                        foot + u * vec2(x, -0.47 * k * k + 0.062 * (k * PI).sin())
                    };
                    b.stroke(15, arc, u * 0.078, BLOOD.1, hit);
                    b.stroke(15, arc, u * 0.017, BLOOD.2, hit);
                    b.glint(arc(0.79), vec2(side, -0.5) * u * 0.19, BLOOD.2, hit);
                }
                let heat = pulse(age, 0., 0.23, 0.64);
                for i in 0..per_target(count).min(12) {
                    let seed = h.id * 137 + i as u32 * 9;
                    let t = (age * 1.82 + noise(seed)).fract();
                    let x = (if i % 2 == 0 { -1. } else { 1. }) * (0.32 + noise(seed + 4) * 0.26);
                    let pos = foot
                        + u * vec2(
                            x + 0.085 * (t * 8. + seed as f32).sin(),
                            -t * (0.47 + noise(seed + 1) * 0.58),
                        );
                    b.spark(
                        pos,
                        vec2(wind * 0.026, -0.093) * u,
                        u * 0.011,
                        0xffb743,
                        heat * (t * PI).sin(),
                    );
                }
            }
            return;
        }

        // 与 campfire.py 的五组发射器一致。按远近绘制，火星按中军到外营的顺序传递。
        let Form::Officer(index) = g.form else { return };
        let unit = u * (0.87 + 0.25 * noise(index as u32 * 73) + self.rank.min(4) as f32 * 0.037);
        let field = pulse(dt, -0.55, -0.055, 0.95);
        b.glow(
            self.to + Vec2::Y * unit * 0.13,
            unit * 2.4,
            unit * 1.02,
            0x180a1c,
            field * 0.86,
        );
        for (i, (x, y, delay, size)) in [
            (-1.70, -0.13, 13., 0.74),
            (1.70, -0.10, 17., 0.75),
            (-0.95, 0.17, 5., 1.03),
            (0.95, 0.21, 9., 1.01),
            (0., 0.47, 0., 1.22),
        ]
        .into_iter()
        .enumerate()
        {
            let at = self.to + vec2(x * wind, y) * unit;
            let age = dt - delay / 60.;
            let rise = ease((dt + 0.54 - delay * 0.008) / 0.29);
            let fade = 1. - ease((age - 0.19) / 0.47);
            if rise * fade < 0.005 {
                continue;
            }
            let seed = i as u32 * 57 + 12;
            let collapse = ease((age - 0.19) / 0.41);
            let lean = 0.025 * (age * 6. + seed as f32).sin() + collapse * 0.27;
            Camp {
                foot: at,
                wind,
                unit: unit * size,
                age,
                forward: x < 0.,
                up: vec2(wind * lean, -(0.43 + 0.57 * rise) * (1. - collapse * 0.63)),
                alpha: rise * fade,
                seed,
            }
            .draw(b);
        }

        // 金红色的火蛇贴地追向侧营。只在经过的营帐上留下余火。
        for side in [-1., 1.] {
            let t = dt - if side > 0. { 0.056 } else { 0. };
            let a = pulse(t, 0., 0.16, 0.54);
            if a <= 0. {
                continue;
            }
            let path = |q: f32| {
                let v = ((t - (1. - q) * 0.16) / 0.27).clamp(0., 1.);
                self.to
                    + unit
                        * vec2(
                            wind * side * v * 1.98,
                            0.46 - 0.55 * v + 0.19 * (v * PI).sin() + 0.057 * (v * 13.).sin(),
                        )
            };
            b.stroke(24, path, 0.095 * unit, 0xb9210d, a);
            b.stroke(24, path, 0.028 * unit, 0xff9d29, a);
            b.stroke(24, path, 0.008 * unit, 0xffebae, a);
            b.glint(path(1.), vec2(side * wind, -0.2) * unit * 0.28, 0xffc748, a);
        }
    }
}

struct Camp {
    foot: Vec2,
    wind: f32,
    unit: f32,
    age: f32,
    forward: bool,
    up: Vec2,
    alpha: f32,
    seed: u32,
}

impl Camp {
    // 风始终沿火势吹。失火后帐脊向下风处陷落，火苗延续上升惯性。
    fn pos(&self, x: f32, height: f32) -> Vec2 {
        self.foot + self.unit * (Vec2::X * self.wind * x + self.up * height)
    }

    fn draw(&self, b: &mut Brush) {
        let (u, a, t) = (self.unit, self.alpha, self.age);
        let heat = pulse(t, 0., 0.14, 0.49);
        let span = 0.67 + 0.076 * noise(self.seed + 8);
        let apex = 1.02 + 0.094 * noise(self.seed);
        let base = self.pos(0., 0.);
        b.glow(base, u * 0.83, u * 0.26, 0x240917, 0.94 * a);
        b.bloom(base, u * 0.92, u * 0.58, 0xe8440a, a * (0.31 + 0.6 * heat));
        // 帐门在帘幕后发光，门缝从下往上烧穿。
        let lamp = self.pos(0., 0.21);
        b.glow(lamp, u * 0.39, u * 0.45, 0xfd5d0d, a * (0.61 + 0.31 * heat));
        b.bloom(lamp, u * 0.31, u * 0.58, 0xffb021, a * (0.36 + 0.61 * heat));
        self.standard(b, apex);
        for side in [-1., 1.] {
            let bend = side * span;
            let sag = (self.age * 12. + side + self.seed as f32).sin() * 0.024;
            let ridge = |v: f32| {
                let h = apex * (1. - v) + 0.478 * v - (0.147 + sag) * (PI * v).sin();
                self.pos(bend * v, h)
            };
            let eave = |v: f32| {
                self.pos(
                    bend * v,
                    0.443 + 0.035 * v - (0.047 + sag * 0.42) * (PI * v).sin(),
                )
            };
            let skirt = |v: f32| {
                self.pos(
                    bend * (0.31 + v * 0.61),
                    0.011 + 0.016 * v + 0.056 * (v * PI).sin(),
                )
            };
            let curtain = |v: f32| {
                self.pos(
                    side * (0.037 + 0.18 * v * v + 0.056 * (v * PI).sin()),
                    0.443 - 0.432 * v,
                )
            };
            let roof = |v: f32, q: f32| eave(v).lerp(ridge(v), q);
            // 帐布用多段渐变表现下垂褶皱，外缘和幕帘各有自己的弧线。
            for i in 0..18 {
                let x = i as f32 / 18.;
                let y = (i + 1) as f32 / 18.;
                let fold = |v: f32| a * (0.84 + 0.12 * (v * 24. + sag * 7.).cos());
                let opacity = [fold(x), fold(y), fold(y), fold(x)];
                b.facet(
                    [ridge(x), ridge(y), eave(y), eave(x)],
                    [0xab3015, 0xab3015, 0x5e1018, 0x5e1018],
                    opacity,
                );
                b.facet(
                    [
                        eave(x * 0.79 + 0.059),
                        eave(y * 0.79 + 0.059),
                        skirt(y),
                        skirt(x),
                    ],
                    [0x320b16, 0x320b16, 0x841d18, 0x841d18],
                    opacity,
                );
            }
            // 帐脊弧线、压布绳、帐门描金。各段粗细差异在战场尺寸下仍可辨认。
            b.stroke(20, ridge, u * 0.049, 0xe8370d, a);
            b.stroke(20, ridge, u * 0.017, 0xffcf74, a);
            b.stroke(16, eave, u * 0.037, 0xd43c0c, a);
            b.stroke(16, eave, u * 0.012, 0xffda8d, a);
            b.stroke(12, skirt, u * 0.017, 0xff9b36, a * 0.87);
            b.stroke(15, curtain, u * 0.038, 0xe74a14, a);
            b.stroke(15, curtain, u * 0.012, 0xffe4a0, a);
            let guy = |v: f32| {
                ridge(0.96).lerp(self.pos(bend * 1.24, -0.048), v)
                    + Vec2::Y * u * (PI * v).sin() * 0.039
            };
            b.stroke(9, guy, u * 0.012, 0xffb049, a * 0.81);
            for j in 1..=2 {
                let line = |v: f32| roof((0.21 * j as f32) * (1. - v), v);
                b.stroke(14, line, 0.013 * u, 0xffad45, a * 0.83);
            }
            // 火从内侧帘脚传过檐口，再沿金线爬上帐顶。亮边随火头远去而熄灭。
            let inner = self.forward == (side > 0.);
            let local = t - if inner { 0. } else { 0.037 };
            let burn = pulse(local, 0., 0.12, 0.49);
            if burn <= 0. {
                continue;
            }
            let flame = |v: f32| {
                let k = (local * 5.4 - (1. - v) * 0.67).clamp(0., 1.);
                if k < 0.34 {
                    eave(k / 0.34)
                } else {
                    ridge(1. - (k - 0.34) / 0.66)
                }
            };
            b.stroke(22, flame, u * 0.093, BLOOD.1, burn);
            b.stroke(22, flame, u * 0.042, 0xff9a13, burn);
            b.stroke(22, flame, u * 0.015, 0xfff6b5, burn);
            b.glint(
                flame(1.),
                vec2(self.wind, -0.41) * u * 0.163,
                0xffb74d,
                burn,
            );
            for j in 0..6 {
                let id = self.seed + j * 19 + if side > 0. { 7 } else { 0 };
                let x = (j as f32 + noise(id) * 0.65) / 6.;
                let time = local - 0.065 - (1. - x) * 0.126;
                let a = pulse(time, 0., 0.074, 0.43);
                if a <= 0. {
                    continue;
                }
                let root = ridge(x);
                let y = (0.31 + noise(id + 5) * 0.62) * ease(time / 0.17);
                let phase = noise(id + 13) * TAU;
                let tongue = |q: f32| {
                    let v = q + (1. - q) * ease((time - 0.147) / 0.25) * 0.65;
                    let curl = (v * 7.1 + phase - 19. * time).sin() * 0.11 * v;
                    let tip = (v * 13. + phase - time * 26.).cos() * v * 0.042;
                    root + u * vec2(self.wind * (0.24 * v * v + curl + tip), -y * v)
                };
                b.stroke(15, tongue, u * 0.094, 0xe3260a, a);
                b.stroke(15, tongue, u * 0.041, 0xff8908, a);
                b.stroke(15, |q| tongue(q * 0.74), u * 0.014, 0xffed8f, a);
                b.spark(tongue(1.), tongue(1.) - tongue(0.89), u * 0.01, BLOOD.2, a);
            }
        }
    }

    fn standard(&self, b: &mut Brush, h: f32) {
        let (u, a, t) = (self.unit, self.alpha, self.age);
        let height = h + 0.39;
        let top = self.pos(0., height);
        b.ray(self.pos(0., h - 0.07), top, 0.019 * u, 0xffb846, a);
        b.glint(top, Vec2::Y * u * 0.102, 0xffdd88, a);
        let burn = ease((t - 0.156) / 0.263);
        let line = |q: f32, f: f32| {
            let x = q * (1. - burn * 0.95);
            let ripple = (x * 8. - t * 13. + self.seed as f32).sin() * 0.072 * x;
            let notch = 0.11 * q.powi(4) * (1. - (f * 2. - 1.).abs());
            self.pos(
                x * 0.53 - notch * (1. - burn),
                height - 0.044 + ripple - f * 0.181,
            )
        };
        for j in 0..16 {
            let v = j as f32 / 16.;
            let w = (j + 1) as f32 / 16.;
            b.facet(
                [line(v, 0.), line(w, 0.), line(w, 0.5), line(v, 0.5)],
                [0xf34b15, 0xf34b15, 0xa91013, 0xa91013],
                [a; 4],
            );
            b.facet(
                [line(v, 0.5), line(w, 0.5), line(w, 1.), line(v, 1.)],
                [0xa91013, 0xa91013, 0x550b1b, 0x550b1b],
                [a; 4],
            );
        }
        b.stroke(16, |v| line(v, 0.), u * 0.016, 0xffdf91, a);
        b.stroke(16, |v| line(v, 1.), u * 0.011, 0xffb238, a);
        b.glint(
            line(1., 0.5),
            vec2(0.10, -0.16) * u,
            0xffbd37,
            a * (burn * PI).sin(),
        );
    }
}
