//! 三阶沿用原演出，第二专精先亮出本门纹样。终阶接管地面与前景，
//! 剑尖轨迹、命中停顿和兵力结算仍由战场的同一个时钟驱动。
use super::*;
mod arms;
mod court;
use Way::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Way {
    Dragon,
    Marshal,
    Tiger,
    Iron,
    Sage,
    Emperor,
}

#[derive(Clone, Copy)]
pub(crate) enum TrioArt {
    Early(EarlyArt),
    Crest(Way),
    Master(Way),
}

impl Skill {
    pub(crate) fn trio_art(self, class: &ClassDef) -> Option<TrioArt> {
        if class.tier < 3 {
            return self.early_art(class).map(TrioArt::Early);
        }
        let id = class.id.strip_suffix("_master").unwrap_or(&class.id);
        let path = match (id, self) {
            ("azure_dragon_storm", s) if s.is_sundering() => Dragon,
            ("azure_dragon_wall", s) if s.is_sundering() => Marshal,
            ("serpent_guard_fury", Skill::Spear) => Tiger,
            ("serpent_guard_iron", Skill::Spear) => Iron,
            ("benevolent_guard_sage", Skill::Heal | Skill::Rally) => Sage,
            ("benevolent_guard_banner", Skill::Heal | Skill::Rally) => Emperor,
            _ => return None,
        };
        match (class.tier, path) {
            (4, _) => Some(TrioArt::Master(path)),
            (3, Marshal | Iron | Emperor) => Some(TrioArt::Crest(path)),
            _ => None,
        }
    }
    pub(crate) fn preload_cast(self, class: Option<&ClassDef>, keys: &mut Vec<String>) {
        if let Some(TrioArt::Master(path)) = class.and_then(|c| self.trio_art(c)) {
            for key in [
                Some(path.portrait()),
                path.sheet(self),
                (path == Marshal).then_some(EMBLEMS),
            ]
            .into_iter()
            .flatten()
            {
                if !keys.iter().any(|v| v == key) {
                    keys.push(key.to_owned());
                }
            }
        } else {
            self.preload_beast(keys);
        }
    }
}

impl TrioArt {
    pub(crate) fn spear_trail(self) -> (Palette, f32, bool) {
        match self {
            Self::Early(art) => (art.ink, if art.elite { 0.84 } else { 0.64 }, false),
            Self::Master(path) => (path.ink(), 1.1, path == Iron),
            Self::Crest(_) => (FLAME, 1., false),
        }
    }

    pub(crate) fn standalone(self) -> bool {
        !matches!(self, Self::Crest(_))
    }
    pub(crate) fn light(self, mut lamp: lighting::Lamp) -> lighting::Lamp {
        match self {
            Self::Early(art) => return art.light(lamp),
            Self::Master(path) => {
                lamp.rgb = path.ink().1;
                lamp.radius *= 1.16;
            }
            Self::Crest(_) => {}
        }
        lamp
    }
    pub(crate) fn bind(
        self,
        b: &mut Brush,
        media: &crate::assets::Media,
        skill: Skill,
        ground: bool,
    ) {
        if let Self::Master(path) = self {
            b.portrait = if ground {
                media.texture(path.portrait())
            } else {
                None
            };
            b.beast_sheet = path
                .sheet(skill)
                .and_then(|key| media.texture(key))
                .map(|t| (t, 8));
            if path == Marshal {
                b.emblems = media.texture(EMBLEMS);
            }
        }
    }
    pub(crate) fn draw(self, c: &Cast, b: &mut Brush, ground: bool, trail: Option<Trail>) {
        if c.age <= 0. || c.age >= c.skill.life() {
            return;
        }
        let path = match self {
            Self::Early(art) => return art.draw(c, b, ground, trail),
            Self::Crest(way) => return way.crest(c, b, ground),
            Self::Master(way) => way,
        };
        let dt = c.age - c.skill.contact();
        let u = c.tile;
        let ink = path.ink();
        let wind = c.skill.launch();
        let charge = pulse(c.age, 0., wind * 0.79, wind + 0.095);
        let p = c.from + Vec2::Y * u * 0.41;
        let tip = trail.map_or(c.from + c.dir() * u * 0.42, |v| v.at(1.));
        if ground {
            b.mist(p, Vec2::X * u * 1.75, 0.34, ink.0, charge);
            orbit(b, p, u * 0.91, 0.31, c.age * 1.9, ink, charge);
            path.reveal(c, b);
        } else if charge > 0. {
            if let Some(t) = trail {
                b.fire(14, |x| t.at(x), 0.052 * u, ink, charge);
            }
            b.star(tip, 0.29 * u, ink, charge, c.age * 3.8);
            for i in 0..35 {
                let r = noise(i + 70);
                let q = (noise(i + 6) + c.age * 1.88).fract();
                let d = Vec2::from_angle(2.4 * i as f32 + q * 1.24);
                let v = d * u * (0.32 + r * 0.55);
                b.spark(
                    tip + v * (1. - q),
                    -v * 0.116,
                    u * (0.007 + 0.008 * r),
                    ink.2,
                    charge * (q * PI).sin(),
                );
            }
        }
        // 突刺的实际命中队列直到接触才填入。先画举矛，不提前炸出命中光。
        if !c.targets.iter().any(|h| h.landed) && !(dt < 0. && c.skill == Skill::Spear) {
            return;
        }
        match path {
            Dragon | Marshal => path.guan(c, b, ground, trail),
            Tiger | Iron => path.zhang(c, b, ground, tip),
            Sage | Emperor => path.liu(c, b, ground, tip),
        }
    }
}

