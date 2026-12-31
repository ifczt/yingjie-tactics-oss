//! 战场武将。与 dev/poses/render.cjs 共享格序，逐帧读取刃尖，所有帧共用脚底定位点。
use super::{anim::UnitView, sprites::Pose, *};
use crate::models::{Member, Models};
use crate::performance::{breath, Skill};
mod fittings;
mod gear;
pub(super) use gear::{ARMOR, GUARDS};
pub(crate) mod ceremony;
mod mounts;
mod outfit;
mod tips;

const SIZE: Vec2 = vec2(256., 208.);
const FEET: Vec2 = vec2(116., 188.);
const PIXELS: f32 = 128.;
const RALLY: &str = "heroes/liu_rally";

/// 按回放此刻的兵种选整套动作。入场、普攻和计策共用同一优先级。
pub(super) struct FieldArt<'a> {
    pub sprite: &'a str,
    uniform: &'a str,
    pub tier: u8,
    pub officer: Option<Officer>,
    pub named: Option<&'a Member>,
}

impl FieldArt<'_> {
    pub fn troop_sprite(&self) -> &str {
        self.uniform
    }
    pub fn troop(&self) -> bool {
        self.officer.is_none() && self.named.is_none()
    }
    // 三英的旧动作表只画了本人原始兵种，不能盖住转职后选中的专用图。
    pub fn legacy_hero(&self) -> Option<crate::performance::Hero> {
        let member = self
            .named
            .filter(|m| m.battle.as_deref() == Some(self.sprite))?;
        crate::performance::Hero::from_model(&member.model)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Officer {
    Liu,
    Guan,
    Zhang,
    Hua,
    Gongsun,
    Tao,
    Hou,
    Wei,
    LiSu,
    Song,
    LuBu,
    ZhangLiao,
    ZhangHe,
    Cao,
    Field(usize),
}
pub(super) struct Body {
    pub tex: Texture2D,
    pub source: Rect,
    key: &'static str,
    cell: usize,
    gear: Option<outfit::PoseArt>,
}

impl Officer {
    // 人物和影子共用取格与旧包回退逻辑，转职或败退时不会投下待机姿势的影子。
    pub(super) fn body(self, ctx: &Ctx, v: &UnitView, tier: u8, cleave: bool) -> Option<Body> {
        let (key, cell) = self.cell(v, cleave);
        let mut gear = self.field_pose(tier, key, cell);
        let texture = if gear.is_some() {
            self.field_sheet(tier)
        } else {
            key
        };
        let tex = ctx.media.texture(texture).or_else(|| {
            gear = None;
            (texture != key).then(|| ctx.media.texture(key)).flatten()
        })?;
        let src = SIZE * vec2((cell % 12) as f32, (cell / 12) as f32);
        let source = gear.map_or(Rect::new(src.x, src.y, SIZE.x, SIZE.y), |p| p.source);
        Some(Body {
            tex,
            key,
            cell,
            gear,
            source,
        })
    }

    pub fn find(id: Option<&str>) -> Option<Self> {
        match id? {
            "liu_bei" => Some(Self::Liu),
            "guan_yu" => Some(Self::Guan),
            "zhang_fei" => Some(Self::Zhang),
            "zhang_liao" => Some(Self::ZhangLiao),
            "zhang_he" => Some(Self::ZhangHe),
            "cao_cao" => Some(Self::Cao),
            "hua_xiong" => Some(Self::Hua),
            "gongsun_zan" => Some(Self::Gongsun),
            "tao_qian" => Some(Self::Tao),
            "hou_cheng" => Some(Self::Hou),
            "wei_xu" => Some(Self::Wei),
            "li_su" => Some(Self::LiSu),
            "song_xian" => Some(Self::Song),
            "lu_bu" => Some(Self::LuBu),
            key => tips::FIELD
                .iter()
                .position(|&(officer, _, _)| officer == key)
                .map(Self::Field),
        }
    }
    pub(super) fn sheet(self) -> &'static str {
        match self {
            Self::Liu => "heroes/liu_battle",
            Self::Guan => "heroes/guan_battle",
            Self::Zhang => "heroes/zhang_battle",
            Self::ZhangLiao => "heroes/zhang_liao_battle",
            Self::ZhangHe => "heroes/zhang_he_battle",
            Self::Cao => "heroes/cao_cao_battle",
            Self::Field(i) => tips::FIELD[i].1,
            Self::Hua => "heroes/hua_battle",
            Self::Gongsun => "heroes/gongsun_zan_battle",
            Self::Tao => "heroes/tao_qian_battle",
            Self::Hou => "heroes/hou_cheng_battle",
            Self::Wei => "heroes/wei_xu_battle",
            Self::LiSu => "heroes/li_su_battle",
            Self::Song => "heroes/song_xian_battle",
            Self::LuBu => "heroes/lu_bu_battle",
        }
    }
    // 武将原画只有骑将、弓将、文官和步将四类。车组、兽群等必须另选完整图集。
    fn fits(self, sprite: &str) -> bool {
        let key = self.sheet();
        match sprite {
            "light_cavalry" | "heavy_cavalry" | "guard_cavalry" => tips::MOUNTED.contains(&key),
            "archer" => tips::ARCHERS.contains(&key),
            "sorcerer" => tips::ADVISORS.contains(&key),
            "short_infantry" | "bandit" => {
                !tips::MOUNTED.contains(&key) && !tips::ARCHERS.contains(&key)
            }
            "brigand" | "outlaw" | "tribe" | "chariot" | "catapult" | "supply" | "beast"
            | "long_infantry" | "crossbow" | "band" | "martial" | "civilian" => false,
            _ => true,
        }
    }
    // 以脚底为中心同时缩放整身、专武刃饰与技能发射点。
    pub(super) fn scale(self, tile: f32) -> f32 {
        let factor = if tips::MOUNTED.contains(&self.sheet()) {
            tips::RIDER_SCALE
        } else {
            1.
        };
        tile / PIXELS * factor
    }
    // 普攻共用本人图集里的过渡姿势。只借用画格，技能时钟、触发和轨迹仍然独立。
    // 取格以 0.27 秒接触为锚点，兵阶图集、专武装饰、投影与刃尖都走这里。
    fn attack_cell(self, t: f32) -> usize {
        use crate::performance::CONTACT;
        let keys: &[(f32, usize)] = match self {
            // 提缰、蹬跃、送刃、压刀落地、马头回正。
            Self::Guan => &[
                (0.032, 73),
                (0.109, 76),
                (0.177, 137),
                (0.219, 143),
                (CONTACT, 152),
                (0.349, 79),
                (0.487, 84),
                (0.715, 0),
            ],
            // 先将矛尖压平，贯出后抽矛回鞍。
            Self::Zhang => &[
                (0.027, 73),
                (0.106, 76),
                (0.163, 135),
                (0.221, 144),
                (CONTACT, 152),
                (0.357, 79),
                (0.453, 124),
                (0.535, 84),
                (0.674, 0),
            ],
            Self::Liu => &[
                (0.021, 72),
                (0.077, 74),
                (0.14, 76),
                (0.216, 78),
                (CONTACT, 79),
                (0.369, 83),
                (0.474, 87),
                (0.583, 91),
                (0.752, 0),
            ],
            // 弓将拉满后保留短促的瞄准，松手格与弹道使用同一时刻。
            _ if tips::ARCHERS.contains(&self.sheet()) => &[
                (0., 72),
                (0.031, 73),
                (0.059, 74),
                (crate::performance::SHOT_RELEASE, 75),
                (0.292, 85),
                (0.491, 72),
                (0.59, 0),
            ],
            // 骑将提缰后换前蹄，冲出时先压低长兵，收枪后回鞍。
            _ if tips::MOUNTED.contains(&self.sheet()) => {
                let (stride, extension, land) = match self {
                    Self::Hou => (135, 140, 150),
                    Self::Gongsun => (134, 138, 148),
                    Self::ZhangHe => (133, 138, 143),
                    Self::LuBu => (134, 137, 142),
                    Self::Cao => (138, 143, 152),
                    Self::Hua => (130, 141, 79),
                    _ if self.sheet() == "heroes/zhao_yun_battle" => (127, 79, 85),
                    _ if self.sheet() == "heroes/chunyu_qiong_battle" => (136, 144, 79),
                    _ => (141, 150, 79),
                };
                return match t {
                    t if t < 0.032 => 0,
                    t if t < 0.105 => 73,
                    t if t < 0.184 => 76,
                    t if t < CONTACT => stride,
                    t if t < 0.344 => extension,
                    t if t < 0.433 => land,
                    t if t < 0.676 => 85,
                    _ => 0,
                };
            }
            _ if tips::ADVISORS.contains(&self.sheet()) => &[
                (0.025, 73),
                (0.122, 76),
                (CONTACT, 79),
                (0.404, 86),
                (0.615, 0),
            ],
            // 盾前压、挥腕、探剑、沉肩卸力。额外姿势取自同一人的整身原画。
            _ => &[
                (0.022, 73),
                (0.075, 126),
                (0.129, 76),
                (0.202, 135),
                (CONTACT, 79),
                (0.335, 141),
                (0.412, 152),
                (0.532, 86),
                (0.693, 0),
            ],
        };
        let next = keys.partition_point(|&(time, _)| t >= time);
        if next == 0 {
            0
        } else {
            keys[next - 1].1
        }
    }

    // 转职原画直接标了刃尖。一阶沿用 inlay.cjs 中专武刃饰的尖端坐标，
    // 即使没有强化、没有绘制刃饰，也能反算出同一帧的真实位置。
    fn attack_tip(self, tier: u8, t: f32) -> Vec2 {
        let cell = self.attack_cell(t);
        if let Some(p) = self.field_pose(tier, self.sheet(), cell) {
            return vec2(p.tip[0] as f32, p.tip[1] as f32);
        }
        let ([x, y, angle, size], end) = match self {
            Self::Guan => (mounts::GUAN[cell], vec2(136., 40.)),
            Self::Zhang => (mounts::ZHANG[cell], vec2(184., 67.)),
            _ => unreachable!(),
        };
        vec2(x as f32, y as f32) * 0.1
            + Vec2::from_angle(angle as f32 * 0.001).rotate(end - Vec2::splat(112.))
                * (size as f32 * 0.001)
    }
    pub fn preload(self, textures: &mut Vec<String>) {
        textures.push(self.sheet().into());
        self.preload_effects(textures);
        if matches!(self, Self::Liu | Self::Guan | Self::Zhang)
            && !textures.iter().any(|k| k == "smith/trim")
        {
            textures.push("smith/trim".into());
        }
        if self == Self::Liu {
            textures.push(RALLY.into());
        }
    }
    pub(super) fn preload_effects(self, textures: &mut Vec<String>) {
        if self == Self::Guan {
            textures.push(crate::performance::brush::GUAN_PORTRAIT.into());
            Skill::Sweep.preload_beast(textures);
        }
        if self == Self::LiSu {
            textures.push(crate::performance::brush::LETTER.into());
        }
        if matches!(self, Self::Cao | Self::ZhangHe | Self::ZhangLiao) {
            let key = crate::performance::brush::EMBLEMS;
            if !textures.iter().any(|v| v == key) {
                textures.push(key.into());
            }
        }
    }
    // 刃饰与实际佩戴的专武一起生效。只有四档强化外观，初始仍是原画。
    fn trim(
        self,
        weapon: Option<&str>,
        sheet: &str,
        cell: usize,
    ) -> Option<(Rect, Vec2, f32, f32)> {
        let (kind, rank) = hero_core::gear::quality(weapon?);
        if rank == 0 {
            return None;
        }
        let (row, [x, y, a, size]) = match (self, kind) {
            (Self::Liu, "twin_swords") if sheet == RALLY => (0, mounts::RALLY[cell]),
            (Self::Liu, "twin_swords") => (0, mounts::LIU[cell]),
            (Self::Guan, "green_dragon_blade") => (1, mounts::GUAN[cell]),
            (Self::Zhang, "serpent_spear") => (2, mounts::ZHANG[cell]),
            _ => return None,
        };
        Some((
            Rect::new((rank - 1) as f32 * 224., row as f32 * 224., 224., 224.),
            vec2(x as f32, y as f32) * 0.1,
            a as f32 * 0.001,
            size as f32 * 0.001,
        ))
    }
    // 兵种法术和军阶习得招式的时钟与本人绝技不同。以释放格为界分别
    // 映射起手和回收，确保弓弦、扇尖、刃光在同一格上交接。
    pub(super) fn cast_frame(self, s: Skill, t: f32) -> usize {
        let source = match self {
            Self::Field(i) => Skill::officer_motion(tips::FIELD[i].0).map(|g| (g.release, g.life)),
            Self::Liu if s == Skill::Rally => Some((0.75, 1.57)),
            Self::Liu => Some((0.66, 1.48)),
            Self::Guan if s.is_sundering() => return frame(t, s.life(), 60),
            Self::Guan => Some((0.56, 1.42)),
            Self::Zhang => Some((0.48, 1.18)),
            Self::Hua => Some((cleave::RELEASE, cleave::LIFE)),
            _ => Skill::officer_motion(self.native().0).map(|g| (g.release, g.life)),
        };
        let Some((release, life)) = source else {
            return frame(t, s.life(), 60);
        };
        let launch = s.launch();
        if release == launch && life == s.life() {
            return frame(t, life, 60);
        }
        let local = if t <= launch {
            t * release / launch
        } else {
            release + (t - launch) * (life - release) / (s.life() - launch)
        };
        frame(local, life, 60)
    }

    fn native(self) -> (&'static str, &'static [[i16; 2]; 60]) {
        match self {
            Self::Gongsun => ("gongsun_zan", &tips::GONGSUN_ZAN_BATTLE),
            Self::Tao => ("tao_qian", &tips::TAO_QIAN_BATTLE),
            Self::Hou => ("hou_cheng", &tips::HOU_CHENG_BATTLE),
            Self::Wei => ("wei_xu", &tips::WEI_XU_BATTLE),
            Self::LiSu => ("li_su", &tips::LI_SU_BATTLE),
            Self::Song => ("song_xian", &tips::SONG_XIAN_BATTLE),
            Self::LuBu => ("lu_bu", &tips::LU_BU_BATTLE),
            Self::ZhangLiao => ("zhang_liao", &tips::ZHANG_LIAO_BATTLE),
            Self::ZhangHe => ("zhang_he", &tips::ZHANG_HE_BATTLE),
            Self::Cao => ("cao_cao", &tips::CAO_CAO_BATTLE),
            Self::Liu => ("liu_bei", &tips::LIU_BATTLE),
            Self::Guan => ("guan_yu", &tips::GUAN_BATTLE),
            Self::Zhang => ("zhang_fei", &tips::ZHANG_BATTLE),
            Self::Hua => ("hua_xiong", &tips::HUA_BATTLE),
            Self::Field(i) => (tips::FIELD[i].0, tips::FIELD[i].2),
        }
    }
    fn skill(
        self,
        v: &UnitView,
        cleave: bool,
    ) -> Option<(&'static str, usize, &'static [[i16; 2]; 60])> {
        if v.pose != Pose::Attack {
            return None;
        }
        if self == Self::Hua && cleave && v.special.is_none() {
            return Some((
                self.sheet(),
                frame(v.pose_time, cleave::LIFE, 60),
                &tips::HUA_BATTLE,
            ));
        }
        let s = v.special?;
        let (name, track) = self.native();
        if s.general().is_some_and(|g| g.officer != name) {
            return None;
        }
        let i = self.cast_frame(s, v.pose_time);
        if s.is_sundering() {
            Some((self.sheet(), i, &tips::GUAN_STRIKE))
        } else if self == Self::Liu && s == Skill::Rally {
            Some((RALLY, i, &tips::LIU_RALLY))
        } else {
            Some((self.sheet(), i, track))
        }
    }
    fn cell(self, v: &UnitView, cleave: bool) -> (&'static str, usize) {
        if let Some((key, i, _)) = self.skill(v, cleave) {
            let cell = if key == RALLY {
                i
            } else if v.special.is_some_and(Skill::is_sundering) {
                tips::GUAN_STRIKE_CELLS[i]
            } else {
                120 + i
            };
            return (key, cell);
        }
        let i = match v.pose {
            _ if v.knocked.is_some() => 180 + frame(v.pose_time, 0.55, 36),
            Pose::Idle => 0,
            Pose::Walk => 36 + (v.stride.fract() * 36.) as usize,
            Pose::Attack if v.swing.is_some() => self.attack_cell(v.pose_time),
            Pose::Attack => 72 + frame(v.pose_time, 0.90, 24),
            Pose::Hurt if v.reaction.is_some_and(|hit| !hit.special) => {
                // 各图集重复格的长度不同，以四个姿势共有的内部帧取样。
                [96, 101, 108, 114, 119][v.hurt_phase()]
            }
            Pose::Hurt => 96 + frame(v.pose_time, 0.57, 24),
        };
        let ready = if tips::ARCHERS.contains(&self.sheet()) || self == Self::Liu {
            72
        } else {
            73
        };
        (self.sheet(), v.transfer_cell(i, ready, ready))
    }
}
fn frame(time: f32, life: f32, n: usize) -> usize {
    ((time / life).clamp(0., 1.) * (n - 1) as f32).round() as usize
}

