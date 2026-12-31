use super::*;
impl Cast<'_> {
    pub(super) fn element(&self, b: &mut Brush, s: Spell) {
        use Form::*;
        let c = self.skill.palette();
        let dt = self.age - self.skill.contact();
        let p = self.centre();
        let u = self.tile * (0.71 + s.power as f32 * 0.084 + if s.wide { 0.51 } else { 0. });
        let level = self.rank.min(4);
        let a = pulse(dt, -0.36, 0., 0.64);
        if a <= 0. {
            return;
        }
        let open = ease((dt + 0.22) / 0.42);
        let out = ease(dt / 0.54);
        let ground = p + Vec2::Y * self.tile * 0.36;
        let icon = match s.form {
            Rock => 33,
            Quake => 34,
            Blast => 35,
            Flame => 36,
            Wave | Whirlpool => 43, // 只取浪花，浪脊按施术方向逐段绘制。
            Restore => 43 + s.power as usize,
            Rally => 50 + s.power as usize,
            Fear => 53 + s.power as usize,
            Delusion => 56 + s.power as usize,
            _ => unreachable!("武将专属由独立时间轴绘制"),
        };
        // 群体版本先标示真正能命中的格子，再由中心分别传向各目标。
        if s.wide {
            for h in self.targets.iter().filter(|h| h.landed) {
                let axis = (h.pos - p).try_normalize().unwrap_or(Vec2::Y);
                let route = |q: f32| p.lerp(h.pos, q) + axis.perp() * u * (q * PI).sin() * 0.24;
                b.fire(
                    14,
                    |q| route(q * ease((dt + 0.22) / 0.22)),
                    u * 0.04,
                    c,
                    pulse(dt, -0.22, 0., 0.25),
                );
                let r = pulse(dt, -0.12, 0.055, 0.51);
                b.ring(
                    h.pos + Vec2::Y * self.tile * 0.32,
                    self.tile * (0.3 + 0.33 * out),
                    0.4,
                    c,
                    r,
                    dt * 3.,
                );
                if h.pos.distance(p) > 0.5 * self.tile {
                    b.bloom(h.pos, self.tile * 0.66, self.tile * 0.41, c.1, r * 0.38);
                }
            }
        }
        match s.form {
            Officer(_) | Flank | Roar | Command | Peerless | Sundering | Pincer | LetterArrow
            | TwinArrows | Remount | WhiteHorse | Granary => unreachable!("名将由专属时间轴绘制"),
            Dragon => unreachable!("火龙和大火龙沿各自的龙脊绘制"),
            Blast | Flame => {
                if s.form == Blast {
                    b.seal(
                        icon,
                        p - Vec2::Y * u * (1. - open),
                        u * (0.4 + open),
                        dt * 1.6,
                        a * (1. - out),
                    );
                    if dt >= 0. {
                        let r = u * (0.39 + ease(dt / 0.28));
                        b.ring(p, r, 0.91, c, a * (1. - out), dt * 2.);
                        for i in 0..14 {
                            let v = Vec2::from_angle(i as f32 * 2.4) * r * (0.67 + noise(i) * 0.41);
                            b.ray(p + v * 0.18, p + v, u * 0.09, c.2, a * (1. - out));
                        }
                    }
                } else {
                    let heat = pulse(dt, -0.19, 0.1, 0.68);
                    b.glow(p, u * 0.96, u * 0.93, c.0, heat * 0.68);
                    for i in 0..9 + s.power as u32 * 2 {
                        let seed = noise(i + 2);
                        let x = (noise(i + 17) - 0.5) * 1.63;
                        let height = (0.68 + seed * 0.96) * (1. - x.abs() * 0.57) * open;
                        let flame = |q: f32| {
                            let f = q * (0.83 + 0.17 * (dt * 20. + seed * 9.).sin());
                            let curl = (f * 7. - dt * 15. + seed * TAU).sin() * 0.16 * f;
                            ground
                                + vec2(x * (0.83 - 0.36 * f) + curl, -height * f - out * 0.46) * u
                        };
                        b.fire(13, flame, u * (0.078 + 0.12 * seed), c, heat * 0.82);
                    }
                }
                if s.form == Flame {
                    if level >= 1 {
                        // 地火分向两翼，内卷时带出一簇向上的焰羽。
                        for sign in [-1., 1.] {
                            for plume in 0..level {
                                let k = plume as f32 / level as f32;
                                let v = dt - 0.034 * plume as f32;
                                let opacity = pulse(v, -0.14, 0.11, 0.46);
                                let feather = |q: f32| {
                                    let s = q * ease((v + 0.14) / 0.23);
                                    let curl = 0.095 * (s * 9. - v * 18. + k * 2.).sin() * s;
                                    ground
                                        + vec2(
                                            sign * (0.17
                                                + s * (0.46 + 0.68 * k)
                                                + 0.29 * (PI * s).sin()
                                                + curl),
                                            -s * (1.64 - k * 0.76)
                                                - 0.39 * (PI * s * 1.61).sin()
                                                - 0.28 * out,
                                        ) * u
                                };
                                b.fire(
                                    20,
                                    feather,
                                    u * (0.11 - 0.05 * k),
                                    if plume % 2 == 0 { BLOOD } else { GOLD },
                                    opacity,
                                );
                                b.spark(
                                    feather(1.),
                                    feather(1.) - feather(0.91),
                                    u * 0.033,
                                    FLAME.2,
                                    opacity,
                                );
                            }
                        }
                    }
                    // 卷焰从地面内收后分叉，灰烬跟随上升热流。
                    for n in 0..19 + level as u32 * 9 {
                        let k = (dt * 1.8 + noise(n)).rem_euclid(1.);
                        let d = vec2(
                            (noise(n + 27) - 0.5) * (1.6 - k * 0.7)
                                + k * k * 0.43
                                + 0.09 * (dt * 13. + k * 8.).sin(),
                            -k * 1.77,
                        );
                        b.spark(
                            ground + d * u,
                            vec2(0., -0.18) * u,
                            0.024 * u,
                            c.2,
                            a * (k * PI).sin(),
                        );
                    }
                }
                b.glow(p, u * 0.66, u * 0.56, 0xffe24d, a * (1. - out) * 0.44);
            }
            Whirlpool | Wave => {
                let v = if s.form == Whirlpool { 1. } else { 0. };
                let swirl = |q: f32, offset: f32| {
                    let theta = q * (3.9 + v * 4.45) + offset + dt * (4. + v * 3.);
                    let radius = (0.34 + 0.67 * q) * (0.41 + open * 0.59);
                    let rise = (1. - v) * (q * PI).sin() * (0.65 + 0.23 * s.power as f32);
                    ground
                        + u * (Vec2::from_angle(theta) * vec2(1., 0.46) * radius
                            - Vec2::Y * (rise + v * 0.43 * q) * (1. - out))
                };
                b.glow(ground, u, u * 0.51, c.0, 0.67 * a);
                for i in 0..5 {
                    let trail = |q: f32| swirl(q, i as f32 * TAU / 5.);
                    b.fire(
                        33,
                        trail,
                        u * 0.079,
                        c,
                        a * if s.form == Whirlpool { 0.48 } else { 0.28 },
                    );
                    for j in 0..8 {
                        let k = (j as f32 * 0.125 + dt * 1.61).rem_euclid(1.);
                        let pt = trail(k) - Vec2::Y * u * 0.048;
                        b.glow(pt, u * 0.049, u * 0.035, 0xedffff, a * (k * PI).sin());
                    }
                }
                for n in 0..level {
                    let theta = n as f32 * TAU / level as f32 + dt * 2.6;
                    let p =
                        ground + Vec2::from_angle(theta) * vec2(1., 0.39) * u * (0.85 + 0.26 * out);
                    let q = p - Vec2::Y * u * (0.12 + 0.36 * out);
                    b.seal(
                        icon,
                        q,
                        u * (0.59 + 0.16 * open),
                        theta.cos() * 0.65,
                        a * 0.88,
                    );
                    b.glint(q, Vec2::from_angle(theta) * u * 0.28, c.2, a);
                }
                if s.form == Whirlpool {
                    let splash = ground + Vec2::from_angle(dt * 5.8) * vec2(0.55, 0.28) * u;
                    b.seal(icon, splash, u * 0.53, -dt * 5.8, a);
                } else {
                    self.breakers(b, ground, u, dt, s.power == 4);
                }
            }
            Rock | Quake => {
                // 山崩先折裂再下压，泥石流沿施法方向推进。
                let n = if s.form == Quake { 7 } else { 5 };
                for i in (0..n).rev() {
                    let seed = noise(i + 34);
                    let side = if i % 2 == 0 { 1. } else { -1. };
                    let lane = if i == 0 {
                        0.
                    } else {
                        side * (0.35 + seed * 0.52)
                    };
                    let time = dt - 0.027 * i as f32;
                    let k = ((time + 0.34 - lane.abs() * 0.08) / (0.34 - lane.abs() * 0.08))
                        .clamp(0., 1.);
                    let size = u * if i == 0 {
                        1.0 + 0.073 * level as f32
                    } else {
                        0.34 + 0.28 * seed
                    };
                    let rest = ground + u * vec2(lane, -0.11) - Vec2::Y * size * 0.22;
                    let travel = if s.form == Quake {
                        self.dir() * (k * 1.6 - 1.5 + out * 0.62) - Vec2::Y * (k * PI).sin() * 0.26
                    } else {
                        vec2(lane * 0.57, -1.98) * (1. - k * k) - Vec2::Y * (out * PI).sin() * 0.13
                    };
                    let at = rest + travel * u;
                    let opacity = a * (1. - ease(time / 0.41));
                    b.glow(
                        rest + Vec2::Y * size * 0.3,
                        size * 0.54,
                        size * 0.19,
                        0x190c10,
                        opacity * k,
                    );
                    if k < 1. {
                        b.ray(
                            at,
                            at + travel.normalize_or_zero() * size * 0.56,
                            u * 0.09,
                            c.1,
                            opacity * k,
                        );
                    }
                    if i == 0 && level > 0 {
                        // 悬岩周围的碎块沿椭圆旋转，落地后保留动量，沿裂缝迸出。
                        let shards = 2 + level * 2;
                        for j in 0..shards {
                            let phi = TAU * j as f32 / shards as f32 + k * 2.25;
                            let fall = ease(time / 0.4);
                            let ray = Vec2::from_angle(phi) * vec2(1., 0.47);
                            let p = at + ray * size * (0.54 + fall * 0.74)
                                - Vec2::Y * size * ((fall * PI).sin() * 0.49);
                            let w = size * (0.14 + noise(83 + j as u32) * 0.18);
                            b.fire(
                                9,
                                |x| p + Vec2::Y * w * (1. - x) * (-2.2 + fall),
                                w * 0.18,
                                GOLD,
                                opacity * k,
                            );
                            wake::stone(b, p, w * 0.54, phi + fall * 4.2, opacity);
                            b.glint(p + Vec2::X * w * 0.29, ray * w * 0.61, GOLD.2, opacity);
                        }
                        if level >= 3 && time >= 0. {
                            let bloom = pulse(time, 0., 0.126, 0.46);
                            for sign in [-1., 1.] {
                                let point = ground + Vec2::X * sign * size * 0.76
                                    - Vec2::Y * size * 0.21 * bloom;
                                wake::stone(b, point, size * 0.37 * bloom, sign * 0.31, bloom);
                                b.mist(point, Vec2::X * u * 0.72, 0.5, EARTH.1, bloom * 0.63);
                            }
                        }
                    }
                    let angle = side * (k - 1.) * 1.63 + out * lane;
                    // 接触帧以后主岩解体，不再让完整巨石悬在受击人的脸上。
                    let fracture = ease(time / 0.13);
                    wake::stone(b, at, size * 0.47 * (1. - fracture), angle, opacity);
                    if time >= 0. {
                        for n in 0..6 {
                            let dir = Vec2::from_angle(n as f32 * TAU / 6. + seed);
                            let q = ease(time / 0.41);
                            let pos = rest
                                + size
                                    * (dir * vec2(0.72, 0.36) * q
                                        - Vec2::Y * (q * PI).sin() * noise(n + 401) * 0.55);
                            wake::stone(b, pos, size * 0.13 * fracture, angle + q * 4., opacity);
                        }
                    }
                    if time >= 0. {
                        let f = ease(time / 0.38);
                        let r = size * (0.26 + f * 0.83);
                        b.ring(rest + Vec2::Y * size * 0.22, r, 0.44, c, opacity, dt);
                        for j in 0..5 {
                            let d = Vec2::from_angle(j as f32 * 2.4 + seed);
                            let pos = rest + (d * f - Vec2::Y * (f * PI).sin() * 0.55) * size;
                            b.spark(pos, d * size * 0.13, size * 0.046, c.1, opacity);
                        }
                    }
                }
                Emitter {
                    kind: Kind::Mist,
                    at: ground,
                    color: c,
                    axis: Vec2::ZERO,
                    tile: u,
                    seed: 574,
                    count: 14,
                    life: 0.73,
                }
                .draw(b, dt);
            }
            Restore | Rally => {
                let height = ease((dt + 0.36) / 0.91) * 1.37;
                for i in 0..2 + s.power {
                    let spiral = |q: f32| {
                        let angle = i as f32 * TAU / (2. + s.power as f32) + q * 4.27 + dt * 3.7;
                        ground
                            + u * (Vec2::from_angle(angle) * vec2(0.57, 0.22) * (0.68 + q * 0.36)
                                - Vec2::Y * q * height)
                    };
                    b.stroke(24, spiral, u * 0.069, c.1, a);
                    b.stroke(24, spiral, u * 0.019, c.2, a);
                    b.star(spiral(1.), u * 0.12, c, a, dt);
                }
                let rise = ease((dt + 0.31) / 0.84);
                let focus = p - Vec2::Y * u * (0.18 + rise * 0.81);
                let beat = if s.form == Rally {
                    (dt * 27.).cos() * 0.16
                } else {
                    0.
                };
                b.seal(
                    icon,
                    focus,
                    u * (0.86 + 0.29 * open + beat),
                    0.12 * (1. - rise),
                    a,
                );
                if s.form == Rally {
                    for n in 0..s.power {
                        let f = (dt + 0.22 - 0.085 * n as f32) / 0.51;
                        if (0.0..1.).contains(&f) {
                            b.ring(focus, u * (0.32 + 0.56 * f), 0.87, c, a * (1. - f), 0.);
                        }
                    }
                    for i in [-1., 1.] {
                        let line =
                            |q: f32| p + u * vec2(q * 0.52 * i, -0.18 + q * 0.34 - out * 0.8);
                        b.fire(9, line, u * 0.089, c, a);
                    }
                }
            }
            Delusion | Fear => {
                // 符纸自两侧翻卷，威压收束到脚下，混乱在头顶盘旋。
                let fear = s.form == Fear;
                let o = p + Vec2::Y
                    * u
                    * if fear {
                        -0.94 + 1.16 * open
                    } else {
                        -0.51 - out * 0.4
                    };
                let r = u * if fear {
                    0.98 - 0.53 * open
                } else {
                    0.48 + out * 0.21
                };
                b.glow(o, r, r * 0.62, c.0, a * 0.68);
                b.ring(o, r, 0.42, c, a, dt * 5.);
                let centre = if fear { o - Vec2::Y * u * 0.34 } else { o };
                b.seal(
                    icon,
                    centre,
                    u * (0.82 + 0.37 * open),
                    dt * if fear { 0.18 } else { -0.58 },
                    a,
                );
                let n = 3 + s.power;
                for i in 0..n {
                    let theta = i as f32 * TAU / n as f32 + dt * 4.8;
                    let q = o + Vec2::from_angle(theta) * vec2(1., 0.46) * r;
                    let tall = Vec2::from_angle(PI / 2. + theta.sin() * 0.48) * u * 0.205;
                    let wide = tall.perp() * 0.46 * theta.cos();
                    b.gem(
                        [
                            q - tall - wide,
                            q - tall + wide,
                            q + tall + wide,
                            q + tall - wide,
                        ],
                        c,
                        a,
                    );
                    b.ray(q - tall * 0.65, q + tall * 0.65, u * 0.023, c.2, a);
                    b.ray(q - wide, q + wide, u * 0.021, c.2, a);
                }
            }
        }
    }

    // 每道浪从低水线折起，浪唇顺着来向翻卷，再压回地面。泡沫只沿浪尖生长。
    fn breakers(&self, b: &mut Brush, ground: Vec2, u: f32, dt: f32, tsunami: bool) {
        let axis = self.dir();
        let sign = if axis.x < 0. { -1. } else { 1. };
        let waves: &[f32] = if tsunami { &[0.68, 1., 0.49] } else { &[0.78] };
        for (i, &size) in waves.iter().enumerate() {
            let t = dt - i as f32 * 0.087;
            let a = pulse(t, -0.24, 0.054, 0.48);
            if a < 0.005 {
                continue;
            }
            let base = ground
                + u * (axis * (ease((t + 0.3) / 0.71) - 0.38) + vec2(0., (i as f32 - 1.) * 0.16));
            let rise = pulse(t, -0.31, 0.036, 0.46);
            let scale = vec2(sign, -rise * if tsunami { 1.28 } else { 0.86 }) * u * size;
            let crest = |v: f32| {
                let q = (v / 0.65).min(1.);
                let l = 1. - q;
                let curl = (v - 0.65).max(0.) / 0.35;
                let theta = 0.5 * PI - curl * (2.7 + 1.34 * ease((t + 0.06) / 0.32));
                // The cubic joins the curling lip along a horizontal tangent.
                let arc = vec2(-1., 0.) * (l * l * l)
                    + vec2(-0.19, 0.09) * (3. * l * l * q)
                    + vec2(-0.42, 1.16) * (3. * l * q * q)
                    + vec2(0.29, 1.16) * (q * q * q)
                    + Vec2::from_angle(theta) * (0.38 - 0.21 * curl)
                    - vec2(0., 0.38);
                base + scale * arc
            };
            let edge = if tsunami { 0x34bdec } else { 0x43b8ad };
            b.stroke(36, crest, u * size * 0.36, 0x062346, a * 0.74);
            b.stroke(36, crest, u * size * 0.19, edge, a * 0.78);
            for k in 0..4 {
                let ridge = |q: f32| {
                    let v = q * (0.99 - k as f32 * 0.058);
                    let bend = (q * 18. - t * 11. + k as f32).sin() * 0.031;
                    crest(v) + scale * vec2(0.4, -1.) * ((0.109 * k as f32 + bend) * (q * PI).sin())
                };
                b.stroke(29, ridge, u * size * 0.034, edge, a * 0.88);
                b.stroke(29, ridge, u * size * 0.012, 0xdbffff, a * 0.82);
            }
            for j in 0..25 {
                let q = 0.36 + 0.61 * (noise(j + 4) + t * 0.81).rem_euclid(1.);
                let head = crest(q);
                let spray = (crest(q + 0.02) - head).normalize_or_zero();
                let lift = (noise(j + 18) * 0.16 + t * 0.05) * (PI * q).sin();
                let at = head - Vec2::Y * u * size * lift;
                b.spark(at, spray * u * size * 0.092, u * size * 0.021, 0xcdfaff, a);
                b.mist(at, spray * u * size * 0.14, 0.73, 0x80e9ff, a * 0.47);
            }
        }
    }
}