impl Way {
    fn portrait(self) -> &'static str {
        match self {
            Dragon | Marshal => GUAN_PORTRAIT,
            Tiger | Iron => "portraits/remaster_b/full/002",
            Sage | Emperor => "portraits/remaster_b/full/000",
        }
    }
    fn sheet(self, skill: Skill) -> Option<&'static str> {
        match self {
            Dragon => Some("heroes/dragon_flight"),
            Sage if skill == Skill::Rally => Some("heroes/phoenix_red"),
            _ => None,
        }
    }
    fn ink(self) -> Palette {
        match self {
            Dragon => Palette(0x640519, 0xff4b08, 0xffed8f),
            Marshal => Palette(0x112361, 0x338aff, 0xb9ffff),
            Tiger => Palette(0x7a1512, 0xff8517, 0xffedab),
            Iron => Palette(0x112455, 0x44d7ff, 0xecffff),
            Sage => Palette(0x024141, 0x15e8b5, 0xf5ffba),
            Emperor => Palette(0x3a0c66, 0xc873ff, 0xffecac),
        }
    }
    fn crest(self, c: &Cast, b: &mut Brush, ground: bool) {
        let u = c.tile;
        let t = c.age;
        let a = pulse(t, 0., c.skill.launch() * 0.74, c.skill.contact() + 0.21);
        if a < 0.005 {
            return;
        }
        let sign = if c.to.x < c.from.x { -1. } else { 1. };
        let back = c.from + vec2(-0.74 * sign, -0.16) * u;
        if ground {
            let (id, size) = match self {
                Marshal => (62, 1.09),
                Iron => (31, 1.26),
                _ => (52, 1.13),
            };
            let center = back - Vec2::Y * 0.19 * u * a;
            orbit(
                b,
                center,
                size * u * 0.66,
                1.,
                t * 1.7,
                self.ink(),
                a * 0.88,
            );
            b.seal(id, center, size * u * (0.68 + 0.32 * a), -sign * 0.09, a);
        } else {
            for dir in [-1., 1.] {
                b.fire(
                    26,
                    |q| {
                        back.lerp(c.from + Vec2::Y * u * 0.4, q)
                            + vec2(dir * sign, 0.6) * u * 0.29 * (q * PI).sin()
                    },
                    u * 0.032,
                    self.ink(),
                    a,
                );
            }
        }
    }

    // 身后掠过本人的眉眼，卷轴消散的时间与各招发力点对齐。六路各有主色。
    fn reveal(self, c: &Cast, b: &mut Brush) {
        let u = c.tile;
        let duration = if c.skill == Skill::Spear { 0.8 } else { 1. };
        let time = c.age / (c.skill.launch() * duration);
        let open = ease((time - 0.015) / 0.38);
        let burn = ease((time - 0.69) / 0.33);
        let a = open * (1. - burn);
        if a < 0.004 {
            return;
        }
        let sign = if c.to.x < c.from.x { -1. } else { 1. };
        let side = vec2(sign, 1.);
        let ink = self.ink();
        let mid = if c.skill == Skill::Rally {
            // 常见阵型中施术者正上方站着另一名友军，给眉眼预留相邻一格。
            c.from + Vec2::X * sign * 0.98 * u
        } else {
            c.from.lerp(c.to, 0.46)
        };
        let center = mid + side * vec2(-0.21 + 0.3 * time, -1.05) * u;
        let size = side * vec2(6.06, 2.2) * u * (0.92 + 0.08 * time);
        let point = |x: f32, y: f32| center + size * vec2(x - 0.5, (y - (x - 0.5) * 0.46) * 0.5);
        let (family, cool, eye) = match self {
            Dragon | Marshal => (0, self == Marshal, 0.432),
            Tiger | Iron => (1, self == Iron, 0.467),
            Sage | Emperor => (2, self == Emperor, 0.474),
        };
        b.vapour(center, vec2(sign, -0.09) * 3.84 * u, 0.36, ink.0, a);
        b.paint_ink(|w| w.champion(center, size, open, burn, a, family, cool));
        for i in 0..12 {
            let s = if i % 2 == 0 { 1. } else { -1. };
            let r = noise(i + 423);
            let path = |q: f32| {
                let x = 0.48 + (q - 0.5) * open * (0.75 + 0.44 * r) + 0.28 * burn;
                point(
                    x,
                    s * (0.38 + 0.43 * r - 1.04 * (x - 0.5).powi(2)
                        + 0.12 * (q * 6. + c.age * 7. + r * 4.).sin()),
                )
            };
            b.stroke(
                29,
                path,
                u * (0.011 + r * 0.026),
                if i % 3 == 1 { GOLD.2 } else { ink.1 },
                a * 0.82,
            );
            let x = (time * 1.77 + noise(31 + i)).fract();
            b.spark(
                path(x),
                side * vec2(0.164, -0.027) * u,
                u * 0.013,
                GOLD.2,
                a * (x * PI).sin(),
            );
        }
        let shine = pulse(time, 0.28, 0.61, 0.84);
        let p = point(eye, 0.46 * (eye - 0.5));
        b.glint(p, side * vec2(0.83, -0.067) * u, ink.1, shine * 0.76);
        b.glint(p, side * vec2(0.25, -0.021) * u, GOLD.2, shine * 0.91);
        for i in 0..80 {
            let x = (noise(313 + i) + time * 0.47).fract();
            let y = (noise(700 + i) - 0.5) * 1.75;
            let v = side * vec2(0.09 + noise(i) * 0.32, -0.027 - y * 0.052) * u;
            let fade = (x * PI).sin() * a * (0.21 + 0.79 * ease(y.abs() * 2.));
            b.spark(
                point(x, y),
                v * 0.5,
                u * 0.01,
                if i % 3 == 0 { ink.2 } else { GOLD.1 },
                fade,
            );
        }
    }
}

