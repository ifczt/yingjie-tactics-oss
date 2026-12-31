//! One cast has one clock, one centrepiece, and one contact per affected unit.
//! The renderer samples time directly, independently of the source atlas frame count.
use super::{
    brush::*,
    ease,
    particles::{noise, per_target, Emitter, Kind},
    pulse, Skill,
};
use macroquad::prelude::{vec2, Vec2};
use std::f32::consts::{PI, TAU};
mod campfire;
mod disguise;
mod dragon;
pub(crate) mod effekseer;
mod elements;
mod field;
mod hellfire;
mod phoenix;
mod red_cliffs;
mod rising_dragon;
use field::Art;
mod generals;
mod heraldry;
mod letter;
pub(crate) mod lighting;
mod mastery;
mod motes;
mod pass;
mod peerless;
mod rockfall;
mod sundering;
mod timing;
pub(crate) mod trio;
mod wake;
pub(crate) use generals::General;

// 波面和逐目标受击共用速度，按到主目标的欧氏距离计时。
const WAVE_PER_TILE: f32 = 0.115;
pub(crate) fn wave_delay(distance: f32) -> f32 {
    distance * WAVE_PER_TILE
}

#[derive(Clone, Copy)]
pub(crate) struct Trail(pub [Vec2; 9], pub Vec2);
impl Trail {
    pub fn at(&self, q: f32) -> Vec2 {
        let x = (1. - q.clamp(0., 1.)) * 8.;
        let i = (x as usize).min(7);
        self.0[i].lerp(self.0[i + 1], x - i as f32)
    }
}

mod heroes;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Form {
    Flame,
    Dragon,
    Blast,
    Wave,
    Whirlpool,
    Rock,
    Quake,
    Restore,
    Rally,
    Fear,
    Delusion,
    Officer(usize),
    Flank,
    Roar,
    Command,
    Peerless,
    Sundering,
    Pincer,
    LetterArrow,
    TwinArrows,
    Remount,
    WhiteHorse,
    Granary,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Spell {
    form: Form,
    power: u8,
    wide: bool,
}
impl Skill {
    // 仅盘龙按深度分两张图集。赤凤在敌阵后掠过，金凤、飞龙从前景出场。
    pub(crate) fn beast_sheet(self, ground: bool) -> Option<(&'static str, usize)> {
        match self {
            Self::Sweep if !ground => Some(("heroes/azure_dragon_head", 1)),
            Self::Rally if !ground => Some(("heroes/phoenix_gold", 8)),
            s if ground && s.general().is_some_and(|g| g.id == "art_zhou_yu") => {
                Some(("heroes/phoenix_red", 8))
            }
            s if s.is_rising_dragon() => Some((
                if ground {
                    "heroes/dragon_back"
                } else {
                    "heroes/dragon_front"
                },
                8,
            )),
            s if !ground && s.is_flying_dragon() => Some(("heroes/dragon_flight", 8)),
            _ => None,
        }
    }
    pub(crate) fn preload_beast(self, keys: &mut Vec<String>) {
        for ground in [true, false] {
            if let Some((key, _)) = self.beast_sheet(ground) {
                keys.push(key.into());
            }
        }
    }
    pub(crate) fn is_disguise(self) -> bool {
        matches!(
            self,
            Self::Spell(Spell {
                form: Form::Delusion,
                power: 3,
                ..
            })
        )
    }
    pub(crate) fn is_flying_dragon(self) -> bool {
        matches!(
            self,
            Self::Spell(Spell {
                form: Form::Dragon,
                wide: false,
                ..
            })
        )
    }
    pub(crate) fn is_rising_dragon(self) -> bool {
        matches!(
            self,
            Self::Spell(Spell {
                form: Form::Dragon,
                wide: true,
                ..
            })
        )
    }
    pub(crate) fn is_hellfire(self) -> bool {
        matches!(
            self,
            Self::Spell(Spell {
                form: Form::Flame,
                power: 4,
                ..
            })
        )
    }

