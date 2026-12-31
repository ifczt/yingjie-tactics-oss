//! 以武器尖端、波前和各自命中时刻发射的细粒子。直接对时间求值，快进不补帧。
use super::*;

fn grain(form: Form, n: u32) -> u32 {
    let ramp = match form {
        Form::Officer(i) => {
            let c = timing::ARTS[i].0.palette(i);
            [c.1, c.1, c.2, c.2, 0xfffbea]
        }
        Form::Roar => [0xe93416, 0xff6822, 0xffa437, 0xffd46d, 0xfff6ca],
        Form::Flank | Form::WhiteHorse => [0x267cff, 0x2db8ff, 0x69ecff, 0xb6faff, 0xfffeff],
        Form::TwinArrows => [0x829125, 0x90d038, 0xbdf659, 0xffe951, 0xffffdc],
        Form::Granary => [0x00ae79, 0x41efa6, 0x82ffde, 0xffce4b, 0xffefbb],
        _ => [0xca381d, 0xff922e, 0xffc952, 0xffda88, 0xfff4cf],
    };
    ramp[(noise(n + 93) * 4.99) as usize]
}

fn dust(b: &mut Brush, p: Vec2, v: Vec2, u: f32, i: u32, form: Form, t: f32, alpha: f32) {
    if alpha < 0.01 {
        return;
    }
    let phase = noise(i + 341);
    let twinkle = (0.5 + 0.5 * (t * (12. + phase * 19.) + i as f32 * 2.39).sin()).powi(2);
    let z = noise(i + 829).powi(3);
    let r = (0.003 + 0.012 * z) * (0.79 + twinkle * 0.53) * u;
    let c = grain(form, i);
    b.spark(p, v, r, c, alpha * (0.66 + 0.34 * twinkle));
    if z > 0.77 {
        b.bloom(p, u * 0.102, u * 0.102, c, 0.36 * alpha);
        if phase > 0.64 {
            b.glint(
                p,
                Vec2::from_angle(phase * PI + t * 0.61) * u * (0.075 + 0.121 * twinkle),
                c,
                alpha * twinkle,
            );
        }
    }
}

