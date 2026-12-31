//! 名将演出。所有波前、命中、声音与收势使用图集生成器导出的同一组秒数。
use super::*;
use crate::performance::Weapon;

#[derive(Debug, Clone, Copy)]
pub(crate) struct General {
    pub officer: &'static str,
    pub id: &'static str,
    pub(super) form: Form,
    pub wind: f32,
    pub release: f32,
    pub impact: f32,
    pub spread: f32,
    pub recover: f32,
    pub life: f32,
    pub sounds: [&'static str; 4],
}

impl Skill {
    pub(crate) fn general(self) -> Option<&'static General> {
        let Self::Spell(s) = self else { return None };
        // 群英追加在旧时间轴之后，普通计策只需查旧表。
        let split = timing::GENERALS.len() - timing::ARTS.len();
        match s.form {
            Form::Officer(i) => timing::GENERALS.get(split + i),
            _ => timing::GENERALS[..split].iter().find(|g| g.form == s.form),
        }
    }
}

impl General {
    // 弓弦、法器和群英的新音源从释放帧起响。旧将的整段挥动保留原先的起势前奏。
    pub(crate) fn sound_start(&self) -> f32 {
        if matches!(
            self.form,
            Form::Officer(_) | Form::LetterArrow | Form::TwinArrows
        ) {
            self.release
        } else {
            self.wind
        }
    }

    /// distance 为目标距离招式中心的格数，包含斜角。
    pub fn arrival(&self, distance: f32) -> f32 {
        let first = if self.form == Form::Roar { 1. } else { 0. };
        self.impact + (distance - first).max(0.) * self.spread
    }
    pub(super) fn radius(&self, t: f32) -> f32 {
        if t < self.impact {
            ease((t - self.release) / (self.impact - self.release))
        } else {
            1. + ((t - self.impact) / self.spread).min(1.30)
        }
    }
    pub fn weapon(&self) -> Weapon {
        match self.form {
            Form::Officer(i) => timing::ARTS[i].0.weapon(),
            Form::Roar | Form::Pincer => Weapon::Sword,
            Form::TwinArrows | Form::LetterArrow => Weapon::Bow,
            Form::WhiteHorse => Weapon::Charge,
            Form::Flank => Weapon::Spear,
            Form::Sundering => Weapon::Blade,
            _ => Weapon::Pike,
        }
    }
    pub fn stride(&self, t: f32) -> f32 {
        if self.form == Form::Sundering {
            // 扬蹄时收缰，马身落下才前冲，落刀后重心留在前蹄，随后退回原格。
            let crouch = self.release - 0.14;
            return -0.17 * pulse(t, 0., crouch, self.release)
                + 0.38 * pulse(t, crouch, self.release + 0.05, self.recover)
                + 0.14 * pulse(t, self.release, self.impact, self.life - 0.08);
        }
        if self.form == Form::Peerless {
            return -0.12 * pulse(t, 0., self.wind, self.release)
                + 0.21 * pulse(t, self.wind, self.release, self.impact - 0.09)
                + 0.28 * pulse(t, self.impact - 0.16, self.impact, self.recover);
        }
        let reach = match self.form {
            Form::Officer(i) => timing::ARTS[i].0.stride(),
            Form::WhiteHorse => 0.32,
            Form::Pincer => 0.19,
            Form::TwinArrows | Form::LetterArrow | Form::Granary => 0.042,
            Form::Flank => 0.29,
            Form::Roar => 0.12,
            _ => 0.095,
        };
        -0.085 * pulse(t, 0., self.wind, self.release)
            + reach * pulse(t, self.wind, self.release, self.recover)
    }
}

