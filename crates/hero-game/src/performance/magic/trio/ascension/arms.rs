use super::*;

impl Way {
    pub(super) fn guan(self, c: &Cast, b: &mut Brush, ground: bool, trail: Option<Trail>) {
        let (u, t) = (c.tile, c.age);
        let g = c.skill.general().expect("断岳时钟");
        let dt = t - g.impact;
        let sign = if c.to.x < c.from.x { -1. } else { 1. };
        let ink = self.ink();
        let foot = c.to + Vec2::Y * u * 0.37;
        if self == Dragon {
            // 青龙战神。龙头沿断岳的刀锋俯冲，刃口和龙吻在命中帧相接。
            if ground {
                c.sundering_faults(b, g);
                let a = pulse(dt, -0.45, -0.16, 0.19);
                if a > 0. {
                    let q = ease((dt + 0.4) / 0.61);
                    // 龙尾沿斜弧的下沿摆动，龙吻与刃尖同时入阵。
                    let angle = sign * (-0.38 + 0.54 * q);
                    let progress = ease((dt + 0.33) / 0.33);
                    let head = c.to
                        + vec2(
                            -sign * (1.96 - 1.96 * progress),
                            -0.93 * (1. - progress) + 0.31 * ease(dt / 0.13),
                        ) * u;
                    let pixel = u * (0.0074 + 0.0029 * (q * PI).sin());
                    let center =
                        head - Vec2::from_angle(angle).rotate(vec2(sign * 85., 17.)) * pixel;
                    b.bloom(head, u * 1.43, u * 0.81, ink.1, a * 0.79);
                    b.beast(center, vec2(448., 352.) * pixel, q, angle, sign < 0., a);
                }
                let k = ease(dt / 0.42);
                let flare = pulse(dt, -0.055, 0.081, 0.53);
                orbit(b, foot, u * (0.32 + 1.77 * k), 0.37, t * 3., GOLD, flare);
                for dir in [-1., 1.] {
                    // 落刃的火势沿两翼回卷。龙影抬头离开阵心，给四邻的飘字留出空间。
                    let spread = ease(dt / 0.29);
                    let rise = ease((dt - 0.04) / 0.41);
                    let fire = pulse(dt, 0., g.spread + 0.076, 0.54);
                    if fire > 0.005 {
                        let sky =
                            foot + vec2(dir * (0.38 + 1.39 * spread), -0.24 - rise * 1.33) * u;
                        let yaw = -dir * (0.52 + 0.56 * rise);
                        let width = u * (1.43 + 1.13 * spread);
                        b.bloom(sky, u * 0.97, u * 0.88, ink.1, 0.52 * fire);
                        b.beast(
                            sky,
                            vec2(1., 352. / 448.) * width,
                            0.09 + 0.84 * dt / 0.54,
                            yaw,
                            dir < 0.,
                            fire,
                        );
                    }
                    let v = vec2(dir, -0.32) * u;
                    b.fire(
                        23,
                        |s| {
                            foot + v * s * (0.55 + k * 1.69)
                                - Vec2::Y * u * (s * PI).sin() * k * 0.51
                        },
                        0.116 * u,
                        ink,
                        flare,
                    );
                }
            } else {
                c.sundering_foreground(b, trail, g);
                for h in c.targets.iter().filter(|h| h.landed) {
                    let d = h.pos - c.to;
                    let age = t - g.arrival(d.length() / u);
                    let a = pulse(age, 0., 0.065, 0.51);
                    if a <= 0. {
                        continue;
                    }
                    let dir = if d.length() < u * 0.45 {
                        Vec2::NEG_Y
                    } else {
                        d.normalize()
                    };
                    let tip = h.pos + dir * u * (0.22 + ease(age / 0.25) * 0.49);
                    for s in [-1., 1.] {
                        let bend = dir.perp() * s * u * 0.17;
                        b.fire(
                            19,
                            |q| h.pos.lerp(tip + bend * 0.72, q) + bend * (q * PI).sin(),
                            u * 0.064,
                            ink,
                            a,
                        );
                    }
                    b.glint(tip, dir * u * 0.39, GOLD.2, a);
                    scatter(b, h.pos, dir * 0.4, u, age, ink, 17 * (h.id % 257), 28);
                }
            }
            return;
        }

        // 神武都督。双龙令在阵心张开，令剑逐格落下，随后碎成金箔。
        if ground {
            let open = ease((dt + 0.4) / 0.28);
            let a = open * (1. - ease((dt - 0.1) / 0.48));
            let seal = c.to - Vec2::Y * u * (0.33 + 0.19 * open);
            b.bloom(seal, u * 2.26, u * 1.77, ink.1, 0.59 * a);
            orbit(b, seal, u * 1.19 * open, 1., -t * 1.6, ink, a);
            b.emblem(
                2,
                seal,
                u * 2.18 * open,
                0.36 * (1. - open) - dt * 0.16,
                false,
                0.8 * a,
            );
            orbit(b, foot, (0.67 + 0.87 * open) * u, 0.35, t * 2.6, GOLD, a);
            for h in c.targets.iter().filter(|h| h.landed) {
                let axis = h.pos - c.to;
                let age = t - g.arrival(axis.length() / u);
                let f = pulse(age, -0.058, 0.04, 0.49);
                let at = foot + axis;
                let k = ease(dt / g.spread);
                b.fire(12, |x| foot + axis * (k * x), 0.066 * u, ink, a);
                b.ring(
                    at,
                    u * (0.11 + 0.53 * ease((age + 0.05) / 0.24)),
                    0.48,
                    GOLD,
                    f,
                    t,
                );
                b.mist(at, Vec2::X * u * 0.98, 0.32, ink.1, f);
            }
        } else {
            let start = trail.map_or(c.from, |v| if t < g.release { v.at(1.) } else { v.1 });
            let path = |q: f32| start.lerp(c.to, q) + vec2(0.29 * sign, -0.46) * u * (q * PI).sin();
            let swing = pulse(dt, -0.25, -0.03, 0.19);
            let far = ease((dt + 0.24) / 0.24);
            let near = ease(dt / 0.21);
            b.fire(32, |q| path(near + q * (far - near)), u * 0.132, ink, swing);
            for h in c.targets.iter().filter(|h| h.landed) {
                let d = (h.pos - c.to) / u;
                let center = d.length() < 0.48;
                let age = t - g.arrival(d.length());
                let a = pulse(age, -0.23, -0.035, 0.43);
                if a < 0.003 {
                    continue;
                }
                let drop = 1. - ease((age + 0.19) / 0.19);
                let axis = vec2(d.x * 0.42, 1.).normalize();
                let p = h.pos + axis * u * (0.24 - 1.39 * drop + 0.14 * ease(age / 0.12));
                let length = if center { 1.84 } else { 1.05 };
                let hilt = p - axis * u * length;
                b.mist(p.lerp(hilt, 0.46), axis * u * length, 0.23, ink.1, a * 0.77);
                blade(b, p, axis * u * length, ink, a);
                let flash = pulse(age, -0.017, 0.035, 0.26);
                b.star(p, 0.51 * u, GOLD, flash, t * 2.);
                scatter(
                    b,
                    p,
                    Vec2::NEG_Y * 0.65,
                    u * 0.81,
                    age,
                    ink,
                    71 * (h.id % 257),
                    44,
                );
            }
        }
    }

