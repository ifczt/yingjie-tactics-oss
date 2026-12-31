//! 三英转职演出。只读取转职兵种，军阶、武器强化和等级都不解锁特效。
mod ascension;
use super::*;
pub(crate) use ascension::TrioArt;
use hero_core::{career::Line, data::ClassDef};

#[derive(Clone, Copy)]
pub(crate) struct EarlyArt {
    elite: bool,
    ink: Palette,
}

impl Skill {
    pub(crate) fn early_art(self, class: &ClassDef) -> Option<EarlyArt> {
        if !matches!(class.tier, 1 | 2) {
            return None;
        }
        let elite = class.tier == 2;
        let ink = match (Line::of(&class.id)?, self) {
            (Line::Guan, s) if s.is_sundering() => {
                if elite {
                    Palette(0x791113, 0xff5420, 0xffefae)
                } else {
                    Palette(0x233853, 0x9ed5de, 0xffffed)
                }
            }
            (Line::Zhang, Skill::Spear) => {
                if elite {
                    FLAME
                } else {
                    Palette(0x532323, 0xff9051, 0xfff7be)
                }
            }
            (Line::Liu, Skill::Heal) => Palette(0x00514a, 0x50eda7, 0xecffd0),
            (Line::Liu, Skill::Rally) => GOLD,
            _ => return None,
        };
        Some(EarlyArt { elite, ink })
    }
}

impl EarlyArt {
    pub(crate) fn light(self, mut lamp: lighting::Lamp) -> lighting::Lamp {
        lamp.power *= if self.elite { 0.62 } else { 0.35 };
        lamp.radius *= if self.elite { 0.8 } else { 0.58 };
        lamp.rgb = self.ink.1;
        lamp
    }

    pub(crate) fn draw(self, c: &Cast, b: &mut Brush, ground: bool, trail: Option<Trail>) {
        if c.age <= 0. || c.age >= c.skill.life() {
            return;
        }
        let u = c.tile;
        let dt = c.age - c.skill.contact();
        if ground {
            self.ground(c, b, dt);
            return;
        }
        // 直接取本兵阶这一帧的刀尖或剑尖。收手时不把已发出的光带拖回。
        let hand = trail.map_or(c.from + vec2(0.32, -0.18) * u, |v| v.at(1.));
        let a = pulse(c.age, 0., c.skill.launch() * 0.84, c.skill.launch() + 0.09);
        if let Some(v) = trail {
            b.fire(10, |q| v.at(q), u * 0.028, self.ink, 0.75 * a);
        }
        b.glint(hand, vec2(0.22, -0.05) * u, self.ink.2, a);
        for i in 0..if self.elite { 22 } else { 10 } {
            let k = (c.age * 1.9 + noise(213 + i)).fract();
            let axis = Vec2::from_angle(noise(i + 401) * TAU + k * 0.76);
            let v = axis * u * (0.18 + 0.23 * noise(31 + i));
            b.spark(
                hand + v * (1. - k),
                -v * 0.08,
                u * 0.009,
                self.ink.2,
                (PI * k).sin() * a,
            );
        }
        match c.skill {
            Skill::Spear => self.thrust(c, b, hand, dt),
            Skill::Heal | Skill::Rally => {
                let source = if dt < 0. {
                    hand
                } else {
                    trail.map_or(hand, |v| v.1)
                };
                self.bless(c, b, source, dt);
            }
            _ => self.cut(c, b, dt),
        }
    }

