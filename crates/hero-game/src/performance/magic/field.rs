//! 群英共用出手、逐格命中与收势时钟。纹样顺序由 roster.js 锁定。
use super::*;
use crate::performance::Weapon;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Art {
    Banner,
    Bless,
    Boulder,
    Chain,
    Curse,
    Dragon,
    Flare,
    Orbit,
    Slash,
    Stampede,
    Thrust,
    Twin,
    Volley,
    Ward,
}
impl Art {
    pub(super) fn palette(self, i: usize) -> Palette {
        use Art::*;
        match i {
            0 => Palette(0x20143f, 0xc889ff, 0xffe4a1),
            7 => Palette(0x123872, 0x80deff, 0xffffff),
            8 | 12 | 29 | 30 => BLOOD,
            2 | 9 | 15 | 27 => JADE,
            14 => VIOLET,
            21 | 20 | 25 | 17 => TIDE,
            6 | 16 | 19 | 26 | 28 => GOLD,
            22 | 24 => FLAME,
            _ => match self {
                Banner | Bless => {
                    if i % 2 == 0 {
                        LEAF
                    } else {
                        GOLD
                    }
                }
                Boulder => EARTH,
                Chain | Curse => VIOLET,
                Dragon | Ward => TIDE,
                Flare => FLAME,
                Orbit => JADE,
                Thrust | Volley => [TIDE, JADE, GOLD][i % 3],
                Slash | Stampede | Twin => [BLOOD, FLAME, GOLD][i % 3],
            },
        }
    }
    pub(super) fn debris(self) -> Kind {
        use Art::*;
        match self {
            Boulder | Stampede => Kind::Stone,
            Volley | Banner => Kind::Feather,
            Chain | Curse | Orbit => Kind::Glyph,
            Bless => Kind::Petal,
            Ward => Kind::Leaf,
            Dragon => Kind::Drop,
            _ => Kind::Ember,
        }
    }
    pub(super) fn weapon(self) -> Weapon {
        use Art::*;
        match self {
            Boulder => Weapon::Stone,
            Volley => Weapon::Bow,
            Stampede => Weapon::Charge,
            Dragon | Thrust => Weapon::Spear,
            Slash | Twin => Weapon::Blade,
            _ => Weapon::Other,
        }
    }
    pub(super) fn stride(self) -> f32 {
        use Art::*;
        match self {
            Stampede | Dragon => 0.33,
            Thrust => 0.27,
            Slash | Twin => 0.19,
            _ => 0.048,
        }
    }
}