    pub(super) fn zhang(self, c: &Cast, b: &mut Brush, ground: bool, hand: Vec2) {
        let u = c.tile;
        let dt = c.age - c.skill.contact();
        let d = c.dir();
        let n = d.perp();
        let ink = self.ink();
        let q = ease((dt + 0.23) / 0.23);
        let fly = pulse(dt, -0.29, -0.026, 0.345);
        let flash = pulse(dt, -0.014, 0.034, 0.25);
        let k = ease(dt / 0.32);
        let center = c.to;
        if ground {
            if self == Tiger {
                // 万人之敌。踏火猛虎从张飞背后腾起，扑到目标后随三道爪痕散开。
                let head = c.from.lerp(center, q * 0.63)
                    + vec2(-d.x * (1. - q) * 0.64, -0.68 - 0.27 * (q * PI).sin()) * u
                    + d * u * 0.36 * k;
                let size = u * (1.1 + 1.13 * q + 0.26 * k);
                b.bloom(head, size * 0.96, size * 0.76, ink.1, fly * 0.73);
                // 以虎肩为起点，细焰沿鬃毛方向剥离，尾部逐渐碎开。
                for i in 0..15 {
                    let f = noise(i + 89) * 2. - 1.;
                    let len = 0.57 + noise(i + 230) * 0.73;
                    let wave = dt * 14. + f * 4.;
                    let path = |x: f32| {
                        head - vec2(d.x, -0.11) * size * (0.24 + len * x)
                            + n * u
                                * (0.69 * f
                                    + 0.29 * x * (wave + x * 4.6).sin()
                                    + 0.11 * (3. * wave + x * 11.).sin() * x)
                    };
                    let heat = if i % 3 == 1 { GOLD } else { BLOOD };
                    b.fire(26, path, u * (0.026 + 0.066 * noise(i)), heat, 0.69 * fly);
                    for j in 0..6 {
                        let x = (noise(i * 6 + j) + c.age * 2.1).fract();
                        b.spark(
                            path(x),
                            -d * u * 0.095,
                            u * (0.006 + 0.014 * noise(i + 443)),
                            heat.2,
                            fly * (x * PI).sin(),
                        );
                    }
                }
                b.directed_seal(22, head, size, d.x * (q * 0.21 - 0.16), d.x < 0., fly);
            } else {
                // 燕云铁壁。盾面立于身后，六道寒芒从盾缘向同一矛尖并拢。
                let p = c.from - d * 0.56 * u - Vec2::Y * 0.26 * u;
                let size = u * (1.02 + 0.9 * ease((dt + 0.32) / 0.24));
                b.bloom(p, size, size, ink.1, fly * 0.72);
                orbit(b, p, size * 0.57, 1., dt * 3., ink, fly);
                b.seal(31, p, size, -0.12 * d.x, fly);
                for i in [-3, -2, -1, 1, 2, 3] {
                    let x = i as f32 / 3.;
                    let base = p + n * x * size * 0.57 + d * u * (0.55 - 0.44 * x.abs());
                    let v = (center - base).normalize_or_zero();
                    let tip = base.lerp(center, ease((dt + 0.21) / 0.21)) + v * u * 0.74 * k;
                    let tail = base.lerp(tip, ease(dt / 0.31));
                    b.fire(
                        16,
                        |s| tail.lerp(tip, s) + n * u * 0.11 * x * (s * PI).sin(),
                        0.043 * u,
                        ink,
                        fly * 0.81,
                    );
                    blade(b, tip, v * u * 0.61, ink, fly * (0.87 - 0.64 * q));
                }
            }
            let foot = center + Vec2::Y * u * 0.38;
            b.mist(foot, Vec2::X * u * 1.75, 0.41, ink.1, fly);
            b.ring(
                foot,
                u * (0.12 + 1.52 * k),
                0.31,
                ink,
                pulse(dt, 0., 0.08, 0.39),
                dt * 3.,
            );
            return;
        }
        let tip = hand.lerp(center, q) + d * u * k * 0.65;
        let base = (hand - d * u * 0.72).lerp(tip, k);
        b.fire(16, |s| base.lerp(tip, s), u * 0.123, ink, fly);
        blade(b, tip + d * u * 0.1, d * u * 0.91, ink, fly);
        b.bloom(center, 1.02 * u, 0.59 * u, ink.1, flash);
        b.glint(center, d * u * 1.35, ink.2, flash * 0.75);
        let burst = pulse(dt, -0.07, 0.035, 0.41);
        if self == Tiger {
            for i in [-1., 0., 1.] {
                let sweep = ease((dt + 0.07) / 0.18);
                let tail = ease((dt - 0.03) / 0.32);
                let cut = |x: f32| {
                    let s = tail + (sweep - tail) * x - 0.43;
                    center
                        + d * u * (1.48 * s + 0.27 * i - 1.29 * s * s)
                        + n * u * (s * 1.81 - 0.081 * i)
                };
                b.paint_ink(|w| {
                    w.ribbon(dt + 0.26, 0.85, 0.83 * burst, |q| {
                        (cut(q), (d - n * 0.37) * u * 0.153 * (q * PI).sin())
                    })
                });
                b.fire(28, cut, u * 0.105, BLOOD, burst);
                b.stroke(28, |x| cut(x) - d * u * 0.089, 0.023 * u, GOLD.2, burst);
                b.spark(cut(1.), (n + d) * 0.15 * u, 0.038 * u, GOLD.2, burst);
            }
        } else {
            // 盾击的环面垂直于突刺方向，碎电沿两边的外沿爬行。
            let p = center + d * u * (0.09 + 0.36 * k);
            let r = u * (0.42 + k * 0.83);
            let rim = |s: f32| p + (n * s.sin() + d * 0.31 * s.cos()) * r;
            for i in 0..6 {
                let start = i as f32 * TAU / 6. + dt * 3.;
                let ar = |x: f32| rim(start + x * 1.04);
                b.fire(11, ar, u * 0.046, ink, burst);
                let lightning = |x: f32| {
                    let edge = ar(x) - p;
                    p + edge * (1. + 0.22 * (x * 19. + start * 8. + dt * 29.).sin())
                };
                b.fire(16, lightning, u * 0.021, ink, burst);
                b.glint(ar(0.), d * u * 0.22, ink.2, burst);
            }
        }
        scatter(b, center, d * 0.68, u * 1.28, dt, ink, 257, 97);
    }
}