fn anchor(left: bool) -> Vec2 {
    if left {
        vec2(SIZE.x - FEET.x, FEET.y)
    } else {
        FEET
    }
}

impl BattleScreen {
    pub(super) fn melee_tips(
        &self,
        unit: UnitId,
        swing: crate::performance::Swing,
    ) -> Option<[Vec2; 2]> {
        use crate::performance::{Weapon, CONTACT};
        if !matches!(swing.weapon, Weapon::Glaive | Weapon::Spear) {
            return None;
        }
        let hero = self.native_officer(unit)?;
        if !matches!(
            (hero, swing.weapon),
            (Officer::Guan, Weapon::Glaive) | (Officer::Zhang, Weapon::Spear)
        ) {
            return None;
        }
        let v = &self.scene.views[unit];
        let tier = self.pack.class(&v.class).map_or(1, |c| c.tier);
        let sign = if self.faces_left(v) { -1. } else { 1. };
        let dir = (swing.target - v.pos - Vec2::splat(0.5)).normalize_or_zero();
        // 锁定挥出前的蓄势点。不能用这一帧的马步重算已脱离刀尖的粒子。
        let tip = |t, shift, lift| {
            self.camera
                .map_to_screen(v.pos + vec2(0.5, 1. - lift) + shift)
                - Vec2::Y * 0.6
                + Vec2::from_angle(sign * swing.lean(t) * 0.48)
                    .rotate(hero.attack_tip(tier, t) * vec2(sign, 1.) * hero.scale(self.tile()))
        };
        let wind = CONTACT - crate::performance::magic::effekseer::MELEE_WINDUP;
        Some([
            tip(v.pose_time, v.offset, v.lift),
            tip(wind, swing.step(dir, wind), swing.lift(wind)),
        ])
    }