    fn ground(self, c: &Cast, b: &mut Brush, dt: f32) {
        let u = c.tile;
        let ink = self.ink;
        let from = c.from + Vec2::Y * u * 0.4;
        let charge = pulse(c.age, 0., c.skill.launch() * 0.81, c.skill.contact() + 0.09);
        b.mist(from, Vec2::X * u * 0.72, 0.23, ink.1, charge * 0.36);
        for h in c.targets.iter().filter(|h| h.landed) {
            let foot = h.pos + Vec2::Y * u * 0.37;
            if c.skill.friendly() {
                let grow = ease((dt + 0.25) / 0.41);
                let fade = pulse(dt, -0.25, 0.04, 0.63);
                let r = if self.elite { 0.58 } else { 0.42 };
                b.bloom(foot, r * u, 0.16 * u, ink.1, 0.52 * fade);
                for sign in [-1., 1.] {
                    let line = |s: f32| {
                        let angle = sign * PI * s * grow + c.age * 1.32;
                        foot + Vec2::from_angle(angle)
                            * vec2(1., 0.31)
                            * r
                            * u
                            * (0.68 + 0.32 * grow)
                    };
                    b.fire(20, line, u * 0.025, ink, fade);
                    b.spark(line(1.), Vec2::ZERO, u * 0.021, ink.2, fade);
                }
                continue;
            }
            if dt < 0. {
                continue;
            }
            let d = h.pos - c.to;
            let mut age = dt;
            if d.length() > 0.5 * u && c.skill.is_sundering() {
                let g = c.skill.general().unwrap();
                let arrival = g.arrival(d.length() / u);
                age = c.age - arrival;
                let spread = arrival - g.impact;
                let far = ease(dt / spread);
                let near = ease(age / 0.19);
                let path = |s: f32| {
                    let q = near + (far - near) * s;
                    foot + d * (q - 1.) + d.perp() * (q * PI).sin() * (0.043 * (q * 17.).sin())
                };
                b.fire(18, path, u * 0.037, ink, 1. - near);
                b.glint(path(1.), d * 0.21, ink.2, 1. - near);
            }
            if age < 0. {
                continue;
            }
            b.mist(
                foot,
                Vec2::X * u * 0.48,
                0.29,
                ink.1,
                0.53 * (1. - ease(age / 0.41)),
            );
        }
    }

    // 初阶紧贴马首划过一道冷光。二阶向上挑起赤锋，第二道细刃滞后收束。
    fn cut(self, c: &Cast, b: &mut Brush, dt: f32) {
        if !c.targets.iter().any(|h| h.landed) {
            return;
        }
        let g = c.skill.general().unwrap();
        let u = c.tile;
        let sign = if c.to.x < c.from.x { -1. } else { 1. };
        let sweep = ease((c.age - g.release + 0.035) / (g.impact - g.release + 0.035));
        let length = if self.elite { 1.35 } else { 0.95 };
        let edge =
            |x: f32| c.to + vec2(sign * x * (0.67 - 0.54 * x), x * (0.97 + 0.19 * x)) * length * u;
        let head = sweep - 1. + 0.34 * ease(dt / 0.09);
        let tail = -1. + 1.34 * ease((dt + 0.049) / 0.34);
        let a = ease(sweep / 0.37) * (1. - ease((dt - 0.02) / 0.23));
        if a > 0. {
            let arc = |q: f32| edge(tail + (head - tail) * q);
            let breadth = if self.elite { 0.137 } else { 0.087 };
            for i in 0..if self.elite { 9 } else { 4 } {
                let offset = (0.025 + noise(i + 310) * breadth) * u;
                let line = |q: f32| {
                    let k = q * (0.76 + noise(i + 427) * 0.22);
                    arc(k) + vec2(-sign, 0.72) * offset * (PI * q).sin()
                };
                b.stroke(
                    22,
                    line,
                    u * 0.016,
                    if i % 2 == 0 { 0xff7040 } else { self.ink.2 },
                    a * 0.8,
                );
            }
            b.fire(30, arc, u * breadth, self.ink, a);
            b.glint(arc(1.), vec2(sign, 0.9) * u * 0.29, self.ink.2, a);
            if self.elite {
                let wake =
                    |q: f32| arc(q * 0.91) + vec2(-sign, 0.77) * u * (0.14 + 0.10 * (1. - q));
                b.fire(25, wake, 0.043 * u, GOLD, a * 0.87);
                for i in 0..34 {
                    let x = noise(i + 140);
                    let dir = vec2(-sign, noise(i + 125) * 1.5 - 0.5);
                    b.spark(
                        wake(x) + dir * noise(i + 611) * u * 0.23,
                        dir * u * 0.056,
                        u * 0.01,
                        GOLD.2,
                        a,
                    );
                }
            }
        }
        for h in c.targets.iter().filter(|h| h.landed) {
            let d = (h.pos - c.to) / u;
            let age = c.age - g.arrival(d.length());
            let axis = if d.length() < 0.5 {
                vec2(sign, 1.).normalize()
            } else {
                d.normalize()
            };
            self.contact(b, h.pos, axis, age, u, h.id);
        }
    }