// 令剑和影矛共用开刃几何。矢量从剑首指向尖端，剑脊与两侧刃面分别着色。
fn blade(b: &mut Brush, tip: Vec2, v: Vec2, ink: Palette, a: f32) {
    if a < 0.005 {
        return;
    }
    let n = v.perp();
    let point = |x: f32, y: f32| tip - v * x + n * y;
    let r = v.length();
    let grip = point(0.72, 0.);
    b.ray(tip, point(1., 0.), r * 0.145, ink.1, 0.51 * a);
    for s in [-1., 1.] {
        let edge = point(0.19, s * 0.052);
        let end = point(0.72, s * 0.067);
        b.facet([tip, edge, end, grip], [ink.2, ink.1, ink.0, ink.2], [a; 4]);
        b.ray(edge, end, r * 0.017, ink.2, a);
        b.ray(tip, edge, r * 0.018, GOLD.2, a);
        b.gem(
            [
                grip,
                point(0.735, s * 0.12),
                point(0.656, s * 0.195),
                point(0.81, s * 0.09),
            ],
            GOLD,
            a,
        );
        b.ray(grip, point(0.32, s * 0.026), r * 0.012, GOLD.1, a);
    }
    b.ray(tip, grip, r * 0.019, ink.2, a);
    b.ray(grip, point(1., 0.), r * 0.026, GOLD.1, a);
    b.gem(
        [
            point(0.63, 0.),
            point(0.76, 0.045),
            point(0.84, 0.),
            point(0.76, -0.045),
        ],
        GOLD,
        a,
    );
    b.glint(grip, n * 0.29, GOLD.2, a);
    b.spark(point(1., 0.), Vec2::ZERO, r * 0.03, ink.2, a);
}