    pub(super) fn native_officer(&self, unit: UnitId) -> Option<Officer> {
        Officer::find(self.state.units[unit].battle_officer(&self.pack))
    }

    pub(super) fn field_art<'a>(&'a self, unit: UnitId, models: &'a Models) -> FieldArt<'a> {
        let u = &self.state.units[unit];
        let class = &self.scene.views[unit].class;
        let sprite = self.sprite_of.get(class).unwrap_or(class).as_str();
        let tier = self.pack.class(class).map_or(1, |c| c.tier);
        let uniform = troops::uniform(sprite, class, tier);
        let officer = self.native_officer(unit).filter(|h| h.fits(sprite));
        // 旧图集没有进阶装备。具名原画保留本人及穿戴点，其余使用本阶兵种。
        let named = (uniform == sprite)
            .then(|| models.fighter_for(u.officer.as_deref(), &u.name, sprite))
            .flatten();
        FieldArt {
            sprite,
            uniform,
            tier,
            officer,
            named,
        }
    }

    pub(super) fn cast_tip(
        &self,
        unit: UnitId,
        hero: Officer,
    ) -> Option<crate::performance::magic::Trail> {
        let v = &self.scene.views[unit];
        let (key, i, track) = hero.skill(v, self.scene.cleave.is_some())?;
        let tier = self.pack.class(&v.class).map_or(1, |c| c.tier);
        let sundering = v.special.is_some_and(Skill::is_sundering);

        let sign = if self.faces_left(v) { -1. } else { 1. };
        let feet = self
            .camera
            .map_to_screen(v.pos + v.offset + vec2(0.5, 1. - v.lift))
            - Vec2::Y * 0.6;
        let scale = hero.scale(self.tile());
        let local = |index: usize| {
            let [x, y] = hero.ranked_tip(tier, key, index, sundering, track);
            vec2(sign * x as f32, y as f32) * scale
        };
        let history = std::array::from_fn(|j| feet + local(i.saturating_sub(j)));
        let release = v
            .special
            .and_then(|skill| {
                let e = self.scene.techniques.iter().find(|e| e.caster == unit)?;
                let (at, stride) = if matches!(skill, Skill::Sweep | Skill::Spear) {
                    (skill.weapon_wind(), -0.085)
                } else {
                    (
                        skill.launch(),
                        skill.general().map_or(0., |g| g.stride(g.release)),
                    )
                };
                let shift = (e.to - e.from).normalize_or_zero() * stride;
                let foot = self.camera.map_to_screen(v.pos + shift + vec2(0.5, 1.)) - Vec2::Y * 0.6;
                Some(foot + local(hero.cast_frame(skill, at)))
            })
            .unwrap_or(history[0]);
        Some(crate::performance::magic::Trail(history, release))
    }
    pub(super) fn draw_officer(
        &self,
        ctx: &Ctx,
        i: usize,
        hero: Officer,
        tier: u8,
        screen: Vec2,
        tint: Color,
        left: bool,
        lean: f32,
    ) -> bool {
        let v = &self.scene.views[i];
        let Some(Body {
            tex,
            key,
            cell,
            gear,
            source,
        }) = hero.body(ctx, v, tier, self.scene.cleave.is_some())
        else {
            return false;
        };
        let scale = hero.scale(self.tile());
        let feet = screen + vec2(self.tile() * 0.5, self.tile() - 0.6);
        let origin = feet - anchor(left) * scale;
        let stance = v.stance(left, lean);
        let rotation = stance.angle;
        let lit = ctx.gfx.unit_light.as_ref();
        if let Some(material) = lit {
            let ground_y = feet.y + (v.lift - 0.11 * v.fall) * self.tile();
            crate::performance::lighting::sprite(material, &tex, source, left, ground_y);
        }
        let extent = SIZE * scale;
        let mut blade_shift = Vec2::ZERO;
        if v.resting() {
            let rig = if tips::MOUNTED.contains(&key) {
                breath::RIDER
            } else {
                breath::FOOT
            };
            let motion = breath::Breath::new(v.rest_time, i);
            let dest = Rect::new(origin.x, origin.y, extent.x, extent.y);
            motion.draw(rig, &tex, source, dest, left, tint);
            blade_shift = motion.blade(rig);
        } else {
            stance.draw(&tex, source, feet, scale, left, tint);
        }
        if lit.is_some() {
            gl_use_default_material();
        }
        let weapon = self.state.units[i].equip.weapon.as_deref();
        if let Some((source, local, angle, size)) = hero.ranked_trim(weapon, key, cell, gear) {
            if let Some(tex) = ctx.media.texture("smith/trim") {
                let sign = if left { -1. } else { 1. };
                let local = local + blade_shift;
                let pivot = feet + stance.upper(vec2(sign * local.x, local.y)) * scale;
                let extent = source.size() * (size * scale);
                let p = pivot - extent * 0.5;
                draw_texture_ex(
                    &tex,
                    p.x,
                    p.y,
                    tint,
                    DrawTextureParams {
                        source: Some(source),
                        dest_size: Some(extent),
                        flip_x: left,
                        pivot: Some(pivot),
                        rotation: rotation + sign * angle,
                        ..Default::default()
                    },
                );
            }
        }
        if gear.is_none() {
            hero.dress(
                ctx,
                tier,
                key,
                cell,
                feet + stance.upper(Vec2::ZERO) * scale,
                scale,
                left,
                rotation,
                blade_shift,
                tint,
            );
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn roster() -> Vec<Officer> {
        let mut roster = vec![
            Officer::Guan,
            Officer::Zhang,
            Officer::Liu,
            Officer::Hua,
            Officer::ZhangHe,
            Officer::ZhangLiao,
            Officer::Cao,
            Officer::LuBu,
            Officer::Tao,
            Officer::Wei,
            Officer::LiSu,
            Officer::Song,
            Officer::Hou,
            Officer::Gongsun,
        ];
        roster.extend((0..tips::FIELD.len()).map(Officer::Field));
        assert_eq!(roster.len(), 207);
        roster
    }

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn all_officers_follow_replayed_vehicle_classes() {
        use crate::performance::{Swing, Weapon};
        use hero_core::{campaign::CampaignState, geom::Dir, pack::DirSource};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let models: Models =
            serde_json::from_str(&std::fs::read_to_string(root.join("models.json")).unwrap())
                .unwrap();
        let pack = Rc::new(Pack::load(&DirSource { root }).unwrap());
        let state =
            BattleState::new(&pack, "c0_s0_b7_f0_f1", &CampaignState::new_game(&pack), 1).unwrap();
        let mut screen = BattleScreen::new(pack, state, false, vec2(640., 360.));
        screen.state.units[0].name.clear();
        screen.state.units[0].class = "short_infantry".into();
        for h in roster() {
            let id = h.native().0;
            screen.state.units[0].officer = Some(id.into());
            for (class, tier) in [
                ("catapult", 3),
                ("catapult_master", 4),
                ("chariot", 3),
                ("chariot_master", 4),
            ] {
                screen.scene.views[0].class = class.into();
                let art = screen.field_art(0, &models);
                assert_eq!(art.tier, tier);
                assert_eq!(art.troop_sprite(), class);
                assert!(art.officer.is_none(), "{id} {class}");
                if let Some(m) = art.named {
                    assert_eq!(class, "chariot");
                    assert!(
                        m.battle.as_deref() == Some("chariot")
                            || models.field(m, class).ends_with("_chariot")
                    );
                    assert!(art.legacy_hero().is_none());
                }
            }
        }
        screen.state.units[0].officer = Some("zhang_liao".into());
        screen.scene.views[0].class = "chariot".into();
        let art = screen.field_art(0, &models);
        assert_eq!(
            models.field(art.named.unwrap(), art.sprite),
            "named/cast14_chariot"
        );
        screen.scene.views[0].class = "short_infantry".into();
        assert_eq!(
            screen.field_art(0, &models).officer,
            Some(Officer::ZhangLiao)
        );
        for dx in [-1., 1.] {
            let mut v = screen.scene.views[0].clone();
            v.facing = Dir::Up;
            v.swing = Some(Swing {
                heavy: false,
                weapon: Weapon::Stone,
                target: v.pos + vec2(0.5 + dx, -3.),
            });
            assert_eq!(screen.faces_left(&v), dx < 0.);
        }
    }

    #[test]
    fn every_officer_launches_learned_spells_from_their_own_weapon_frame() {
        let roster = roster();
        for officer in roster {
            let (id, tips) = officer.native();
            let (release, life) = match officer {
                Officer::Guan => (0.56, 1.42),
                Officer::Zhang => (0.48, 1.18),
                Officer::Liu => (0.66, 1.48),
                Officer::Hua => (cleave::RELEASE, cleave::LIFE),
                _ => {
                    let g = Skill::officer_motion(id).unwrap();
                    (g.release, g.life)
                }
            };
            for key in ["rockfall", "scorch", "great_landslide", "cure"] {
                let s = Skill::strategy(key).unwrap();
                let index = officer.cast_frame(s, s.launch());
                assert_eq!(index, frame(release, life, 60), "{id} {key}");
                let mut previous = 0;
                for i in 0..=100 {
                    let n = officer.cast_frame(s, s.life() * i as f32 / 100.);
                    assert!(n >= previous && n < 60, "{id} {key} {i}");
                    let [x, y] = tips[n];
                    assert!((-116..140).contains(&x) && (-188..20).contains(&y));
                    previous = n;
                }
                assert_eq!(previous, 59);
            }
        }
    }
    #[test]
    fn blade_mounts_cover_every_action_and_do_not_follow_unequipped_weapons() {
        for (hero, id, sheet, count) in [
            (Officer::Liu, "twin_swords", Officer::Liu.sheet(), 216),
            (Officer::Liu, "twin_swords", RALLY, 60),
            (
                Officer::Guan,
                "green_dragon_blade",
                Officer::Guan.sheet(),
                216,
            ),
            (Officer::Zhang, "serpent_spear", Officer::Zhang.sheet(), 216),
        ] {
            for n in 0..count {
                assert!(hero.trim(None, sheet, n).is_none());
                assert!(hero.trim(Some(id), sheet, n).is_none());
                assert!(hero
                    .trim(Some("camp_ring_blade_forge2"), sheet, n)
                    .is_none());
                for tier in 1..=4 {
                    let key = format!("{id}_forge{tier}");
                    let (src, offset, angle, size) = hero.trim(Some(&key), sheet, n).unwrap();
                    assert!((0.15..1.20).contains(&size));
                    assert_eq!(src.x, 224. * (tier - 1) as f32);
                    assert!(
                        angle.is_finite() && Rect::new(0., 0., 256., 208.).contains(FEET + offset)
                    );
                }
            }
        }
    }
    #[test]
    fn field_officer_attacks_release_before_the_recovery_pose() {
        use super::super::anim::Transfer;
        use crate::performance::{Swing, Weapon, CONTACT, SHOT_RELEASE};
        let (_, state) = testutil::sishui();
        let mut v = Scene::new(&state).views[0].clone();
        for h in roster() {
            let when = if tips::ARCHERS.contains(&h.sheet()) {
                SHOT_RELEASE
            } else {
                CONTACT
            };
            let cell = h.attack_cell(when);
            assert_ne!(cell, 0, "{h:?}");
            assert_ne!(h.attack_cell(when - 0.001), cell, "{h:?}");
            assert_eq!(h.attack_cell(0.84), 0);
            if when == SHOT_RELEASE {
                assert_eq!(cell, 75);
            }
            v.pose = Pose::Hurt;
            v.transfer = Transfer::Wind(-0.001);
            v.swing = None;
            let ready = h.cell(&v, false);
            v.pose = Pose::Attack;
            v.transfer = Transfer::Wind(0.);
            v.swing = Some(Swing {
                heavy: true,
                weapon: Weapon::of(&v.class, when == SHOT_RELEASE),
                target: v.pos + Vec2::X,
            });
            assert_ne!(ready.1, 0);
            assert_eq!(h.cell(&v, false), ready, "{h:?}");
            for frame in 0..54 {
                let cell = h.attack_cell(frame as f32 / 60.);
                assert!(matches!(cell,0 | 72..=95 | 120..=179));
                if h.outfit(2).is_some() {
                    assert!(h.field_pose(4, h.sheet(), cell).is_some());
                }
            }
        }
    }

    #[test]
    fn normal_attacks_land_on_the_same_pose_across_ranks() {
        use crate::performance::{Swing, Weapon, CONTACT};
        let (_, state) = testutil::sishui();
        let mut v = Scene::new(&state).views[0].clone();
        v.pose = Pose::Attack;
        for (hero, weapon, hit, trim) in [
            (Officer::Liu, Weapon::Sword, 79, "twin_swords_forge4"),
            (
                Officer::Guan,
                Weapon::Glaive,
                152,
                "green_dragon_blade_forge4",
            ),
            (Officer::Zhang, Weapon::Spear, 152, "serpent_spear_forge4"),
        ] {
            v.swing = Some(Swing {
                heavy: true,
                weapon,
                target: v.pos + Vec2::X,
            });
            assert_ne!(hero.attack_cell(CONTACT - 0.001), hit);
            assert_eq!(hero.attack_cell(CONTACT), hit);
            assert_eq!(hero.attack_cell(0.85), 0);
            for frame in 0..54 {
                v.pose_time = frame as f32 / 60.;
                let (key, cell) = hero.cell(&v, false);
                assert_eq!(cell, hero.attack_cell(v.pose_time));
                for tier in 2..=4 {
                    let pose = hero.field_pose(tier, key, cell).unwrap();
                    assert!(hero
                        .ranked_trim(Some(trim), key, cell, Some(pose))
                        .is_some());
                    if hero != Officer::Liu {
                        let tip = hero.attack_tip(tier, v.pose_time);
                        assert_eq!(tip, vec2(pose.tip[0] as f32, pose.tip[1] as f32));
                    }
                }
            }
        }
    }

    #[test]
    fn riders_keep_a_small_size_advantage_at_both_zoom_levels() {
        for tile in [32., 64.] {
            let foot = Officer::Liu.scale(tile);
            assert_eq!(Officer::ZhangLiao.scale(tile), foot);
            for name in ["guan_yu", "zhao_yun", "ma_chao", "lu_bu", "zhang_he"] {
                let factor = Officer::find(Some(name)).unwrap().scale(tile) / foot;
                assert!((1.05..=1.10).contains(&factor), "{name}");
            }
        }
    }
    #[test]
    fn mounted_and_foot_skills_have_full_tracks_and_mirrored_pivots() {
        let (_, state) = testutil::sishui();
        let scene = Scene::new(&state);
        for (name, skill, life) in [
            ("guan_yu", Some(Skill::Sweep), 1.42),
            ("guan_yu", Skill::strategy("crescent"), 1.82),
            ("zhang_fei", Some(Skill::Spear), 1.18),
            ("liu_bei", Some(Skill::Heal), 1.48),
            ("liu_bei", Some(Skill::Rally), 1.57),
            ("hua_xiong", None, 1.40),
            ("zhang_liao", Skill::strategy("xiaoyao_roar"), 1.62),
            ("zhang_he", Skill::strategy("flank_strike"), 1.48),
            ("cao_cao", Skill::strategy("wei_command"), 1.94),
            ("gongsun_zan", Skill::strategy("white_riders"), 1.70),
            ("tao_qian", Skill::strategy("xuzhou_relief"), 1.90),
            ("hou_cheng", Skill::strategy("remount"), 1.69),
            ("wei_xu", Skill::strategy("pincer"), 1.41),
            ("li_su", Skill::strategy("persuasion"), 2.20),
            ("song_xian", Skill::strategy("double_shot"), 1.55),
            ("lu_bu", Skill::strategy("peerless_dance"), 2.14),
        ] {
            let id = state.find_unit(name).unwrap_or(0);
            let h = Officer::find(Some(name)).unwrap();
            let mut v = scene.views[id].clone();
            v.special = skill;
            v.pose = Pose::Attack;
            for i in 0..60 {
                v.pose_time = life * i as f32 / 59.;
                let (key, cell) = h.cell(&v, skill.is_none());
                if skill.is_some_and(Skill::is_sundering) {
                    assert_eq!(cell, tips::GUAN_STRIKE_CELLS[i]);
                    assert!(h
                        .trim(Some("green_dragon_blade_forge4"), key, cell)
                        .is_some());
                } else {
                    assert_eq!(cell, if key == RALLY { i } else { i + 120 });
                }
                let (_, index, track) = h.skill(&v, skill.is_none()).unwrap();
                assert_eq!(index, i);
                let [x, y] = track[i];

                assert!((0.0..SIZE.x).contains(&(FEET.x + x as f32)));
                assert!((0.0..SIZE.x).contains(&(anchor(true).x - x as f32)));
                assert!((0.0..SIZE.y).contains(&(FEET.y + y as f32)));
            }
        }
        assert_eq!(anchor(true).x + anchor(false).x, SIZE.x);
    }
}
