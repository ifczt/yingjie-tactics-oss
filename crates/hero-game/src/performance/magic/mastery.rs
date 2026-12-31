//! 军阶只决定笔触、粒子与纹样。使用原招的释放、逐人命中及退场时刻。
use super::*;

impl Cast<'_> {
    // 整队只有一圈阵纹。外圈由玉片、回纹与逆向转动的金线组成，藏在人物脚下。
    pub(super) fn insignia(&self, b: &mut Brush) {
        let r = self.rank.min(4);
        let t = self.age;
        let release = self.skill.launch();
        let a = pulse(t, 0., release * 0.86, release + 0.31);
        if r == 0 || a < 0.005 {
            return;
        }
        let (u, c) = (self.tile, self.skill.palette());
        let o = self.from + Vec2::Y * u * 0.39;
        let turn = t * if self.skill.friendly() { 1.7 } else { -2.3 };
        let radius = u * (0.58 + 0.075 * r as f32 + 0.21 * ease((t - release) / 0.31));
        let unit = |phi| Vec2::from_angle(phi) * vec2(1., 0.43);
        let segments = 4 + 2 * r;
        for i in 0..segments {
            let phase = turn + TAU * i as f32 / segments as f32;
            let d = unit(phase);
            let n = unit(phase + PI * 0.5);
            let p = o + d * radius;
            let accent = if i % 2 == 0 { c } else { GOLD };
            b.gem(
                [
                    p + d * u * 0.092,
                    p + n * u * 0.045,
                    p - d * u * 0.103,
                    p - n * u * 0.045,
                ],
                accent,
                a,
            );
            b.spark(p, n * u * 0.039, u * 0.014, accent.2, a);
            if r >= 2 {
                let arc =
                    |x: f32| o + unit(phase + (0.09 + 0.82 * x) * TAU / segments as f32) * radius;
                b.stroke(9, arc, u * 0.022, c.1, a);
                b.stroke(9, arc, u * 0.008, accent.2, a);
            }
            if r >= 3 {
                let angle = phase - turn * 1.61;
                let d = unit(angle);
                let n = unit(angle + PI * 0.5);
                let base = o + d * (radius + u * 0.13);
                let corner = |x: f32, y: f32| base + (n * x + d * y) * u;
                for sign in [-1., 1.] {
                    let mut last = base;
                    for (x, y) in [
                        (0.077, 0.),
                        (0.077, 0.09),
                        (0.18, 0.09),
                        (0.18, 0.03),
                        (0.13, 0.03),
                    ] {
                        let next = corner(x * sign, y);
                        b.ray(last, next, u * 0.012, GOLD.2, a * 0.91);
                        last = next;
                    }
                }
                if r == 4 && i % 2 == 0 {
                    b.glint(base, n * u * 0.22, c.2, a);
                    b.mist(base - d * u * 0.18, n * u * 0.43, 0.51, c.1, a * 0.42);
                }
            }
        }
    }

    // 星屑沿收拢的双螺旋钻入武器。释放后沿外缘散开，留出正中的脸和伤害数字。
    pub(super) fn flourish(&self, b: &mut Brush, trail: Option<Trail>) {
        let r = self.rank.min(4);
        let (t, u, c, release) = (
            self.age,
            self.tile,
            self.skill.palette(),
            self.skill.launch(),
        );
        let tip = trail.map_or(self.from + vec2(self.dir().x * 0.23, -0.27) * u, |e| {
            e.at(1.)
        });
        let wind = pulse(t, 0., release * 0.85, release + 0.11);
        let kind = self.skill.debris();
        let seed = match self.skill {
            Skill::Spell(Spell {
                form: Form::Officer(i),
                ..
            }) => i as u32 * 101,
            Skill::Spell(s) => s.power as u32 * 67 + u32::from(s.wide) * 97,
            _ => c.1 % 397,
        };
        if wind > 0.005 {
            for i in 0..(13 + r as u32 * 9) {
                let j = seed + i * 29;
                let k = (t / release * 1.18 + noise(j)).fract();
                let phi = noise(j + 17) * TAU + k * 3.6;
                let d = Vec2::from_angle(phi);
                let p = tip + d * vec2(1., 0.79) * u * (1. - k) * (0.29 + 0.59 * noise(j + 9));
                let a = wind * (PI * k).sin();
                let color = if r > 1 && i % 4 == 0 { GOLD.2 } else { c.2 };
                b.spark(
                    p,
                    (d.perp() * (1. - k) - d) * u * 0.072,
                    (0.006 + noise(j + 3) * 0.01) * u,
                    color,
                    a,
                );
                if i % 8 == 0 {
                    b.glint(p, d * u * 0.116, color, a * 0.93)
                }
            }
            if r >= 2 {
                for sign in [-1., 1.] {
                    let arc = |k: f32| {
                        let d = Vec2::from_angle(sign * PI * 0.5 + t * 6. + k * 2.45);
                        tip + d * vec2(1., 0.73) * u * (0.44 - k * 0.31)
                    };
                    b.fire(
                        15,
                        arc,
                        u * 0.021,
                        if sign > 0. { GOLD } else { c },
                        wind * 0.83,
                    );
                }
            }
        }
        if !self.targets.iter().any(|h| h.landed) {
            return;
        }
        let count = self.targets.iter().filter(|h| h.landed).count();
        let axis = self.dir();
        // 高阶专属在释放帧分出两道比主刃细的副光，始终沿武器历史向后采样。
        if r >= 2 {
            if let Some(path) = trail {
                let a = pulse(t, release - 0.15, release, release + 0.24);
                for sign in [-1., 1.] {
                    let echo = |q: f32| {
                        let forward = (path.at(q + 0.08) - path.at(q - 0.08))
                            .try_normalize()
                            .unwrap_or(axis);
                        path.at(q)
                            + forward.perp() * u * sign * (1. - q) * (0.16 + 0.039 * r as f32)
                    };
                    b.fire(18, echo, u * 0.029, if sign < 0. { GOLD } else { c }, a);
                    for i in 0..r * 3 {
                        let q = (i as f32 / (r * 3) as f32 + t * 1.2).fract();
                        b.spark(
                            echo(q),
                            -axis * u * 0.083,
                            u * 0.018,
                            c.2,
                            a * (PI * q).sin(),
                        );
                    }
                }
            }
        }
        let palette = match kind {
            Kind::Drop => Palette(0x102055, 0x41aaff, 0xb9ffff),
            Kind::Stone => Palette(0x4b1730, 0xfa7732, 0xffef99),
            Kind::Ember => GOLD,
            Kind::Glyph => Palette(0x300f4e, 0xec8bfc, 0xffecb9),
            _ => Palette(0x004854, 0x6dffd8, 0xfff6a8),
        };
        for h in self.targets.iter().filter(|h| h.landed) {
            let distance = self.to.distance(h.pos) / u;
            let at = match self.skill.general() {
                Some(g) => g.arrival(distance),
                None if self.skill == Skill::Sweep => self.skill.contact() + wave_delay(distance),
                None => self.skill.contact(),
            };
            let age = t - at;
            let life = (self.skill.life() - at).min(0.64);
            if life <= 0. || !(0.0..life).contains(&age) {
                continue;
            }
            let k = age / life;
            let hit = pulse(k, 0., 0.14, 1.);
            let feet = h.pos + Vec2::Y * u * 0.36;
            let phase = noise(seed + h.id * 7) * TAU;
            // 不发射第二次打击。土石落地折返，水滴带弧线，火星上升，谋略以符片回旋。
            let total = ((90 + 32 * r) / count).min(12 + 9 * r);
            for i in 0..total as u32 {
                let j = seed + h.id * 13 + i * 31;
                let q = (k - noise(j + 3) * 0.18) * 1.21;
                if !(0.0..1.).contains(&q) {
                    continue;
                }
                let radius = (0.49 + 0.68 * noise(j + 4)) * (0.93 + 0.104 * r as f32);
                let phi = phase + i as f32 * 2.39996;
                let d = Vec2::from_angle(phi);
                let lift = 0.57 + noise(j + 1) * 0.75;
                let curve = |s: f32| {
                    let out = 1. - (1. - s).powi(2);
                    let local = match kind {
                        Kind::Stone => {
                            d * vec2(1., 0.38) * s * radius
                                - Vec2::Y
                                    * (lift
                                        * (s * PI * 1.25).sin().abs()
                                        * if s < 0.8 { 0.68 } else { 0.14 })
                        }
                        Kind::Drop => {
                            d * vec2(1., 0.27) * radius * s - Vec2::Y * (s * PI).sin() * lift
                        }
                        Kind::Ember => vec2(
                            d.x * radius * out + (s * 9. + phi).sin() * 0.13 * s,
                            d.y * 0.29 * out - lift * s * 1.32,
                        ),
                        _ => vec2(
                            (phi + s * 3.1).cos() * (0.25 + radius * out * 0.65),
                            d.y * 0.26 - lift * s * 1.23,
                        ),
                    };
                    feet + local * u
                };
                let p = curve(q);
                let tangent = p - curve((q - 0.06).max(0.));
                let a = (q * PI).sin().sqrt() * hit;
                let col = if i % 3 == 0 { palette } else { c };
                b.spark(p, tangent, u * (0.008 + noise(j + 8) * 0.014), col.2, a);
                if r >= 1 && i % 4 == 0 {
                    let v = Vec2::from_angle(phi + q * 4.) * u * 0.057;
                    let n = v.perp() * 0.46;
                    b.gem([p - v, p + n, p + v, p - n], col, a);
                }
                if r >= 2 && i % 5 == 0 {
                    b.glint(p, Vec2::from_angle(phi + q) * u * 0.17, col.2, a);
                }
            }
            if r >= 2 && count <= 9 {
                let radius = u * (0.33 + ease(k * 1.45) * (0.53 + r as f32 * 0.09));
                for sign in [-1., 1.] {
                    let strip = |s: f32| {
                        let spread = (0.7 + 0.3 * s) * radius * sign;
                        let v = match kind {
                            Kind::Stone => {
                                vec2(0.24 + s * 0.68, -(s * PI).sin() * 0.61) * vec2(sign, 1.)
                            }
                            Kind::Ember => vec2(
                                sign * (0.33 + 0.29 * s + 0.13 * (s * 6. + k * 5.).sin()),
                                -1.38 * s,
                            ),
                            Kind::Drop => {
                                vec2(sign * (0.15 + s * 0.86), -0.96 * (s * PI).sin() - 0.23 * s)
                            }
                            _ => vec2(sign * (0.68 + 0.18 * (PI * s).sin()), -1.3 * s),
                        };
                        if matches!(kind, Kind::Ember) && !self.skill.friendly() && c != FLAME {
                            return h.pos
                                + axis.perp() * spread * (s - 0.5) * 1.77
                                + axis * spread * (0.55 - (s - 0.5).powi(2) * 1.75);
                        }
                        feet + v * radius
                    };
                    let a = pulse(k, 0., 0.2, 0.84);
                    b.fire(
                        19,
                        |s| strip(s * ease(k * 3.7)),
                        u * 0.039,
                        if sign > 0. { palette } else { c },
                        a * 0.81,
                    );
                }
            }
            if r >= 3 {
                Emitter {
                    kind,
                    at: h.pos,
                    tile: u * 1.21,
                    color: palette,
                    axis,
                    seed: seed + 871 + h.id * 67,
                    count: (68 / count).min(12),
                    life: life * 0.78,
                }
                .draw(b, age - life * 0.18);
            }
            if r == 4 && count <= 9 {
                // 最后一阶以八瓣光冠收束，光锋向外，不再遮住目标中心。
                let snap = pulse(k, 0.04, 0.26, 0.79) * if count > 1 { 0.72 } else { 1. };
                for i in 0..8 {
                    let d = Vec2::from_angle(phase + i as f32 * PI / 4. + 0.36 * k);
                    let p = h.pos + d * u * (0.46 + 0.49 * ease(k * 1.74));
                    let v = d * u * if i % 2 == 0 { 0.41 } else { 0.23 };
                    b.ray(p - v * 0.35, p + v, u * 0.054, palette.1, snap);
                    b.ray(p - v * 0.35, p + v, u * 0.015, c.2, snap);
                    b.glint(p, v * 0.59, palette.2, snap);
                }
            }
        }
    }
}