impl Cast<'_> {
    pub(super) fn atmosphere(&self, b: &mut Brush, g: &General) {
        let (u, t, p) = (self.tile, self.age, self.from);
        let power = pulse(t, 0., g.release, g.life - 0.02);
        if power <= 0. {
            return;
        }
        // 薄雾叠在地面和人物之间。缓慢旋转的非均匀轮廓把高亮层与地图隔开。
        let span = match g.form {
            Form::Flank => 1.45,
            Form::Command => 1.84,
            _ => 2.07,
        };
        let centre = p.lerp(self.to, ease(t / g.impact));
        b.glow(
            centre,
            span * u * 1.53,
            span * u * 1.29,
            0x060d1b,
            power * 0.61,
        );
        for i in 0..13 {
            let k = noise(i + 34);
            let phi = i as f32 * 2.39996 + (0.25 + k) * t;
            let d = Vec2::from_angle(phi);
            let o = centre + span * u * d * (0.31 + 0.46 * k) * vec2(1., 0.82);
            b.mist(
                o,
                d.perp() * u * (1.25 + 0.76 * k),
                0.41,
                grain(g.form, i),
                power * 0.128,
            );
        }
        // 远景微尘以各自的相位经过光区，避免循环边缘突然出现。
        for i in 1..=182 {
            let k = (noise(i + 552) + t * (0.24 + noise(i + 95) * 0.35)).fract();
            let d = Vec2::from_angle(i as f32 * 2.39996);
            let x = d * u * (0.59 + 1.81 * noise(i + 91)) * vec2(1.17, 0.74);
            let at = centre + x + u * vec2(0.19 * (TAU * k + i as f32).sin(), 0.53 - 1.15 * k);
            dust(
                b,
                at,
                -Vec2::Y * u * 0.016,
                u,
                i + 41,
                g.form,
                t,
                power * (PI * k).sin() * 0.63,
            );
        }
        // 追踪兵器蓄力到出手的三股尘流。重力落尘收在脚底，烟尘先沉后散。
        let q = ease(t / g.release);
        let foot = p + Vec2::Y * u * 0.4;
        for i in 0..176 {
            let s = noise(i + 130);
            let angle = i as f32 * 2.39 + q * 2.9 + 0.71 * s;
            let d = Vec2::from_angle(angle) * vec2(1., 0.39);
            let k = q * s;
            let at = foot + u * d * (0.44 + s * (0.16 + 0.74 * (1. - q))) - Vec2::Y * u * k * 0.085;
            let alpha = pulse(t, 0.04 * s, g.wind, g.release + 0.26 + s * 0.17);
            dust(
                b,
                at,
                d.perp() * u * 0.044,
                u,
                i + 910,
                g.form,
                t,
                alpha * 0.89,
            );
        }
    }

    pub(super) fn charge(&self, b: &mut Brush, g: &General, tip: Vec2, edge: Option<Trail>) {
        let (t, u, c) = (self.age, self.tile, self.skill.palette());
        let a = pulse(t, 0., g.release - 0.065, g.release + 0.18);
        let k = ease(t / g.release);
        let snap = pulse(t, g.release - 0.105, g.release + 0.018, g.release + 0.156);
        b.bloom(
            tip,
            u * (0.33 + 0.57 * k),
            u * (0.33 + 0.57 * k),
            c.1,
            a * 0.66,
        );
        b.glint(
            tip,
            Vec2::from_angle(0.20 - t * 0.44) * u * (0.33 + 0.94 * k),
            c.2,
            a * 0.73,
        );
        b.bloom(tip, u * 1.26, u * 0.084, c.2, snap * 0.92);
        if let Some(trail) = edge {
            for i in 0..98 {
                let q = noise(i + 147);
                let p = trail.at(q);
                let f = trail.at((q + 0.078).min(1.)) - trail.at((q - 0.038).max(0.));
                let drift = Vec2::from_angle(i as f32 * 2.39 + t)
                    * u
                    * (1. - q)
                    * (0.045 + noise(i + 65) * 0.31);
                dust(
                    b,
                    p + drift,
                    f * 0.39,
                    u,
                    i + 124,
                    g.form,
                    t,
                    a * (0.33 + q * 0.59),
                );
            }
        }
        for i in 0..126 {
            let life = (t / g.release * 1.04 + noise(i + 2) * 0.85).fract();
            let phi = i as f32 * 2.39996 + life * 1.75;
            let r = (1. - life) * (1. - 0.57 * k) * (0.64 + 0.96 * noise(i + 32));
            let v = Vec2::from_angle(phi) * u * r;
            let pos = tip + v;
            dust(
                b,
                pos,
                (v.perp() * 0.27 - v * 0.4) * life,
                u,
                i + 44,
                g.form,
                t,
                (PI * life).sin() * a,
            );
        }
    }

    pub(super) fn wake(&self, b: &mut Brush, g: &General, start: Vec2) {
        let (u, t, o, c) = (self.tile, self.age, self.to, self.skill.palette());
        let dt = t - g.release;
        if dt < 0. || !self.targets.iter().any(|h| h.landed) {
            return;
        }
        match g.form {
            Form::Roar => {
                // 从不同位置剥落的熔金，先受剑气推动，再受重力下坠。波前通过后仍有火星。
                for i in 0..652 {
                    let birth = noise(i + 156) * 0.26;
                    let age = dt - birth;
                    let life = 0.32 + 0.49 * noise(i + 124);
                    if age < 0. || age > life {
                        continue;
                    }
                    let f = age / life;
                    let r = g.radius(g.release + birth);
                    let dir = Vec2::from_angle(i as f32 * 2.39996 + birth * 1.87);
                    let v = dir * (0.18 + 0.94 * noise(i + 30))
                        + dir.perp() * (noise(i + 245) - 0.12) * 1.17;
                    let at = |x: f32| {
                        o + u
                            * (dir * r * (0.81 + 0.19 * noise(i + 321))
                                + v * (1. - (1. - x).powi(4))
                                + Vec2::Y * x * (x * 0.97 - 0.55))
                    };
                    dust(
                        b,
                        at(f),
                        at(f) - at((f - 0.024).max(0.)),
                        u,
                        i + 940,
                        g.form,
                        t,
                        (1. - ease(f)) * 0.94,
                    );
                }
                for i in 0..25 {
                    let a = pulse(dt, 0., 0.19, 0.57);
                    let d = Vec2::from_angle(i as f32 * 2.39 + dt * 0.72);
                    let p = o + u * d * g.radius(t) * (0.80 + 0.16 * noise(i));
                    b.mist(p, d.perp() * u * 0.85, 0.53, 0xff4b0b, a * 0.26);
                }
            }
            Form::Flank => {
                for side in [-1., 1.] {
                    let duration = g.impact - g.release;
                    let head = (dt / duration).min(1.);
                    for i in 0..292 {
                        let s = noise(i + 71);
                        if s > head {
                            continue;
                        }
                        let age = dt - s * duration;
                        let f = age / (0.14 + noise(i + 171) * 0.42);
                        if f >= 1. {
                            continue;
                        }
                        let at = self.flank(start, s, side);
                        let axis = (self.flank(start, (s + 0.02).min(1.), side)
                            - self.flank(start, (s - 0.02).max(0.), side))
                        .normalize_or_zero();
                        let swirl = axis.perp()
                            * side
                            * noise(i + 42)
                            * (if i % 4 == 0 { -0.52 } else { 0.9 });
                        let vel = swirl + axis * (0.84 * noise(i + 41));
                        let point = |x: f32| {
                            at + u
                                * (vel * x * (2. - x)
                                    + axis.perp() * 0.082 * (x * 10. + i as f32).sin()
                                    - Vec2::Y * 0.27 * x)
                        };
                        dust(
                            b,
                            point(f),
                            point(f) - point((f - 0.044).max(0.)),
                            u,
                            i + 16,
                            g.form,
                            t,
                            (1. - ease(f)) * 0.97,
                        );
                    }
                    for i in 0..22 {
                        let s = i as f32 / 22.;
                        let age = dt - s * duration;
                        let a = pulse(age, 0., 0.046, 0.31);
                        if a <= 0. {
                            continue;
                        }
                        let p = self.flank(start, s, side);
                        let d = (self.flank(start, s + 0.03, side) - p).normalize_or_zero();
                        b.mist(
                            p + d.perp() * side * age * u * 0.76,
                            d * u * 0.72,
                            0.51,
                            c.1,
                            0.16 * a,
                        );
                    }
                }
            }
            Form::Command => {
                let a = pulse(t, g.release, g.impact + 0.04, g.life - 0.055);
                // 赤金印阵上的金箔分层升起，与令箭下落形成交错。
                for i in 0..459 {
                    let z = noise(i + 347);
                    let k = (noise(i + 37) + dt * (0.63 + 0.49 * z)).fract();
                    let phi = i as f32 * 2.4;
                    let d = Vec2::from_angle(phi);
                    let at = o + u
                        * (d * (1.25 + 0.67 * z)
                            + vec2(0.117 * (TAU * k + phi).sin(), 0.73 - 1.43 * k));
                    dust(
                        b,
                        at,
                        vec2(0.01, -0.048) * u,
                        u,
                        i + 146,
                        g.form,
                        t,
                        a * (k * PI).sin(),
                    );
                }
                for i in 0..3 {
                    let r = i as f32 * 0.07;
                    let curve = |x: f32| {
                        o + u
                            * Vec2::from_angle(x * 3.9 + t * 2.07 + i as f32 * TAU / 3.)
                            * (1.18 + r + 0.91 * dt)
                            * vec2(1., 0.8)
                    };
                    b.stroke(32, curve, u * 0.011, GOLD.2, a * 0.43);
                }
            }
            _ => unreachable!(),
        }
    }

    pub(super) fn shatter(&self, b: &mut Brush, g: &General, h: &Target, dt: f32) {
        let (u, c) = (self.tile, self.skill.palette());
        let a = pulse(dt, -0.015, 0.028, 0.24);
        b.bloom(h.pos, u * 0.89, u * 0.76, c.1, a * 0.68);
        b.bloom(h.pos, u * 1.48, u * 0.063, c.2, a * 0.76);
        b.glint(h.pos, Vec2::from_angle(-0.21) * u * 0.92, c.2, a);
        let count = (498 / self.targets.len().max(1)).min(226);
        for j in 0..count {
            let n = h.id.wrapping_mul(517) + j as u32;
            let age = dt - noise(n + 89) * 0.094;
            let life = 0.23 + 0.47 * noise(n + 42);
            if age < 0. || age >= life {
                continue;
            }
            let f = age / life;
            let dir = Vec2::from_angle(2.39996 * n as f32);
            let v = dir * (0.31 + 1.35 * noise(n + 4).powi(2)) * vec2(1., 0.80);
            let gravity = match g.form {
                Form::Command => 1.46,
                Form::Flank => 0.27,
                _ => 0.94,
            };
            let at = |x: f32| {
                h.pos + u * (v * (1. - (1. - x).powi(4)) + Vec2::Y * x * (x * gravity - 0.63))
            };
            let trail = at(f) - at((f - 0.036).max(0.));
            dust(
                b,
                at(f),
                trail * 1.3,
                u * 1.19,
                n,
                g.form,
                self.age,
                (1. - ease(f)) * 0.97,
            );
        }
    }

    pub(super) fn flank(&self, start: Vec2, s: f32, side: f32) -> Vec2 {
        let turn = (s * PI).sin();
        let axis = self.dir();
        start.lerp(self.to, s)
            + self.tile * (axis.perp() * side * turn * (0.74 + 0.26 * s) + axis * turn * s * 1.46)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn general_motes_replay_at_any_zoom_and_leave_no_wake_on_miss() {
        for (id, count) in [
            ("crescent", 1),
            ("xiaoyao_roar", 12),
            ("flank_strike", 1),
            ("wei_command", 9),
        ] {
            let skill = Skill::strategy(id).unwrap();
            let g = skill.general().unwrap();
            for tile in [24., 128.] {
                let from = vec2(200., 300.);
                let to = if g.form == Form::Roar {
                    from
                } else {
                    from - Vec2::X * tile * 3.
                };
                let tip = from - vec2(0.55, 0.32) * tile;
                let trail = Trail(std::array::from_fn(|i| tip + Vec2::Y * i as f32), tip);
                let mut targets = Vec::new();
                for x in -2i32..=2 {
                    for y in -2i32..=2 {
                        let d = x.abs() + y.abs();
                        let covered = match g.form {
                            Form::Roar => (1..=2).contains(&d),
                            Form::Command => x.abs().max(y.abs()) <= 1,
                            _ => d == 0,
                        };
                        if covered {
                            targets.push(Target {
                                pos: to + vec2(x as f32, y as f32) * tile,
                                id: targets.len() as u32,
                                landed: true,
                            });
                        }
                    }
                }
                assert_eq!(targets.len(), count);
                let sample = |age| {
                    let cast = Cast {
                        rank: 0,
                        skill,
                        from,
                        to,
                        tile,
                        age,
                        targets: &targets,
                    };
                    let mut b = Brush::new(None);
                    cast.ground(&mut b);
                    cast.foreground(&mut b, Some(trail));
                    b.flush();
                    b.signature
                };
                let hit = sample(g.impact + 0.14);
                assert_ne!(hit, 0);
                assert_ne!(sample(g.wind), hit);
                assert_eq!(sample(g.impact + 0.14), hit, "{id} 跳帧改变了粒子轨迹");
                for h in &mut targets {
                    h.landed = false;
                }
                let cast = Cast {
                    rank: 0,
                    skill,
                    from,
                    to,
                    tile,
                    age: g.impact,
                    targets: &targets,
                };
                let mut b = Brush::new(None);
                cast.wake(&mut b, g, tip);
                b.flush();
                assert_eq!(b.signature, 0, "{id} 落空仍有命中尾迹");
            }
        }
    }
}