    fn thrust(self, c: &Cast, b: &mut Brush, hand: Vec2, dt: f32) {
        if dt >= 0. && !c.targets.iter().any(|h| h.landed) {
            return;
        }
        let (u, d) = (c.tile, c.dir());
        let n = d.perp();
        let a = pulse(dt, -0.17, 0., 0.26);
        if a > 0. {
            let lead = ease((dt + 0.14) / 0.14);
            let tip = hand.lerp(c.to, lead) + d * u * 0.41 * ease(dt / 0.13);
            let tail = (hand - d * u * 0.63).lerp(tip, ease(dt / 0.26));
            // 枪缨的弧线沿矛杆收紧，二阶以两股螺旋枪劲夹住矛头。
            for side in [-1., 1.] {
                let silk = |q: f32| {
                    let swing = if self.elite {
                        (q * 7.2 - dt * 19.).sin() * 0.24
                    } else {
                        0.09 + 0.044 * (q * 5. + dt * 20.).sin()
                    };
                    tail.lerp(tip, q) + n * u * side * swing * (1. - q).sqrt()
                };
                b.fire(
                    26,
                    silk,
                    u * if self.elite { 0.05 } else { 0.022 },
                    FLAME,
                    a,
                );
            }
            b.fire(12, |q| tail.lerp(tip, q), u * 0.067, self.ink, a);
            b.gem(
                [
                    tip + d * u * 0.06,
                    tip + (-d * 0.33 + n * 0.069) * u,
                    tip - d * u * 0.20,
                    tip + (-d * 0.33 - n * 0.069) * u,
                ],
                self.ink,
                a,
            );
            if self.elite {
                let p = tail.lerp(tip, 0.49);
                for side in [-1., 1.] {
                    b.fire(
                        20,
                        |q| {
                            let angle = q * PI;
                            p + u
                                * (n * side * 0.28 * angle.sin()
                                    - d * (0.14 * angle.cos() + 0.055 * side * angle.sin()))
                        },
                        u * 0.032,
                        GOLD,
                        a,
                    );
                }
            }
        }
        self.contact(b, c.to, d, dt, u, 42);
    }

    fn contact(self, b: &mut Brush, p: Vec2, dir: Vec2, t: f32, u: f32, id: u32) {
        if !(0.0..0.49).contains(&t) {
            return;
        }
        let hot = 1. - ease(t / 0.155);
        let v = dir * u * if self.elite { 0.49 } else { 0.31 };
        b.glint(p, v, self.ink.2, hot);
        b.ray(p - v * 0.63, p + v, 0.038 * u, self.ink.2, hot);
        b.bloom(p, u * 0.27, u * 0.21, self.ink.1, hot * 0.72);
        for i in 0..if self.elite { 27 } else { 12 } {
            let j = 1500 + (id % 256) * 100 + i * 3;
            let k = t / (0.18 + noise(j) * 0.31);
            if k >= 1. {
                continue;
            }
            let r = noise(j + 1);
            let speed = if self.elite { 0.94 } else { 0.57 };
            let axis = Vec2::from_angle(TAU * noise(j + 2)) + dir * 0.62;
            let drift = axis * u * speed * (0.29 + 0.65 * r);
            let pos = p + drift * (1. - (1. - k).powi(3)) + Vec2::Y * u * k * k * 0.29;
            b.spark(
                pos,
                drift * 0.21 * (1. - k),
                u * (0.006 + 0.011 * r),
                if i % 3 == 0 { self.ink.2 } else { 0xffad48 },
                1. - k * k,
            );
        }
    }