impl Cast<'_> {
    pub(super) fn general_ground(&self, b: &mut Brush, g: &General) {
        if g.is_pass_skill() {
            return self.pass_ground(b, g);
        }
        if g.form == Form::Peerless {
            return self.peerless_ground(b, g);
        }
        if g.form == Form::Sundering {
            return self.sundering_ground(b, g);
        }
        let (u, t, c, p) = (self.tile, self.age, self.skill.palette(), self.to);
        self.atmosphere(b, g);
        let cast = self.from + Vec2::Y * u * 0.37;
        let wind = pulse(t, 0., g.wind, g.release + 0.12);
        b.glow(cast, u * 0.86, u * 0.36, c.0, wind * 0.82);
        // 各招的起势从足下开始，蹄尘与刃光在同一帧发力。
        let follow = pulse(t, g.wind, g.release + 0.055, g.impact + 0.31);
        for i in 0..3 {
            let k = i as f32;
            let angle = k * TAU / 3. + t * if g.form == Form::Command { -2.5 } else { 4.4 };
            let radius = u * (0.47 + 0.31 * (1. - ease(t / g.release)) + 0.27 * follow);
            let arc = |q: f32| {
                cast + radius * Vec2::from_angle(angle + q * 1.7) * vec2(1., 0.41) * (1. + 0.16 * q)
            };
            b.fire(15, arc, 0.041 * u, c, wind * 0.87);
        }
        if follow > 0. {
            for i in 0..14 {
                let phase = ease((t - g.wind - noise(i) * 0.13) / (g.impact + 0.17 - g.wind));
                let side = if i % 2 == 0 { 1. } else { -1. };
                let at = cast
                    + vec2(
                        side * (0.28 + noise(55 + i) * 0.82) * phase,
                        (noise(12 + i) - 0.5) * 0.33 - phase * 0.18,
                    ) * u;
                b.glow(at, u * 0.22, u * 0.095, 0xe2b77e, 0.29 * follow);
                b.ray(
                    at,
                    at + vec2(side * 0.07, -0.049) * u,
                    0.023 * u,
                    c.2,
                    follow * 0.88,
                );
            }
        }
        if !self.targets.iter().any(|h| h.landed) {
            return;
        }
        match g.form {
            Form::Officer(_) if g.id == "art_zhou_yu" => self.red_cliffs(b, true),
            Form::Officer(_) if g.id == "art_orig_p150" => self.campfire(b, true),
            Form::Command => {
                // 金色九宫格先锁定，再逐层向外点亮。格线位于脚下，不遮挡头脸。
                let a = pulse(t, g.wind, g.release + 0.09, g.recover + 0.18);
                let half = u * (1.5 + 0.36 * (1. - ease((t - g.wind) / (g.impact - g.wind))));
                let spin = 0.53 * (1. - ease((t - g.wind) / (g.impact - g.wind)));
                b.bloom(p, u * 1.88, u * 1.88, 0xe2460d, a * 0.22);
                b.emblem(2, p, u * 2.86, spin, false, a * 0.46);
                for axis in [Vec2::X, Vec2::Y] {
                    for x in [-1., -1. / 3., 1. / 3., 1.] {
                        let o = p + axis.perp() * x * half;
                        let brush = |q: f32| o + axis * half * (2. * q - 1.);
                        b.stroke(12, brush, 0.051 * u, c.0, a * 0.87);
                        heraldry::inlay(b, brush(0.), brush(1.), 0.005 * u, a * 0.88);
                    }
                }
                // 回纹锁住四隅，交点依次亮起。令旗立于阵外，避开九格里的武将。
                for sx in [-1., 1.] {
                    for sy in [-1., 1.] {
                        let o = p + vec2(sx, sy) * half;
                        let runes = [
                            (0.48, 0.),
                            (0., 0.),
                            (0., 0.48),
                            (0.13, 0.48),
                            (0.13, 0.13),
                            (0.34, 0.13),
                            (0.34, 0.30),
                            (0.23, 0.30),
                        ];
                        let at = |(x, y): (f32, f32)| o - vec2(x * sx, y * sy) * u;
                        for pair in runes.windows(2) {
                            let x = at(pair[0]);
                            let y = at(pair[1]);
                            let w = (y - x) * 0.09;
                            b.ray(x - w, y + w, 0.038 * u, GOLD.1, a);
                            heraldry::inlay(b, x, y, 0.009 * u, a);
                        }
                        b.star(o, u * 0.18, c, a, t * 2.3);
                        let q = p + vec2(sx, sy) * half / 3.;
                        b.gem(
                            [
                                q - Vec2::Y * u * 0.065,
                                q + Vec2::X * u * 0.065,
                                q + Vec2::Y * u * 0.065,
                                q - Vec2::X * u * 0.065,
                            ],
                            GOLD,
                            a,
                        );
                    }
                }
                let rise = ease((t - 0.25) / 0.47);
                let flags = pulse(t, 0.25, g.release, g.life - 0.08);
                for side in [-1., 1.] {
                    let foot = p + vec2(side * 1.58, 1.30) * u;
                    heraldry::standard(
                        b,
                        foot,
                        u * (0.37 + 0.56 * rise),
                        t + side * 0.11,
                        flags,
                        side,
                    );
                }
                // 中心到四角的金线随号令依次经过九格。
                let r = ease((t - g.impact) / 0.31);
                for i in 0..8 {
                    let axis = Vec2::from_angle(i as f32 * PI / 4.);
                    let end = p + axis * u * r * if i % 2 == 0 { 1.46 } else { 1.84 };
                    b.stroke(10, |q| p.lerp(end, q), 0.027 * u, GOLD.2, a * (1. - r));
                    b.star(end, u * 0.12, GOLD, a * (1. - r), t);
                }
            }
            Form::Roar => {
                heraldry::tiger(b, p, u, t, g);
                let r = g.radius(t) * u;
                let a = pulse(t, g.release, g.impact, g.recover + 0.08);
                if r > 0. && a > 0. {
                    for i in 0..21 {
                        let d = Vec2::from_angle(i as f32 * 2.399 + noise(i) * 0.16);
                        let k = noise(33 + i);
                        let root = p + d * u * (0.47 + k * 0.34);
                        let crack = |q: f32| {
                            root + d * q * u * (0.7 + k * 0.68)
                                + d.perp() * u * (q * 13. + k * 7.).sin() * q * 0.061
                        };
                        let f = |q: f32| crack(q * ((r / u - 0.68) / 1.46).clamp(0., 1.));
                        b.stroke(11, f, 0.038 * u, 0x32161a, a * 0.85);
                        b.stroke(11, f, 0.013 * u, GOLD.1, a * 0.85);
                    }
                }
            }
            _ => {}
        }
        for h in self.targets.iter().filter(|v| v.landed) {
            let dt = t - g.arrival(p.distance(h.pos) / u);
            let feet = h.pos + Vec2::Y * u * 0.38;
            let a = pulse(dt, 0., 0.054, 0.48);
            b.glow(feet, u * 0.64, u * 0.29, c.1, a * 0.76);
            if a > 0. {
                b.ring(feet, u * (0.2 + ease(dt / 0.38) * 0.65), 0.43, c, a, t * 3.);
            }
        }
    }

    pub(super) fn general_foreground(&self, b: &mut Brush, trail: Option<Trail>, g: &General) {
        if let Form::Officer(i) = g.form {
            return self.field_art(b, trail, g, i);
        }
        if g.is_pass_skill() {
            return self.pass_foreground(b, trail, g);
        }
        if g.form == Form::Peerless {
            return self.peerless_foreground(b, trail, g);
        }
        if g.form == Form::Sundering {
            return self.sundering_foreground(b, trail, g);
        }
        let (u, t, c, p) = (self.tile, self.age, self.skill.palette(), self.to);
        let a = pulse(t, 0., g.wind + 0.08, g.release + 0.22);
        let tip = trail.map_or(self.from, |path| path.at(1.));
        // 历史刃尖用于蓄力拖尾。出手后一律从出手帧的尖端出发，收枪不回拉飞行路径。
        let start = trail.map_or(self.from, |path| path.1);
        let recovery = pulse(t, g.recover - 0.13, g.recover + 0.05, g.life - 0.03);
        self.charge(b, g, tip, trail);
        self.wake(b, g, start);
        if let Some(edge) = trail {
            b.fire(29, |q| edge.at(q), 0.081 * u, c, a);
            b.stroke(20, |q| edge.at(q), u * 0.041, c.1, recovery * 0.7);
            let sweep = pulse(t, g.wind, g.release, g.release + 0.17);
            for layer in 1..=4 {
                let k = layer as f32;
                let path = |q: f32| edge.at(q).lerp(self.from, 0.058 * k * (1. - 0.30 * q));
                b.stroke(22, path, u * 0.036, c.1, sweep * (1. - k * 0.14));
                b.stroke(22, path, u * 0.011, c.2, sweep * 0.8);
            }
        }
        b.star(tip, u * 0.32, c, a, t * 5.1);
        b.star(tip, u * 0.15, c, recovery * 0.71, -t * 5.);
        for i in 0..15 {
            let angle = i as f32 * 2.4 + t * 3.;
            let speed = 1.13 + noise(i + 8);
            let k = (t * speed + noise(i + 3)).fract();
            let ray = Vec2::from_angle(angle + k * 0.67)
                * u
                * (0.07 + (1. - k) * (0.22 + noise(i) * 0.58));
            b.ray(
                tip + ray,
                tip + ray * 0.61,
                0.017 * u,
                c.2,
                a * (k * PI).sin(),
            );
            b.glow(tip + ray * 0.6, u * 0.042, u * 0.042, c.1, a * 0.89);
        }
        if t < g.release || !self.targets.iter().any(|h| h.landed) {
            return;
        }
        let q = ((t - g.release) / (g.impact - g.release)).clamp(0., 1.);
        let launch = pulse(t, g.release - 0.01, g.release + 0.06, g.impact + 0.16);
        match g.form {
            Form::Flank => {
                // 枪气向两翼分开，经过目标两侧后折回，交点严格落在 impact。
                let axis = self.dir();
                for side in [-1., 1.] {
                    let curve = |s: f32| self.flank(start, s, side);
                    let path = |x: f32| curve((q - (1. - x) * 0.57).max(0.));
                    // 用刃尖前后两侧的弦估计朝向，翼根稍滞后，拐点不翻面。
                    let forward = curve((q + 0.045).min(1.));
                    let behind = curve((q - 0.13).max(0.));
                    let dir = (forward - behind).try_normalize().unwrap_or(axis);
                    b.fire(28, path, 0.057 * u, c, launch);
                    for j in 0..4 {
                        let k = j as f32;
                        b.stroke(
                            25,
                            |x| {
                                path(x)
                                    + axis.perp() * side * u * (0.072 + 0.057 * k) * (PI * x).sin()
                            },
                            0.021 * u,
                            c.1,
                            launch * (1. - k * 0.20),
                        );
                    }
                    for j in 0..16 {
                        let k = noise(j + 16);
                        let s = (q - k * 0.67).max(0.);
                        let at = curve(s) + axis.perp() * side * u * (noise(j) - 0.35) * 0.49 * k;
                        b.ray(
                            at,
                            at - axis * u * (0.05 + 0.18 * k),
                            u * 0.017,
                            c.2,
                            launch * (1. - k),
                        );
                    }
                    heraldry::falcon(b, path(1.), dir, u, side, q, launch);
                }
            }
            Form::Roar => {
                let r = g.radius(t) * u;
                let a = pulse(t, g.release - 0.01, g.impact, g.recover);
                b.fire(14, |x| start.lerp(p, x), u * 0.096, c, launch);
                // 剑气以不等长的弯月扫过战场。第二层细刃和碎芒拖后，给头脸留白。
                for i in 0..5 {
                    let base =
                        i as f32 * TAU / 5. - 0.97 + 1.87 * (t - g.release) + 0.24 * noise(i + 47);
                    let span = 0.81 + noise(i + 5) * 0.71;
                    let edge =
                        |x: f32| p + Vec2::from_angle(base + x * span) * r * (0.83 + 0.17 * x);
                    b.fire(28, edge, u * (0.071 + 0.047 * noise(i + 2)), c, a);
                    for j in 1..=3 {
                        let k = j as f32;
                        b.stroke(
                            21,
                            |x| edge(x).lerp(p, 0.048 * k * (1.6 - x)),
                            u * 0.021,
                            GOLD.2,
                            a * (1. - 0.16 * k),
                        );
                    }
                    for j in 0..8 {
                        let k = noise(j + i * 83);
                        let at = edge(k).lerp(p, noise(j + 4) * 0.27);
                        b.ray(at, at + (at - p).perp() * k * 0.15, u * 0.022, GOLD.2, a);
                    }
                }
            }
            Form::Command => {
                let apex = p - Vec2::Y * u * 1.54;
                let flight = |x: f32| start.lerp(apex, x) - Vec2::Y * u * (PI * x).sin() * 0.37;
                b.fire(24, |x| flight(x * ease(q * 2.7)), u * 0.049, c, launch);
                let seal = pulse(t, g.release, g.impact, g.recover);
                let o = flight(ease(q * 2.7));
                b.emblem(2, o, u * 0.75, 0., false, seal);
                b.bloom(o, u * 0.72, u * 0.72, 0xff5213, 0.31 * seal);
                for k in [0.39, 0.432] {
                    for i in 0..4 {
                        let dir = Vec2::from_angle(i as f32 * PI / 2. + 0.76 + 0.14 * (q - 1.));
                        b.fire(
                            8,
                            |s| o + (dir * (1. - s) + dir.perp() * s) * u * k,
                            u * 0.025,
                            GOLD,
                            seal,
                        );
                    }
                }
                b.star(o, u * 0.21, GOLD, seal, t * 2.1);
                for h in self.targets.iter().filter(|h| h.landed) {
                    let dt = t - g.arrival(p.distance(h.pos) / u);
                    let a = pulse(dt, -0.14, -0.025, 0.26);
                    if a <= 0. {
                        continue;
                    }
                    let dir = (h.pos - apex).normalize_or_zero();
                    let end = apex.lerp(h.pos, ease((dt + 0.14) / 0.14));
                    let len = (end - apex).length().min(0.88 * u) * (1. - ease(dt / 0.24));
                    let at = |x: f32, y: f32| end - dir * x * len + dir.perp() * y * len;
                    b.fire(16, |x| at(x, 0.), u * 0.097, BLOOD, a);
                    for stripe in [0.38, 0.46, 0.57] {
                        heraldry::inlay(b, at(stripe, -0.04), at(stripe, 0.04), u * 0.012, a);
                    }
                    b.gem(
                        [end, at(0.34, 0.12), at(0.27, 0.), at(0.34, -0.12)],
                        GOLD,
                        a,
                    );
                    for side in [-1., 1.] {
                        b.gem(
                            [
                                at(0.55, 0.),
                                at(1., side * 0.16),
                                at(0.94, 0.),
                                at(0.65, 0.),
                            ],
                            BLOOD,
                            a,
                        );
                        b.ray(at(0.58, 0.), at(1., side * 0.18), u * 0.014, GOLD.2, a);
                    }
                    b.star(end, u * 0.21, c, a, 0.74);
                }
            }
            _ => unreachable!(),
        }
        for h in self.targets.iter().filter(|h| h.landed) {
            let dt = t - g.arrival(p.distance(h.pos) / u);
            if dt < 0. {
                continue;
            }
            self.shatter(b, g, h, dt);
            let axis = (h.pos - self.from).try_normalize().unwrap_or(Vec2::Y);
            let a = pulse(dt, -0.01, 0.04, 0.30);
            b.star(
                h.pos,
                u * if g.form == Form::Flank { 0.55 } else { 0.35 },
                c,
                a,
                0.61 + dt * 1.8,
            );
            // 主斩、双刃和垂直落令各用不同的受击方向。仅对命中的单位绘制。
            if dt < 0.39 {
                let cut = pulse(dt, -0.008, 0.056, 0.37);
                match g.form {
                    Form::Roar => {
                        for j in -1..=1 {
                            let k = j as f32;
                            let along = Vec2::from_angle(0.96 + 0.17 * k);
                            let path = |x: f32| {
                                h.pos
                                    + u * (along * (x - 0.51) * (1.05 - 0.22 * k.abs())
                                        + along.perp() * (k * 0.11 + 0.16 * (x * PI).sin() - 0.12))
                            };
                            b.stroke(14, path, u * 0.071, 0x530511, cut);
                            b.fire(14, path, u * 0.034, BLOOD, cut);
                        }
                    }
                    Form::Flank => {
                        for side in [-1., 1.] {
                            let along =
                                (axis * 0.79 + axis.perp() * side * 0.63).normalize_or_zero();
                            let path = |x: f32| {
                                h.pos
                                    + u * (along * (x - 0.5) * (1.18 + 0.77 * ease(dt / 0.16))
                                        + along.perp() * side * 0.18 * (x * x - 0.25))
                            };
                            b.fire(16, path, u * 0.073, c, cut);
                            b.star(path(0.9), u * 0.16, c, cut, t * 4.);
                        }
                    }
                    Form::Command => {
                        for i in 0..6 {
                            let angle = i as f32 * TAU / 6.;
                            let d = Vec2::from_angle(angle);
                            let k = ease(dt / 0.27);
                            let end = h.pos
                                + u * (d * (0.28 + 0.48 * k) * vec2(1., 0.51)
                                    + Vec2::Y * (0.21 - 0.33 * (k * PI).sin()));
                            b.ray(h.pos.lerp(end, 0.42), end, u * 0.047, c.2, cut);
                            let f = d * u * 0.064;
                            b.gem(
                                [
                                    end + f,
                                    end + f.perp() * 0.49,
                                    end - f,
                                    end - f.perp() * 0.49,
                                ],
                                GOLD,
                                cut,
                            );
                        }
                    }
                    _ => unreachable!(),
                }
            }
            Emitter {
                kind: self.skill.debris(),
                color: c,
                at: h.pos,
                axis,
                tile: u,
                seed: h.id * 133 + 9,
                count: per_target(self.targets.len()),
                life: 0.76,
            }
            .draw(b, dt);
        }
    }
}