    pub fn strategy(id: &str) -> Option<Self> {
        use Form::*;
        let (form, power) = match id.strip_prefix("great_").unwrap_or(id) {
            "pierce" => return Some(Self::Spear),
            "kind_heal" => return Some(Self::Heal),
            "rally_army" => return Some(Self::Rally),

            "blast" => (Blast, 3),
            "scorch" => (Flame, 1),
            "fire_dragon" => (Dragon, 2),
            "hellfire" => (Flame, 4),
            "torrent" => (Wave, 1),
            "whirlpool" => (Whirlpool, 2),
            "tsunami" => (Wave, 4),
            "rockfall" => (Rock, 1),
            "landslide" => (Rock, 3),
            "mudflow" => (Quake, 4),
            "aid" => (Restore, 1),
            "relief" => (Restore, 2),
            "resupply" => (Restore, 3),
            "revive" => (Restore, 4),
            "nurse" => (Restore, 5),
            "cure" => (Restore, 6),
            "cheer" => (Rally, 1),
            "encourage" => (Rally, 2),
            "inspire" => (Rally, 3),
            "harass" => (Fear, 1),
            "provoke" => (Fear, 2),
            "intimidate" => (Fear, 3),
            "false_report" => (Delusion, 1),
            "false_troops" => (Delusion, 2),
            "disguise" => (Delusion, 3),
            _ => (timing::GENERALS.iter().find(|g| g.id == id)?.form, 1),
        };
        Some(Self::Spell(Spell {
            form,
            power,
            wide: id.starts_with("great_")
                || id == "disguise"
                || matches!(form, Roar | Command | Peerless),
        }))
    }
    /// 通用计策的声音跟随实际招式。兵器专属技单独读取将领时间表。
    pub(crate) fn spell_sounds(self) -> Option<[&'static str; 4]> {
        use Form::*;
        let (cast, hit) = match self {
            Self::Heal => ("seal_cast", "restore"),
            Self::Rally => ("morale_call", "morale_rise"),
            Self::Spell(s) => match s.form {
                Flame if !s.wide && s.power == 1 => ("fire_spark", "fire_burst"),
                Flame | Dragon | Blast => ("fire_spark", "fire_roar"),
                Wave => ("wave_surge", "wave_break"),
                Whirlpool => ("wave_surge", "whirlpool"),
                Rock if !s.wide && s.power == 1 => ("stone_drop", "stone_crush"),
                Rock => ("stone_drop", "rock_slide"),
                Quake => ("wave_surge", "mud_wave"),
                Restore => (
                    "seal_cast",
                    if s.wide || s.power > 3 {
                        "restore"
                    } else {
                        "blessing"
                    },
                ),
                Rally => ("morale_call", "morale_rise"),
                Fear => ("hex_cast", "morale_break"),
                Delusion => ("hex_cast", "hex_bind"),
                _ => return None,
            },
            _ => return None,
        };
        Some(["spell_focus", cast, hit, "spell_fade"])
    }
    pub(crate) fn launch(self) -> f32 {
        match self {
            Self::Spell(_) => self.general().map_or(self.contact() * 0.52, |g| g.release),
            _ => self.contact(),
        }
    }
    // 横扫和破阵的挥出段从后撤最远的一帧开始，音效和受击仍用 contact。
    pub(crate) fn weapon_wind(self) -> f32 {
        self.contact() * 0.68
    }
    pub(crate) fn officer_motion(id: &str) -> Option<&'static General> {
        timing::GENERALS.iter().find(|g| g.officer == id)
    }
    pub fn contact(self) -> f32 {
        if let Some(g) = self.general() {
            return g.impact;
        }
        match self {
            Self::Sweep => 0.56,
            Self::Spear => 0.48,
            Self::Heal => 0.66,
            Self::Rally => 0.75,
            Self::Spell(s) => 0.56 + s.power as f32 * 0.045 + if s.wide { 0.08 } else { 0. },
        }
    }
    pub fn life(self) -> f32 {
        if let Some(g) = self.general() {
            return g.life;
        }
        match self {
            Self::Sweep => 1.42,
            Self::Spear => 1.18,
            _ => self.contact() + 0.82,
        }
    }
    fn palette(self) -> Palette {
        use Form::*;
        match self {
            Self::Sweep => JADE,
            Self::Spear => FLAME,
            Self::Heal => LEAF,
            Self::Rally => GOLD,
            Self::Spell(s) => match s.form {
                Flame | Dragon | Blast => FLAME,
                Wave | Whirlpool => TIDE,
                Rock | Quake => EARTH,
                Restore => LEAF,
                Rally => GOLD,
                Delusion => VIOLET,
                Fear => Palette(0x300624, 0xdb3673, 0xffccba),
                Officer(i) => timing::ARTS[i].0.palette(i),
                Flank => Palette(0x042346, 0x32baff, 0xe3fcff),
                Roar => BLOOD,
                Command => GOLD,
                Sundering => Palette(0x35071a, 0xff4015, 0xffebb0),
                Peerless => Palette(0x350022, 0xff2040, 0xffdc88),
                Pincer => Palette(0x3d0e22, 0xff5431, 0xffdd83),
                LetterArrow => Palette(0x402010, 0xf69b34, 0xfff3c0),
                TwinArrows => Palette(0x203919, 0x93ea49, 0xfcffae),
                WhiteHorse => Palette(0x113468, 0x50c9ff, 0xf5ffff),
                Granary => Palette(0x084842, 0x49efad, 0xfff3a5),
                Remount => Palette(0x40203d, 0xff9f49, 0xffedac),
            },
        }
    }
    fn debris(self) -> Kind {
        use Form::*;
        match self {
            Self::Heal => Kind::Petal,
            Self::Rally => Kind::Feather,
            Self::Sweep => Kind::Leaf,
            Self::Spear => Kind::Ember,
            Self::Spell(s) => match s.form {
                Flame | Dragon | Blast => Kind::Ember,
                Wave | Whirlpool => Kind::Drop,
                Rock | Quake => Kind::Stone,
                Restore => Kind::Petal,
                Rally => Kind::Feather,
                Delusion | Fear | LetterArrow => Kind::Glyph,
                Officer(i) => timing::ARTS[i].0.debris(),
                Flank | WhiteHorse | TwinArrows => Kind::Feather,
                Granary | Remount => Kind::Leaf,
                Pincer => Kind::Ember,
                Roar | Command | Peerless | Sundering => Kind::Ember,
            },
        }
    }
    fn friendly(self) -> bool {
        if let Self::Spell(Spell {
            form: Form::Officer(i),
            ..
        }) = self
        {
            return timing::ARTS[i].1;
        }
        matches!(
            self,
            Self::Heal
                | Self::Rally
                | Self::Spell(Spell {
                    form: Form::Restore | Form::Rally | Form::Remount | Form::Granary,
                    ..
                })
        )
    }
}
#[derive(Clone, Copy)]
pub struct Target {
    pub pos: Vec2,
    pub landed: bool,
    pub id: u32,
}
pub struct Cast<'a> {
    pub rank: usize,
    pub skill: Skill,
    pub from: Vec2,
    pub to: Vec2,
    pub tile: f32,
    pub age: f32,
    pub targets: &'a [Target],
}
impl Cast<'_> {
    // 直接从目标脚下起势。保留施法动作，避开通用弹道与旧的中心纹样。
    fn summon(&self, b: &mut Brush, ground: bool) -> bool {
        let draw = if self.skill.is_rising_dragon() {
            Self::rising_dragon
        } else if self.skill.is_flying_dragon() {
            Self::flying_dragon
        } else if self.skill.is_hellfire() {
            Self::hellfire
        } else if self.skill.is_disguise() {
            Self::disguise
        } else {
            return false;
        };
        if self.targets.iter().any(|h| h.landed) {
            draw(self, b, ground);
        }
        true
    }
    fn dir(&self) -> Vec2 {
        (self.to - self.from).try_normalize().unwrap_or(Vec2::X)
    }
    fn centre(&self) -> Vec2 {
        if self.skill != Skill::Rally && self.skill.friendly() && self.targets.len() > 1 {
            self.from
        } else {
            self.to
        }
    }
    // 释放前引气，命中时阵纹外扩。地表层始终在人物脚下。
    pub fn ground(&self, b: &mut Brush) {
        if self.age <= 0. || self.age >= self.skill.life() {
            return;
        }
        if let Some(lamp) = self.skill.lamp(
            self.from,
            self.to,
            self.tile,
            self.age,
            self.targets.iter().any(|v| v.landed),
        ) {
            lamp.ground(b);
        }
        if self.skill.is_rockfall() {
            self.insignia(b);
            self.rock_shadows(b);
            return;
        }
        if self.skill == Skill::Heal && self.targets.iter().any(|h| h.landed) {
            self.blessing(b);
        }
        if self.skill == Skill::Rally && self.targets.iter().any(|h| h.landed) {
            self.rally_phoenix(b, true);
        }
        if self.summon(b, true) {
            self.insignia(b);
            return;
        }
        self.surface_response(b);
        self.insignia(b);
        if let Some(g) = self.skill.general() {
            return self.general_ground(b, g);
        }
        let (u, t, c) = (self.tile, self.age, self.skill.palette());
        let dt = t - self.skill.contact();
        let launch = pulse(
            t,
            0.,
            self.skill.contact() * 0.65,
            self.skill.contact() + 0.12,
        );
        let caster = self.from + Vec2::Y * u * 0.4;
        b.glow(caster, u * 0.91, u * 0.39, c.0, 0.85 * launch);
        b.ring(
            caster,
            u * (0.78 - ease(t / self.skill.contact()) * 0.37),
            0.44,
            c,
            launch,
            -t * 4.2,
        );
        if self.skill == Skill::Sweep {
            if dt >= 0. && self.targets.iter().any(|h| h.landed) {
                let r = u * (dt / WAVE_PER_TILE).min(1.74);
                let a = pulse(dt, 0., 0.055, 0.39);
                let o = self.to;
                b.glow(o, r * 1.1, r, c.0, 0.46 * a);
                b.ring(o, r, 1., c, 0.48 * a, t * 5.1);
            }
            return;
        }
        let fade = pulse(dt, -0.21, 0.06, 0.66);
        if fade == 0. || !self.targets.iter().any(|h| h.landed) {
            return;
        }
        // 大漩涡的主浪置于人物下层，前景只保留浪尖与水花。
        if let Skill::Spell(s) = self.skill {
            if s.form == Form::Whirlpool {
                let width = u * if s.wide { 2.04 } else { 1.38 };
                b.seal(41, self.to + Vec2::Y * u * 0.23, width, -dt * 5.8, fade);
            }
        }
        for h in self.targets.iter().filter(|v| v.landed) {
            let p = h.pos + Vec2::Y * u * 0.39;
            let r = (0.24 + 0.41 * ease((dt + 0.19) / 0.46)) * u;
            b.glow(p, r * 1.41, r * 0.68, c.0, fade * 0.84);
            if self.skill.friendly() {
                b.ring(p, r, 0.4, c, fade, t * 2.56);
            } else {
                b.glow(p, r, r * 0.58, c.1, 0.54 * fade);
            }
        }
        if let Skill::Spell(s) = self.skill {
            if matches!(s.form, Form::Rock | Form::Quake | Form::Blast) && dt >= 0. {
                let o = self.to + Vec2::Y * u * 0.35;
                let r = u * ease(dt / 0.22) * (if s.wide { 1.48 } else { 0.91 });
                for i in 0..11 {
                    let a = i as f32 * 2.4;
                    let d = Vec2::from_angle(a) * vec2(1., 0.61);
                    let crack = |x: f32| {
                        o + r * (d * x * (0.6 + noise(i) * 0.55) + d.perp() * (x * a).sin() * 0.07)
                    };
                    b.stroke(8, crack, u * 0.064, 0x190d1e, fade);
                    b.stroke(8, crack, u * 0.017, c.2, fade);
                }
            }
        }
    }
    pub fn foreground(&self, b: &mut Brush, trail: Option<Trail>) {
        let (u, t, c) = (self.tile, self.age, self.skill.palette());
        let dt = t - self.skill.contact();
        if t <= 0. || t >= self.skill.life() {
            return;
        }
        self.flourish(b, trail);
        if self.skill == Skill::Rally && self.targets.iter().any(|h| h.landed) {
            self.rally_phoenix(b, false);
        }
        if let Some(g) = self.skill.general() {
            return self.general_foreground(b, trail, g);
        }
        if matches!(self.skill, Skill::Sweep | Skill::Spear) {
            self.weapon(b, trail);
            return;
        }
        let hand = trail.map(|v| v.at(1.));
        let wind = if let Some(tip) = hand {
            let a = pulse(dt, -0.52, -0.04, 0.23);
            b.star(tip, u * 0.32, c, a, t * 5.2);
            if self.skill == Skill::Rally {
                b.fire(15, |s| trail.unwrap().at(s), u * 0.042, c, a * 0.65);
            }
            a
        } else {
            pulse(t, 0., 0.27, 0.48)
        };
        if wind > 0. {
            let o = hand.unwrap_or(self.from - Vec2::Y * u * 0.31);
            for i in 0..10 {
                let a = i as f32 * 2.4 + t * 2.;
                let r = (1. - ease(t / 0.39)) * (0.48 + noise(i) * 0.48);
                b.ray(
                    o + Vec2::from_angle(a) * r * u,
                    o + Vec2::from_angle(a) * r * u * 0.63,
                    u * 0.021,
                    c.2,
                    wind,
                );
            }
            b.star(o, u * 0.44, c, wind, t * 4.);
        }
        let show = self.targets.iter().any(|h| h.landed);
        let hand = if matches!(self.skill, Skill::Spell(_)) && t >= self.skill.launch() {
            trail.map(|e| e.1)
        } else {
            hand
        };
        if self.skill.is_rockfall() {
            self.falling_rocks(b);
            return;
        }
        if self.summon(b, false) {
            return;
        }
        // 单一主图配合逐目标分支，失败和零收益目标只留消散的引线。
        if self.skill.friendly() {
            for h in self.targets {
                self.link(b, h, hand);
            }
        } else {
            let target = Target {
                pos: self.to,
                landed: show,
                id: 7,
            };
            self.link(b, &target, hand);
        }
        if !show {
            return;
        }
        if let Skill::Spell(s) = self.skill {
            self.element(b, s);
        }
        if dt < 0. {
            return;
        }
        let m = self.targets.len();
        for h in self.targets.iter().filter(|v| v.landed) {
            let v = h.pos;
            let strength = pulse(dt, -0.04, 0.048, 0.41);
            if self.skill.friendly() {
                let feet = v + Vec2::Y * u * 0.37;
                for i in 0..5 {
                    let x = (i as f32 - 2.) * 0.16;
                    let base = feet + Vec2::X * u * x;
                    let scale = 1. - x.abs();
                    let p = base - Vec2::Y * u * (0.45 + ease(dt / 0.51) * 0.98) * scale;
                    b.ray(base, p, u * 0.112, c.1, strength * 0.6);
                    b.ray(base, p, u * 0.022, c.2, strength);
                }
                b.star(
                    v + vec2(0.23, 0.12 - dt * 0.81) * u,
                    u * 0.29,
                    c,
                    strength,
                    dt,
                );
            } else {
                b.star(
                    v,
                    u * if m > 1 { 0.34 } else { 0.43 },
                    c,
                    strength,
                    0.48 + dt * 1.7,
                );
            }
            Emitter {
                kind: self.skill.debris(),
                color: c,
                at: v,
                axis: (v - self.from).normalize_or_zero(),
                tile: u,
                seed: h.id * 133 + 9,
                count: per_target(m),
                life: 0.78,
            }
            .draw(b, dt);
        }
    }
    fn link(&self, b: &mut Brush, h: &Target, hand: Option<Vec2>) {
        let (u, t, c) = (self.tile, self.age, self.skill.palette());
        let dt = t - self.skill.contact();
        if t < 0.18 || dt > 0.19 {
            return;
        }
        let dir = (h.pos - self.from).normalize_or_zero();
        let a = hand.unwrap_or(self.from + dir * u * 0.2 - Vec2::Y * u * 0.23);
        let start = if matches!(self.skill, Skill::Spell(_)) {
            self.skill.launch()
        } else {
            0.18
        };
        let k = ((t - start) / (self.skill.contact() - start)).clamp(0., 1.);
        let fade = pulse(
            t,
            start,
            start + (self.skill.contact() - start) * 0.33,
            self.skill.contact() + if h.landed { 0.17 } else { -0.10 },
        );
        let path = |s: f32| self.link_point(a, h, s);
        let tip = path(k);
        let trail = |s: f32| path((k - (1. - s) * 0.56).max(0.));
        b.stroke(21, trail, u * 0.092, c.1, fade * 0.65);
        b.stroke(21, trail, u * 0.021, c.2, fade);
        b.star(tip, u * 0.22, c, fade, k * 3.);
    }
    fn link_point(&self, a: Vec2, h: &Target, s: f32) -> Vec2 {
        let arc = vec2(
            (noise(h.id) - 0.5) * 0.31,
            -0.58 - a.distance(h.pos) / self.tile * 0.085,
        ) * self.tile;
        a.lerp(h.pos, s) + arc * (s * PI).sin()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "local-campaign")]
    use std::collections::BTreeSet;
    // Read the actual Chinese catalogue so a typo in an effect id cannot drop silently.
    #[cfg(feature = "local-campaign")]
    #[test]
    fn catalogue_is_animated_from_release_through_contact() {
        let catalog = include_str!("../../../../中文剧本/base/rules/strategies.toml");
        let ids = catalog
            .lines()
            .filter_map(|line| line.strip_prefix("id = \"")?.strip_suffix('"'))
            .collect::<Vec<_>>();
        assert!(ids.len() >= 41);
        let skills = ids
            .iter()
            .map(|&id| Skill::strategy(id).unwrap_or_else(|| panic!("计策缺少演出 {id}")));
        let mut b = Brush::new(None);
        let mut frames = 0;
        for skill in skills {
            let mut phases = BTreeSet::new();
            for rank in 0..=4 {
                let mut unique = BTreeSet::new();
                let mut previous = None;
                let duration = (skill.life() * 60.).ceil() as usize;
                let targets = [
                    Target {
                        pos: vec2(221., 116.),
                        id: 5,
                        landed: true,
                    },
                    Target {
                        pos: vec2(260., 116.),
                        id: 23,
                        landed: true,
                    },
                ];
                for i in 1..duration {
                    let cast = Cast {
                        rank,
                        skill,
                        from: vec2(143., 116.),
                        to: targets[0].pos,
                        tile: 39.,
                        age: i as f32 / 60.,
                        targets: &targets,
                    };
                    b.signature = 0;
                    cast.ground(&mut b);
                    cast.foreground(&mut b, None);
                    b.flush();
                    let sig = b.signature;
                    if i == (skill.launch() * 60.).round() as usize {
                        assert!(
                            phases.insert(sig),
                            "{skill:?} 第 {} 阶起手没有变化",
                            rank + 1
                        );
                    }
                    if cast.age > 0.06 && cast.age < skill.contact() + 0.40 {
                        assert_ne!(sig, 0, "{skill:?} 第 {i} 帧空白");
                        assert_ne!(previous, Some(sig), "{skill:?} 第 {i} 帧停滞");
                    }
                    unique.insert(sig);
                    previous = Some(sig);
                    frames += 1;
                }
                assert!(
                    unique.len() >= duration * 4 / 5,
                    "{skill:?} 采样不足 {}",
                    unique.len()
                );
                let mut missed = targets;
                for h in &mut missed {
                    h.landed = false
                }
                let miss = Cast {
                    skill,
                    from: vec2(200., 100.),
                    to: targets[0].pos,
                    tile: 39.,
                    age: skill.contact() + 0.18,
                    rank,
                    targets: &missed,
                };
                b.signature = 0;
                miss.flourish(&mut b, None);
                b.flush();
                assert_eq!(b.signature, 0, "{skill:?} 落空仍出现进阶命中效果");
                let end = Cast {
                    age: skill.life(),
                    targets: &targets,
                    ..miss
                };
                end.ground(&mut b);
                end.foreground(&mut b, None);
                b.flush();
                assert_eq!(b.signature, 0, "{skill:?} 收招后粒子残留");
            }
            assert_eq!(phases.len(), 5);
        }
        println!("{} 条计策五个军阶共采样 {frames} 帧", ids.len());
    }

    #[test]
    fn summon_atlas_passes_match_skills() {
        for (id, back, front, cols) in [
            (
                "great_fire_dragon",
                Some("heroes/dragon_back"),
                Some("heroes/dragon_front"),
                8,
            ),
            ("fire_dragon", None, Some("heroes/dragon_flight"), 8),
            ("rally_army", None, Some("heroes/phoenix_gold"), 8),
            ("art_zhou_yu", Some("heroes/phoenix_red"), None, 8),
            ("scorch", None, None, 0),
        ] {
            let skill = Skill::strategy(id).unwrap();
            assert_eq!(skill.beast_sheet(true), back.map(|key| (key, cols)), "{id}");
            assert_eq!(
                skill.beast_sheet(false),
                front.map(|key| (key, cols)),
                "{id}"
            );
        }
    }

    #[test]
    fn failed_cast_keeps_no_hit_particles() {
        for id in [
            "great_torrent",
            "fire_dragon",
            "great_fire_dragon",
            "hellfire",
            "rally_army",
            "kind_heal",
            "disguise",
            "rockfall",
        ] {
            let skill = Skill::strategy(id).unwrap();
            let mut b = Brush::new(None);
            let cast = Cast {
                rank: 0,
                skill,
                from: vec2(120., 180.),
                to: vec2(215., 178.),
                tile: 41.,
                age: skill.contact() + 0.21,
                targets: &[Target {
                    pos: vec2(215., 178.),
                    id: 0,
                    landed: false,
                }],
            };
            cast.ground(&mut b);
            cast.foreground(&mut b, None);
            b.flush();
            assert_eq!(b.signature, 0, "失败不播放命中 {id}");
        }
    }
}