    // 薄片两面的明度不同，中脉沿弧线变细。用作嫩叶、花瓣与鼓舞的旗尾。
    fn leaf(self, b: &mut Brush, p: Vec2, axis: Vec2, width: f32, bend: f32, a: f32) {
        if a < 0.005 {
            return;
        }
        let n = axis.perp().normalize_or_zero();
        let mid = |q: f32| p + axis * q + n * bend * (q * PI).sin();
        let rim = |q: f32| n * width * (PI * q).sin().max(0.).powf(0.76);
        let ink = self.ink;
        for side in [-1., 1.] {
            let bright = if side > 0. { ink.2 } else { ink.1 };
            for i in 0..8 {
                let x = i as f32 / 8.;
                let y = x + 0.125;
                let lo = mid(x);
                let hi = mid(y);
                b.facet(
                    [lo, lo + rim(x) * side, hi + rim(y) * side, hi],
                    [ink.0, bright, bright, ink.1],
                    [a * 0.56, a * 0.91, a * 0.91, a * 0.68],
                );
            }
        }
        b.stroke(12, mid, width * 0.22, ink.2, a);
    }

    fn bless(self, c: &Cast, b: &mut Brush, source: Vec2, dt: f32) {
        let u = c.tile;
        let heal = c.skill == Skill::Heal;
        let a = pulse(dt, -0.32, 0.01, 0.62);
        if a <= 0. {
            return;
        }
        for h in c.targets.iter().filter(|h| h.landed) {
            let p = h.pos;
            let seed = 19 * (h.id % 257);
            let k = ease((dt + 0.32) / 0.32);
            if p.distance(c.from) > 0.48 * u && dt < 0.16 {
                let near = ease((dt + 0.17) / 0.33);
                let path = |q: f32| {
                    let x = near + (k - near) * q;
                    source.lerp(p, x)
                        - Vec2::Y * u * (PI * x).sin() * if heal { 0.29 } else { 0.17 }
                };
                b.fire(24, path, u * 0.037, self.ink, a);
                b.glint(path(1.), vec2(0.14, -0.04) * u, self.ink.2, a);
                if self.elite {
                    b.stroke(
                        24,
                        |q| path(q) + Vec2::Y * u * 0.079 * (q * TAU - 5. * dt).sin(),
                        0.018 * u,
                        GOLD.2,
                        a,
                    );
                }
            }
            let foot = p + Vec2::Y * u * 0.35;
            let rise = ease((dt + 0.087) / 0.51);
            if heal {
                // 一阶嫩芽托起露珠，二阶以更宽的弧线依次展开五瓣。
                let open = ease((dt + 0.14) / 0.34);
                let bud = foot - Vec2::Y * u * (0.08 + 0.13 * rise);
                for side in [-1., 1.] {
                    let axis = vec2(side * (0.16 + 0.24 * open), -0.33 + 0.17 * open) * u;
                    self.leaf(b, bud, axis, 0.079 * u, side * u * 0.055, a);
                }
                if self.elite {
                    for i in -2..=2 {
                        let f = i as f32 * 0.5;
                        let theta = f * (0.43 + open * 0.72);
                        let axis = vec2(theta.sin(), -theta.cos()) * u * (0.62 - 0.12 * f.abs());
                        self.leaf(b, bud, axis, 0.089 * u, u * 0.078 * f, a * open);
                    }
                }
                let pearl = bud - Vec2::Y * u * (0.10 + 0.46 * rise);
                b.bloom(pearl, u * 0.21, u * 0.22, self.ink.1, a * 0.78);
                b.glint(pearl, vec2(0.18, 0.) * u, 0xfff8cd, a);
                b.spark(pearl, Vec2::ZERO, u * 0.034, self.ink.2, a);
            } else {
                // 号令沿剑锋送往友军，每队各升起一枚金翎，二阶向外展开一对副翎。
                let base = foot - Vec2::Y * u * (0.08 + 0.46 * rise);
                for side in [-1., 1.] {
                    let axis = vec2(side * 0.26, -0.20 - 0.09 * rise) * u;
                    self.leaf(b, base, axis, u * 0.042, -side * 0.033 * u, a);
                    if self.elite {
                        self.leaf(
                            b,
                            base - axis * 0.14 + Vec2::Y * u * 0.085,
                            axis * 1.48,
                            u * 0.043,
                            -side * 0.08 * u,
                            a,
                        );
                    }
                }
                b.glint(base, Vec2::Y * u * 0.25, self.ink.2, a);
            }
            for i in 0..if self.elite { 23 } else { 10 } {
                let r = noise(seed + 151 + i);
                let q = (dt + 0.145 - r * 0.19) / (0.32 + noise(seed + 90 + i) * 0.34);
                if !(0.0..1.).contains(&q) {
                    continue;
                }
                let x = TAU * noise(i + seed + 24) + q * 2.9;
                let point = foot
                    + vec2(
                        x.cos() * (0.28 + 0.17 * r),
                        0.096 * x.sin() - q * (0.56 + 0.42 * r),
                    ) * u;
                let v = vec2(-x.sin(), -1.) * u;
                let fade = (PI * q).sin() * a;
                if self.elite && i % 5 == 0 {
                    self.leaf(b, point, v * 0.12, u * 0.024, u * 0.012, fade);
                } else {
                    b.spark(point, v * 0.037, u * (0.009 + 0.012 * r), self.ink.2, fade);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hero_core::pack::{DirSource, Pack};

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn trio_promotion_effects() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let pack = Pack::load(&DirSource { root }).unwrap();
        for (id, line) in [
            ("crescent", Line::Guan),
            ("pierce", Line::Zhang),
            ("kind_heal", Line::Liu),
            ("rally_army", Line::Liu),
        ] {
            let skill = Skill::strategy(id).unwrap();
            let mut marks = std::collections::BTreeSet::new();
            let mut masters = 0;
            for class in pack
                .classes
                .values()
                .filter(|c| Line::of(&c.id) == Some(line))
            {
                assert!(Skill::Sweep.trio_art(class).is_none());
                let art = skill.trio_art(class);
                match class.tier {
                    1 | 2 => assert!(matches!(art, Some(TrioArt::Early(_)))),
                    3 => assert!(matches!(art, None | Some(TrioArt::Crest(_)))),
                    4 => {
                        assert!(matches!(art, Some(TrioArt::Master(_))));
                        masters += 1;
                    }
                    _ => unreachable!(),
                }
                let to = vec2(192., 96.);
                let cast = Cast {
                    rank: 4,
                    skill,
                    from: vec2(128., 96.),
                    to,
                    tile: 64.,
                    age: skill.contact() + 0.042,
                    targets: &[Target {
                        pos: to,
                        id: 2,
                        landed: true,
                    }],
                };
                let mut brush = Brush::new(None);
                // 不加载纹理时，核对各阶的几何轮廓也有区别，并检查顶点有效性。
                for ground in [true, false] {
                    if !art.is_some_and(TrioArt::standalone) {
                        if ground {
                            cast.ground(&mut brush);
                        } else {
                            cast.foreground(&mut brush, None);
                        }
                    }
                    if let Some(art) = art {
                        art.draw(&cast, &mut brush, ground, None);
                    }
                }
                brush.flush();
                assert_ne!(brush.signature, 0, "{id} {}", class.id);
                assert!(marks.insert(brush.signature), "{id} {}", class.id);
            }
            assert_eq!(masters, 2, "{id}");
            assert_eq!(marks.len(), 6, "{id}");
        }
    }
}