impl Cast<'_> {
    pub(super) fn field_count(i: usize) -> usize {
        use Art::*;
        match timing::ARTS[i].0 {
            Dragon => 7,
            Twin => 2,
            Volley if i == 19 => 1,
            Volley => 3 + i % 3,
            Stampede | Thrust => 3,
            Orbit => 8,
            Banner | Bless | Ward | Curse => 4,
            Flare if i == 12 => 5,
            _ => 1,
        }
    }

    // Both the painted weapon and its particle trail follow this trajectory.
    pub(super) fn field_path(&self, start: Vec2, i: usize, j: usize, v: f32) -> Vec2 {
        use Art::*;
        let (u, p, side) = (self.tile, self.to, self.dir().perp());
        let (art, count) = (timing::ARTS[i].0, Self::field_count(i));
        let phase = noise(i as u32 * 73) * TAU;
        let offset = j as f32 - (count - 1) as f32 * 0.5;
        let angle = phase + TAU * j as f32 / count as f32;

        let bow = (v * PI).sin() * u;
        let mut point = start.lerp(p, v);
        point += match art {
            Dragon => side * bow * (offset * 0.23 + (v * TAU + angle).sin() * 0.38),
            Volley => (side * offset * 0.32 - Vec2::Y * (0.54 + 0.22 * offset.abs())) * bow,
            Thrust => side * bow * offset * 0.17,
            Slash | Twin => side * bow * (if offset > 0. { -0.62 } else { 0.62 }),
            Stampede => {
                side * offset * u * 0.37 * v - Vec2::Y * (v * PI * 3.).sin().abs() * u * 0.12
            }
            Boulder => -Vec2::Y * bow * 1.52,
            Chain => side * bow * (v * TAU * 2.).sin() * 0.19,
            Flare => side * offset * bow * 0.41 - Vec2::Y * bow * (0.48 + (v * TAU).sin() * 0.18),
            _ => Vec2::from_angle(angle + v * 4.2) * bow * vec2(0.73, 0.48) - Vec2::Y * bow * 0.26,
        };
        point
    }
    pub(super) fn field_art(&self, b: &mut Brush, trail: Option<Trail>, g: &General, i: usize) {
        use Art::*;
        let (art, ally) = timing::ARTS[i];
        let (u, t, c, p) = (self.tile, self.age, self.skill.palette(), self.to);
        let tip = trail.map_or(self.from, |v| v.at(1.));
        let start = trail.map_or(self.from, |v| v.1);
        let wind = pulse(t, 0., g.wind, g.release + 0.18);
        let return_light = pulse(t, g.recover - 0.18, g.recover, g.life);
        self.charge(b, g, tip, trail);
        if let Some(edge) = trail {
            b.fire(23, |q| edge.at(q), u * 0.074, c, wind + return_light * 0.42);
        }
        b.star(tip, u * 0.31, c, wind + return_light * 0.51, t * 5.);
        if g.id == "art_zhou_yu" {
            return self.red_cliffs(b, false);
        }
        let axis = self.dir();
        let side = axis.perp();
        let seed = i as u32 * 73;
        let phase = noise(seed) * TAU;
        if t < g.release || !self.targets.iter().any(|h| h.landed) {
            return;
        }
        let campfire = g.id == "art_orig_p150";
        let dt = t - g.impact;
        let k = ((t - g.release) / (g.impact - g.release)).clamp(0., 1.);
        let a = pulse(t, g.release - 0.01, g.release + 0.067, g.impact + 0.22)
            * if campfire { 0.75 } else { 1. };
        let hit = pulse(dt, -0.09, 0.064, 0.54);
        let fade = ease(dt / 0.65);
        // 以出手帧的刃尖为起点，回身时飞行路径保持不变。
        let count = Self::field_count(i);
        for j in 0..count {
            let angle = phase + TAU * j as f32 / count as f32;
            let path = |v| self.field_path(start, i, j, v);
            let tail = |q: f32| path((k - (1. - q) * 0.54).max(0.));
            let head = path(k);
            let dir = (head - tail(0.85)).try_normalize().unwrap_or(axis);
            b.fire(22, tail, u * if count > 3 { 0.048 } else { 0.097 }, c, a);
            match art {
                Volley | Thrust | Dragon | Stampede => {
                    let base = head - dir * u * 0.37;
                    b.ray(base, head, u * 0.038, c.2, a);
                    let fin = dir.perp() * u * 0.053;
                    b.gem(
                        [
                            head + dir * u * 0.14,
                            head + fin,
                            head - dir * u * 0.047,
                            head - fin,
                        ],
                        c,
                        a,
                    );
                    if art == Stampede {
                        b.glow(
                            head + Vec2::Y * u * 0.31,
                            u * 0.38,
                            u * 0.18,
                            EARTH.1,
                            a * 0.61,
                        );
                    }
                }
                Slash | Twin => {
                    let arc = |q: f32| {
                        head + (dir.perp() * (q - 0.5) * 1.64 - dir * (q - 0.5).powi(2) * 1.58) * u
                    };
                    b.fire(24, arc, u * 0.115, c, a);
                    b.stroke(20, |q| arc(q) - dir * u * 0.11, u * 0.026, c.2, a);
                }
                Chain => {
                    for n in 0..12 {
                        b.ring(
                            path(k * n as f32 / 12.),
                            u * 0.095,
                            0.64,
                            c,
                            a,
                            n as f32 * 1.57,
                        );
                    }
                }
                Boulder => wake::stone(b, head, u * 0.42, k * 3.6, a),
                _ => b.star(head, u * 0.16, c, a, t * 4. + angle),
            }
            for n in 0..6 {
                let f = noise(seed + j as u32 * 17 + n);
                let v = tail(f) + dir.perp() * u * (1. - f) * (noise(n + seed) - 0.5) * 0.51;
                b.spark(v, dir * u * 0.076, u * 0.024, c.2, a * (f * PI).sin());
            }
        }
        if campfire {
            return self.campfire(b, false);
        }
        if art == Orbit || art == Ward {
            let radius = (0.44 + k * 0.57 + fade * 0.38) * u;
            let spin = (1. - k) * PI / 2. + fade * 0.48;
            for n in 0..8 {
                let dir = Vec2::from_angle(spin + n as f32 * PI / 4.);
                let pt = |r: f32, x: f32| p + (dir * r + dir.perp() * x) * radius * vec2(1., 0.68);
                b.ray(pt(1., 0.), pt(0.707, 0.707), u * 0.027, c.1, hit);
                // 八卦各爻以实线、断线交替排布。
                for row in 0..3 {
                    let r = 0.68 + row as f32 * 0.083;
                    let gap = if n & (1 << row) != 0 { 0.042 } else { 0. };
                    for s in [-1., 1.] {
                        b.ray(pt(r, s * gap), pt(r, s * 0.18), u * 0.036, c.2, hit);
                    }
                }
            }
        } else if art == Banner {
            for s in [-1., 1.] {
                heraldry::standard(b, p + vec2(s * 0.72, 0.23) * u, u * 0.72 * k, t, hit, s);
            }
        }
        // 命中表现沿出手方向延续，不在旁边的空格另弹一枚图标。
        let tier = self.rank.min(4);
        if art == Dragon {
            // 七路枪影有先后、各自擦地扬尘，最后一道从正中穿出。
            for j in 0..7 {
                let age = dt + 0.094 - j as f32 * 0.033;
                let v = ease(age / 0.19);
                let a = pulse(age, 0., 0.065, 0.31);
                let bank = if j % 2 == 0 { 1. } else { -1. };
                let slope = bank * (6 - j) as f32 * 0.103;
                let dir = (axis + side * slope).normalize();
                let head = p + dir * u * (v * 2.16 - 0.92);
                let r = dir.perp() * u * 0.093;
                b.gem(
                    [
                        head + dir * u * 0.32,
                        head + r,
                        head - dir * u * 0.26,
                        head - r,
                    ],
                    c,
                    a,
                );
                b.fire(9, |q| head - dir * u * (1. - q) * 1.28, u * 0.059, c, a);
                for n in 0..4 + tier {
                    let f = noise((n + 17 * j) as u32);
                    b.spark(
                        head - dir * u * f + dir.perp() * u * slope * f,
                        u * dir * 0.31,
                        u * 0.022,
                        c.2,
                        a,
                    );
                }
            }
        } else if art == Volley {
            // 箭入土后短促颤动，弓弦方向决定尾羽朝向。
            for j in 0..count {
                let time = dt - j as f32 * 0.023;
                if time < 0. {
                    continue;
                }
                let q = p + u * vec2((j as f32 - (count - 1) as f32 * 0.5) * 0.27, 0.36);
                let d = (axis + Vec2::Y * (0.93 + 0.21 * (-time * 15.).exp() * (time * 97.).sin()))
                    .normalize_or_zero();
                let tail = q - d * u * 0.68;
                let a = 1. - ease(time / 0.49);
                b.ray(tail, q, u * 0.042, c.0, a);
                b.ray(tail, q, u * 0.017, GOLD.2, a);
                b.gem(
                    [
                        tail,
                        tail + d.perp() * u * 0.065,
                        tail + d * u * 0.21,
                        tail - d.perp() * u * 0.065,
                    ],
                    c,
                    a,
                );
            }
        } else if art == Slash || art == Twin {
            for j in 0..1 + tier {
                let v = ease((dt - 0.027 * j as f32) / 0.33);
                let sign = if j % 2 == 0 { 1. } else { -1. };
                let path = |x: f32| {
                    p + u
                        * (side * (x - 0.5) * sign * (1.1 + v)
                            + axis * (0.24 + v * 0.7 - (x - 0.5).powi(2) * 1.46))
                };
                b.fire(17, path, u * 0.044, c, hit * (1. - v));
                b.mist(path(0.5), side * u * 0.74, 0.27, c.1, 0.42 * hit * (1. - v));
            }
        } else if art == Orbit {
            for j in 0..8 {
                let d = Vec2::from_angle(j as f32 * PI / 4. + fade * 0.48);
                let at = p + d * vec2(1., 0.68) * u * (1.01 + fade * 0.38);
                b.bloom(at, u * 0.24, u * 0.12, c.1, hit);
                b.spark(at, d * u * 0.21, u * 0.046, GOLD.2, hit);
            }
        }
        for h in self.targets.iter().filter(|h| h.landed) {
            let age = t - g.arrival(p.distance(h.pos) / u);
            let flash = pulse(age, 0., 0.051, 0.41);
            if p != h.pos && age >= dt - 0.31 {
                let line = |q: f32| p.lerp(h.pos, q) - Vec2::Y * u * 0.23 * (q * PI).sin();
                b.fire(16, line, u * 0.044, c, pulse(age, -0.05, 0., 0.22));
            }
            if age < 0. {
                continue;
            }
            if ally || art == Flare {
                for n in 0..7 {
                    // 群体增益向两侧展开，正中的脸和第二行士气数字留空。
                    let mut x = n as f32 / 6. - 0.5;
                    if ally {
                        if n == 3 {
                            continue;
                        }
                        x = x * 0.65 + x.signum() * 0.22;
                    }
                    let rise = |q: f32| {
                        h.pos
                            + u * vec2(
                                x + (q * 6. + x * 3. - age * 14.).sin() * q * 0.12,
                                0.34 - q
                                    * (0.94 + noise(n + seed) * 0.64)
                                    * if ally && self.targets.len() > 1 {
                                        0.67
                                    } else {
                                        1.
                                    }
                                    * ease(age / 0.14),
                            )
                    };
                    b.fire(
                        12,
                        rise,
                        u * if ally { 0.038 } else { 0.092 },
                        c,
                        flash * (0.48 + x.abs()),
                    );
                }
            } else {
                self.shatter(b, g, h, age);
            }
            let glint = if ally {
                h.pos + Vec2::Y * u * 0.29
            } else {
                h.pos
            };
            b.star(
                glint,
                u * if ally { 0.29 } else { 0.42 },
                c,
                flash * 0.84,
                phase + age * 2.,
            );
            Emitter {
                kind: art.debris(),
                color: c,
                at: h.pos,
                axis,
                tile: u,
                seed: seed + h.id * 133 + 9,
                count: per_target(self.targets.len()),
                life: 0.76,
            }
            .draw(b, age);
        }
    }
}