// 镶边轨道由内外两弧组成，菱形金片始终切着椭圆转动。
fn orbit(b: &mut Brush, p: Vec2, r: f32, aspect: f32, t: f32, ink: Palette, a: f32) {
    if a < 0.005 || r < 1. {
        return;
    }
    let at = |phi: f32| Vec2::from_angle(phi) * vec2(1., aspect) * r;
    b.ring(p, r, aspect, ink, a * 0.76, t);
    for i in 0..12 {
        let x = t + i as f32 * TAU / 12.;
        let d = at(x);
        let n = at(x + PI * 0.5);
        let v = p + d * 1.13;
        b.gem(
            [v + d * 0.083, v + n * 0.043, v - d * 0.086, v - n * 0.043],
            GOLD,
            a,
        );
        b.stroke(
            8,
            |s| p + at(x + 0.07 + s * 0.38) * 1.13,
            r * 0.016,
            GOLD.2,
            a,
        );
        if i % 3 == 0 {
            b.spark(v, Vec2::ZERO, r * 0.022, ink.2, a);
        }
    }
}

// 按粒子自身的出生时刻计算速度、重力、旋转和拖尾。
fn scatter(
    b: &mut Brush,
    p: Vec2,
    axis: Vec2,
    r: f32,
    t: f32,
    ink: Palette,
    seed: u32,
    count: u32,
) {
    if !(0.0..0.76).contains(&t) {
        return;
    }
    for i in 0..count {
        let j = seed.wrapping_add(i * 7);
        let d = noise(j);
        let k = (t - 0.062 * noise(j + 1)) / (0.26 + 0.42 * d);
        if !(0.0..1.).contains(&k) {
            continue;
        }
        let a = (1. - k * k) * ease(k * 16.);
        let v = (Vec2::from_angle(noise(j + 2) * TAU) + axis) * r * (0.24 + 0.95 * noise(j + 3));
        let pos = p + v * (1. - (1. - k).powi(3)) + Vec2::Y * r * k * k * 0.63;
        let drift = v * (1. - k).powi(2) * 0.24 + Vec2::Y * r * k * 0.038;
        if i % 4 == 0 {
            let x = Vec2::from_angle(k * 8. + i as f32) * r * 0.052;
            let y = x.perp() * 0.35 * (k * 11. + i as f32).cos();
            b.gem([pos + x, pos + y, pos - x, pos - y], GOLD, a);
        } else {
            b.spark(
                pos,
                drift,
                r * (0.006 + 0.009 * d),
                if i % 3 == 0 { GOLD.2 } else { ink.1 },
                a,
            );
        }
    }
}
