//! Event animation: turns the [`BattleEvent`]s returned by `BattleState::apply` into timed
//! [`Beat`]s and plays them one after another on the drawable [`Scene`].
//!
//! `apply` changes the battle state at once, so the screen never draws units straight from the
//! state: it draws [`UnitView`]s, which the beats move, hurt, level up and remove step by step.
//! When the queue runs dry the screen snaps every view back to the state ([`UnitView::sync`]),
//! which also corrects anything a beat did not touch.
//!
//! Beats never touch the screen directly; side effects the screen must carry out (sounds, music,
//! camera moves, drama overlays) are emitted as [`Cue`]s. A `Drama` beat blocks the queue until
//! the screen calls [`EventPlayer::resume`] after the overlay has closed.
//!
//! Positions and motion are measured in **map tiles** (`(x, y)` is the top-left corner of tile
//! `(x, y)`), so the animation does not depend on the tileset's tile size; the screen multiplies
//! by the tile size when it draws. Motion amounts are designed in pixels of a [`REF_TILE`]
//! pixel tile and scale with the tile size.

mod generals;
use super::sprites::{FxDef, Pose};
use super::text;
use super::troops::{gait, Gait};
use crate::audio::sfx;
use crate::performance::stance::Stance;
use crate::performance::{impact::ImpactArt, Reaction, Skill, Swing, Weapon};
use hero_core::battle::{BattleEvent, BattleState, StrategyHit, Unit, UnitId, Weather};
use hero_core::battledef::{HalveStat, Side};
use hero_core::data::StatusKind;
use hero_core::geom::{Dir, Pos};
use hero_core::pack::Pack;
use macroquad::prelude::*;
use std::collections::{BTreeMap, VecDeque};

/// Seconds per tile of a walk.
pub const STEP_SECONDS: f32 = 0.145;
/// Moment of impact inside a strike.
const IMPACT: f32 = crate::performance::CONTACT;
/// Strike length.
const STRIKE_END: f32 = 0.9;
/// Tile size (pixels) the motion amounts below are designed for; they are divided by it to get
/// tile units.
pub const REF_TILE: f32 = 16.0;
/// Fallback length of a missing effect strip.
const DEFAULT_FX_SECONDS: f32 = 0.6;
/// Enhanced presentation (D25 X5): seconds the map shakes after a heavy or defeating hit.
pub const SHAKE_SECONDS: f32 = 0.25;
/// Enhanced presentation: largest shake offset in canvas pixels.
pub const SHAKE_PX: f32 = 3.0;
/// Enhanced presentation: a hit taking at least this share of the target's maximum HP shakes the
/// map (a defeating hit always does).
pub const SHAKE_SHARE: f32 = 0.25;

/// Additional weight for harder hits, in reference pixels. Light hits still stagger.
pub fn knockback(damage: i32) -> f32 {
    match damage {
        d if d < 100 => 0.0,
        d if d < 300 => 3.0,
        d => (6 + (d - 300) / 60).min(16) as f32,
    }
}

fn dir_vec(from: Pos, to: Pos) -> Vec2 {
    let d = vec2((to.x - from.x) as f32, (to.y - from.y) as f32);
    if d.length_squared() > 0.0 {
        d.normalize()
    } else {
        vec2(0.0, 1.0)
    }
}

/// Map position (in tiles) of a tile's top-left corner.
fn tile_pos(p: Pos) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}

/// A motion amount designed in pixels of a [`REF_TILE`] tile, in tiles.
fn ref_px(px: f32) -> f32 {
    px / REF_TILE
}

// 相邻两击共用一次换重心。计时原点是反击开始，负值还在上一击收势中。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Transfer {
    None,
    Guard(f32),
    Wind(f32),
}

/// What the screen draws for one unit.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitView {
    pub visible: bool,
    pub alpha: f32,
    /// Map position (tiles) of the tile the unit stands on (between tiles while walking).
    pub pos: Vec2,
    /// Animation offset in tiles (lunge, knock-back, landing).
    pub offset: Vec2,
    pub facing: Dir,
    pub pose: Pose,
    /// Named sheets use a two/four beat stride and three phases per attack.
    pub pose_frame: usize,
    pub pose_time: f32,
    // 收招后单独计时。刷新回合面板或其他单位行动时不重置。
    pub rest_time: f32,
    pub stride: f32,
    pub pace: f32,
    pub casting: bool,
    pub special: Option<Skill>,
    pub swing: Option<Swing>,
    pub reaction: Option<Reaction>,
    pub(super) transfer: Transfer,
    /// Shorten recoil if the tile immediately behind the victim is occupied.
    pub(super) clearance: f32,
    pub lift: f32,
    pub fall: f32,
    pub class: String,
    pub side: Side,
    pub hp: f32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub morale: i32,
    pub level: u32,
    pub exp: u32,
    pub confused: bool,
    /// Greyed: acted in its own phase.
    pub acted: bool,
    /// Direction of the blow that defeated the unit.
    pub knocked: Option<Vec2>,
}

impl UnitView {
    pub fn new(u: &Unit, phase: Side) -> UnitView {
        let mut v = UnitView {
            visible: false,
            alpha: 1.0,
            pos: Vec2::ZERO,
            offset: Vec2::ZERO,
            facing: u.facing,
            pose: Pose::Idle,
            pose_frame: 0,
            pose_time: 0.,
            rest_time: 0.,
            stride: 0.,
            pace: 0.,
            casting: false,
            special: None,
            swing: None,
            reaction: None,
            transfer: Transfer::None,
            clearance: 1.,
            lift: 0.,
            fall: 0.,
            class: String::new(),
            side: u.side,
            hp: 0.0,
            max_hp: 1,
            mp: 0,
            max_mp: 0,
            morale: 0,
            level: 1,
            exp: 0,
            confused: false,
            acted: false,
            knocked: None,
        };
        v.sync(u, phase);
        v
    }

    /// Snap to the unit's state.
    pub fn sync(&mut self, u: &Unit, phase: Side) {
        self.visible = u.is_active();
        self.alpha = 1.0;
        self.pos = tile_pos(u.pos);
        self.offset = Vec2::ZERO;
        self.facing = u.facing;
        self.pose = Pose::Idle;
        self.pose_frame = 0;
        self.pose_time = 0.;
        self.stride = 0.;
        self.pace = 0.;
        self.casting = false;
        self.special = None;
        self.swing = None;
        self.reaction = None;
        self.transfer = Transfer::None;
        self.clearance = 1.;
        self.lift = 0.;
        self.fall = 0.;
        self.class = u.class.clone();
        self.side = u.side;
        self.hp = u.hp as f32;
        self.max_hp = u.max_hp;
        self.mp = u.mp;
        self.max_mp = u.max_mp;
        self.morale = u.morale;
        self.level = u.level;
        self.exp = u.exp;
        self.confused = u.has_status(StatusKind::Confused);
        self.acted = u.side == phase && u.acted;
        self.knocked = None;
    }

    /// 人物和投影同时绕脚底倾身。受力方向取自实际攻击者，和绘制朝向无关。
    pub(super) fn combat_lean(&self, left: bool) -> f32 {
        if let Some(s) = self.swing {
            s.lean(self.pose_time) * if left { -1. } else { 1. }
        } else if let Some(r) = self.reaction {
            let side = if r.direction.x.abs() > 0.12 {
                r.direction.x
            } else {
                r.direction.y * 0.48
            };
            let peak = if r.special { 0.117 } else { 0.079 };
            let recoil =
                r.force * 0.23 * crate::performance::pulse(self.pose_time, 0., peak, 0.427);
            let brace = 0.074
                * r.shock()
                * crate::performance::pulse(self.pose_time, r.plant(false), 0.321, 0.51);
            side * (recoil - brace)
        } else {
            0.
        }
    }

    /// 受击画格和脚底起尘跟随同一次着地。轻击更快复位，重击在低姿势多撑一拍。
    pub(super) fn hurt_phase(&self) -> usize {
        let Some(r) = self.reaction else {
            return 0;
        };
        let plant = r.plant(false);
        let extra = 0.062 * r.shock();
        let times = match gait(&self.class) {
            Gait::Mounted => [0.052, plant * 0.83, plant + 0.108 + extra, 0.47 + extra],
            Gait::Wheels => [0.042, plant, plant + 0.171, 0.455 + extra],
            Gait::Foot => [0.034, plant, plant + 0.083 + extra, 0.402 + extra],
        };
        times.partition_point(|&at| self.pose_time >= at)
    }

    pub(super) fn recoil(&self, hit: Reaction, t: f32) -> (Vec2, f32) {
        let (mut shift, mut lift) = hit.stagger(t, self.knocked.is_some());
        if self.knocked.is_none() && !hit.special {
            match gait(&self.class) {
                Gait::Mounted => {
                    shift *= 0.73;
                    lift *= 0.42;
                }
                Gait::Wheels => {
                    shift *= 0.39;
                    lift = 0.;
                }
                Gait::Foot => {}
            }
        }
        (shift * self.clearance, lift)
    }

    pub(super) fn resting(&self) -> bool {
        self.pose == Pose::Idle && self.knocked.is_none() && self.transfer == Transfer::None
    }

    // 共用格只替换收势后的空档。反击一旦进入自己的动作表，仍按原时钟取格。
    pub(super) fn transfer_cell(&self, cell: usize, guard: usize, wind: usize) -> usize {
        match self.transfer {
            Transfer::Guard(_) if cell == 0 => guard,
            Transfer::Wind(t) if t < 0. && (t >= -0.134 || self.hurt_phase() == 4) => wind,
            Transfer::Wind(_) if self.pose == Pose::Attack && cell == 0 => wind,
            _ => cell,
        }
    }

    pub(super) fn stance(&self, left: bool, lean: f32) -> Stance {
        use crate::performance::{pulse, SHOT_RELEASE};
        let mut body = self.base_stance(left, lean);
        let (turn, slide, sink) = match self.transfer {
            Transfer::None => return body,
            Transfer::Guard(t) => {
                // 撤手时先护住身前，对手出锋后再压低重心。
                let raise = pulse(t, -0.375, -0.083, IMPACT);
                let brace = pulse(t, -0.073, 0.146, IMPACT);
                (
                    0.049 * raise + 0.038 * brace,
                    3.2 * (raise - brace),
                    3.7 * raise + 5.1 * brace,
                )
            }
            Transfer::Wind(t) => {
                // 借后脚落地蓄力，前肩先回，随后由原出手动作接管。弓弩在离弦前交接完毕。
                let end = if self.swing.is_some_and(|s| s.weapon.projectile()) {
                    SHOT_RELEASE
                } else {
                    0.144
                };
                let load = pulse(t, -0.291, 0., end);
                let gather = pulse(t, -0.322, -0.154, 0.067);
                (
                    -0.093 * load + 0.058 * gather,
                    -5.3 * load,
                    6.2 * load + 2.6 * gather,
                )
            }
        };
        let (hip, gain) = match gait(&self.class) {
            Gait::Foot => (42., 1.),
            Gait::Mounted => (64., 0.69),
            Gait::Wheels => return body,
        };
        // 整身绕脚旋转的姿势换用腰轴时，保留腰部原有的位置。
        if body.hip == 0. {
            let pivot = -Vec2::Y * hip;
            body.shift = body.upper(pivot) - pivot;
            body.hip = hip;
        }
        let side = if left { -1. } else { 1. };
        body.angle += side * gain * turn;
        body.shift += gain * vec2(side * slide, sink);
        body
    }

    fn base_stance(&self, left: bool, lean: f32) -> Stance {
        use crate::performance::{pulse, CONTACT, SHOT_RELEASE};
        if self.knocked.is_some() {
            return Stance::rigid(0.);
        }
        let t = self.pose_time;
        let (hip, gain) = match gait(&self.class) {
            Gait::Wheels => return Stance::rigid(0.),
            Gait::Mounted => (64., 0.64),
            Gait::Foot => (42., 1.),
        };
        if let Some(r) = self.reaction.filter(|r| !r.special) {
            let plant = r.plant(false);
            let impulse = pulse(t, 0., 0.047, plant);
            let brace = pulse(t, plant * 0.60, plant + 0.037, plant + 0.229);
            // 重击顿住的第一格肩甲已受压，脚底不动。冲力传到脚跟时再沉一次胯。
            let crush = r.shock() * (1. - crate::performance::ease(t / 0.061));
            let weight = gain * (0.26 + 0.74 * r.force);
            return Stance {
                angle: gain * (lean * 0.72 + r.direction.x * 0.043 * crush),
                hip,
                shift: weight
                    * vec2(
                        r.direction.x * (4.3 * crush + 7.4 * impulse - 3.1 * brace),
                        5.6 * crush + 3.4 * pulse(t, 0., 0.023, 0.073) - 2.2 * impulse
                            + (6.8 + 3.8 * r.shock()) * brace,
                    ),
            };
        }
        let Some(s) = self.swing else {
            return Stance::rigid(lean * 0.48);
        };
        let side = if left { -1. } else { 1. };
        if s.weapon.projectile() {
            // 松弦时回到定位点，离弦后才有弓臂的反冲。
            let pull = pulse(t, 0., SHOT_RELEASE * 0.63, SHOT_RELEASE);
            let kick = pulse(t, SHOT_RELEASE, SHOT_RELEASE + 0.043, SHOT_RELEASE + 0.205);
            return Stance {
                angle: -side * (0.034 * pull + 0.067 * kick),
                hip,
                shift: vec2(-side * (1.6 * pull + 2.4 * kick), 1.6 * pull - 1.3 * kick),
            };
        }
        if matches!(s.weapon, Weapon::Sword | Weapon::Glaive | Weapon::Spear) {
            return Stance::rigid(lean * 0.48);
        }
        // 先沉胯再转肩，出锋晚于蹬地，撤步时肩膀先回。长枪前探多于短刀。
        let load = pulse(t, 0., 0.138, 0.229);
        let drive = pulse(t, 0.157, CONTACT + 0.012, 0.443);
        let settle = pulse(t, 0.344, 0.465, 0.657);
        let press = if s.heavy {
            pulse(t, 0.218, CONTACT + 0.022, 0.37)
        } else {
            0.
        };
        let reach = if s.weapon == Weapon::Pike { 6.4 } else { 4.6 };
        let weight = gain * if s.heavy { 1.16 } else { 1. };
        Stance {
            hip,
            angle: lean * 0.67,
            shift: weight
                * vec2(
                    side * (-3.2 * load + reach * drive - 1.75 * settle + 1.2 * press),
                    4.1 * load - 1.7 * pulse(t, 0.16, 0.217, CONTACT)
                        + 3.8 * drive
                        + 4.2 * press
                        + 2.1 * settle,
                ),
        }
    }

    /// Tile the view stands on (rounded while walking).
    pub fn tile(&self) -> Pos {
        Pos::new(self.pos.x.round() as i32, self.pos.y.round() as i32)
    }
}

/// Colour class of a floating text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatKind {
    Damage,
    /// HP damage in the enhanced presentation (D25 X5): red, with a minus sign.
    Hit,
    Heal,
    Mp,
    Morale,
    Exp,
    Info,
    Miss,
}

/// Rising text above a unit (damage numbers, `+6 EXP`, `퇴각` ...).
#[derive(Debug, Clone, PartialEq)]
pub struct FloatText {
    pub text: String,
    pub kind: FloatKind,
    /// Map position (tiles) of the tile the text belongs to.
    pub at: Vec2,
    /// Extra lines stack upwards.
    pub row: u8,
    pub age: f32,
    pub life: f32,
}

/// An effect strip playing on a tile.
#[derive(Debug, Clone, PartialEq)]
pub struct FxSpawn {
    pub key: String,
    /// Map position (tiles) of the tile centre.
    pub center: Vec2,
    pub age: f32,
    pub life: f32,
}

/// Colour of a banner band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Player,
    Ally,
    Enemy,
    Neutral,
    Good,
}

impl Tone {
    pub fn of(side: Side) -> Tone {
        match side {
            Side::Player => Tone::Player,
            Side::Ally => Tone::Ally,
            Side::Enemy => Tone::Enemy,
        }
    }
}

/// A caption across the middle of the map.
#[derive(Debug, Clone, PartialEq)]
pub struct BannerView {
    pub title: String,
    pub subtitle: Option<String>,
    pub icon: Option<&'static str>,
    pub tone: Tone,
    pub age: f32,
    pub duration: f32,
}

/// Seconds a banner slides in / fades out.
pub const BANNER_IN: f32 = 0.25;
pub const BANNER_OUT: f32 = 0.3;

impl BannerView {
    /// Opacity 0..=1 at the current age.
    pub fn alpha(&self) -> f32 {
        let a_in = (self.age / BANNER_IN).min(1.0);
        let a_out = ((self.duration - self.age) / BANNER_OUT).clamp(0.0, 1.0);
        a_in.min(a_out)
    }
}

/// A small window with a title and lines (level up, promotion, new strategy).
#[derive(Debug, Clone, PartialEq)]
pub struct Popup {
    pub title: String,
    pub lines: Vec<String>,
    /// Unit the popup is about (its portrait is shown).
    pub unit: Option<UnitId>,
    pub age: f32,
}

/// Short caption naming an action (`관우 · 초열`).
#[derive(Debug, Clone, PartialEq)]
pub struct Caption {
    pub text: String,
    pub age: f32,
    pub life: f32,
}

/// Top bar values as the animation has reached them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudView {
    pub turn: u32,
    pub phase: Side,
    pub weather: Weather,
    pub gold_found: i64,
}

#[derive(Debug, Clone)]
pub struct TechniqueFx {
    pub caster: UnitId,
    /// 施术时记录受益者，只给实际生效的单位绘制命中层。
    pub recipients: Vec<(UnitId, bool)>,
    pub skill: Skill,
    pub from: Vec2,
    pub to: Vec2,
    pub age: f32,
}

use crate::performance::impact::Impact;
/// Everything the beats animate.
#[derive(Debug, Clone)]
pub struct Scene {
    pub views: Vec<UnitView>,
    pub floats: Vec<FloatText>,
    pub fx: Vec<FxSpawn>,
    pub techniques: Vec<TechniqueFx>,
    pub impacts: Vec<Impact>,
    pub cleave: Option<super::cleave::CleaveFx>,
    pub banner: Option<BannerView>,
    pub popup: Option<Popup>,
    pub caption: Option<Caption>,
    /// `Some(victory)` while the outcome banner is shown.
    pub outcome: Option<bool>,
    pub outcome_age: f32,
    pub hud: HudView,
    pub(super) sky: crate::performance::lighting::Sky,
    /// The enhanced hit presentation is chosen (`Settings::battle_fx`, D25 X5); the screen sets
    /// it every frame, so a change applies from the next hit on.
    pub enhanced: bool,
    /// Seconds of map shake left (enhanced presentation only).
    pub shake: f32,
    shake_dir: Vec2,
    hold: f32,
}

impl Scene {
    pub fn new(state: &BattleState) -> Scene {
        Scene {
            views: state
                .units
                .iter()
                .map(|u| UnitView::new(u, state.phase))
                .collect(),
            floats: Vec::new(),
            fx: Vec::new(),
            techniques: Vec::new(),
            impacts: Vec::new(),
            cleave: None,
            banner: None,
            popup: None,
            caption: None,
            outcome: None,
            outcome_age: 0.0,
            sky: crate::performance::lighting::Sky::new(state.weather),
            hud: HudView {
                turn: state.turn,
                phase: state.phase,
                weather: state.weather,
                gold_found: state.gold_found,
            },
            enhanced: false,
            shake: 0.0,
            shake_dir: Vec2::X,
            hold: 0.,
        }
    }

    /// Snap every unit and the top bar to the state (after the queue ran dry, after an undo).
    pub fn sync(&mut self, state: &BattleState) {
        self.hold = 0.;
        self.impacts.clear();
        self.cleave = None;
        self.techniques.clear();
        self.views.resize_with(state.units.len(), || {
            UnitView::new(&state.units[0], state.phase)
        });
        for (v, u) in self.views.iter_mut().zip(&state.units) {
            v.sync(u, state.phase);
        }
        self.hud = HudView {
            turn: state.turn,
            phase: state.phase,
            weather: state.weather,
            gold_found: state.gold_found,
        };
    }

    // A batch shares the strongest contact pause. Input and the audio device keep running.
    pub fn motion_dt(&mut self, dt: f32) -> f32 {
        let used = self.hold.min(dt);
        self.hold -= used;
        dt - used
    }

    fn clearance(&self, target: UnitId, dir: Vec2) -> f32 {
        let landing = self.views[target].pos + dir;
        if self
            .views
            .iter()
            .enumerate()
            .any(|(i, v)| i != target && v.visible && v.pos.distance_squared(landing) < 0.68)
        {
            0.34
        } else {
            1.
        }
    }

    // 地图快进只加快事件。命中停顿仍会停住呼吸。
    pub fn breathe(&mut self, dt: f32) {
        self.sky.advance(self.hud.weather, dt);
        for view in &mut self.views {
            if view.visible && view.resting() {
                view.rest_time += dt;
            } else {
                view.rest_time = 0.;
            }
        }
    }

    /// Age floating texts, effects and the caption; drop finished ones.
    pub fn tick(&mut self, dt: f32) {
        for f in &mut self.floats {
            f.age += dt;
        }
        self.floats.retain(|f| f.age < f.life);
        for f in &mut self.fx {
            f.age += dt;
        }
        self.fx.retain(|f| f.age < f.life);
        for e in &mut self.techniques {
            e.age += dt;
        }
        self.techniques.retain(|f| f.age < f.skill.life());
        for hit in &mut self.impacts {
            hit.age += dt;
        }
        self.impacts
            .retain(|hit| hit.age < crate::performance::IMPACT_LIFE);
        if let Some(c) = &mut self.caption {
            c.age += dt;
            if c.age >= c.life {
                self.caption = None;
            }
        }
        if self.outcome.is_some() {
            self.outcome_age += dt;
        }
        self.shake = (self.shake - dt).max(0.0);
    }

    /// A damped impulse along the main blow. HUD and menus stay fixed.
    pub fn shake_offset(&self) -> Vec2 {
        if self.shake <= 0.0 {
            return Vec2::ZERO;
        }
        let t = 1. - self.shake / SHAKE_SECONDS;
        let phase = t * std::f32::consts::TAU * 2.85;
        let amp = SHAKE_PX * (1. - t).powi(2);
        (self.shake_dir * phase.cos() + self.shake_dir.perp() * 0.29 * phase.sin()) * amp
    }

    /// HP damage shown over `unit`: its number, and in the enhanced presentation a red `-123`
    /// plus a shake when the hit takes [`SHAKE_SHARE`] of the unit's maximum HP or defeats it.
    /// Call before the unit's HP bar starts draining.
    fn damage_float(&mut self, unit: UnitId, damage: i32) {
        if !self.enhanced {
            self.float(unit, damage.to_string(), FloatKind::Damage);
            return;
        }
        let v = &self.views[unit];
        let lethal = v.hp - damage as f32 <= 0.0;
        if damage > 0 && (lethal || damage as f32 >= SHAKE_SHARE * v.max_hp as f32) {
            self.shake = SHAKE_SECONDS;
        }
        let text = if damage > 0 {
            format!("-{damage}")
        } else {
            damage.to_string()
        };
        self.float(unit, text, FloatKind::Hit);
    }

    fn float(&mut self, unit: UnitId, text: impl Into<String>, kind: FloatKind) {
        let at = self.views[unit].pos;
        // Stack above the texts still shown on the same tile.
        let row = self
            .floats
            .iter()
            .filter(|f| f.at == at && f.age < f.life)
            .count()
            .min(3) as u8;
        self.floats.push(FloatText {
            text: text.into(),
            kind,
            at,
            row,
            age: 0.0,
            life: 1.1,
        });
    }

    /// Play effect `key` on the tile whose top-left corner is at map position `tile`.
    fn spawn_fx(&mut self, key: &str, tile: Vec2, fx: &BTreeMap<String, FxDef>) {
        if let Some(def) = fx.get(key) {
            self.fx.push(FxSpawn {
                key: key.to_string(),
                center: tile + vec2(0.5, 0.5),
                age: 0.0,
                life: def.duration(),
            });
        }
    }
}

/// Side effects of beats for the screen to carry out.
#[derive(Debug, Clone, PartialEq)]
pub enum Cue {
    Sfx(&'static str),
    /// 低音只给重击主目标叠一次，兵器自身的咬合声仍保留。
    HeavyContact,
    /// Keep this tile comfortably inside the view.
    Follow(Pos),
    /// Centre the view on this tile.
    Center(Pos),
    /// Switch to the music of this side's phase.
    PhaseMusic(Side),
    /// Victory (`true`) or defeat jingle.
    Jingle(bool),
    /// Play a drama scene as an overlay, with the officers' terrain as it began
    /// ([`BattleEvent::Drama`]); the queue waits for [`EventPlayer::resume`].
    Drama(String, BTreeMap<String, String>),
    /// Show the map with this tile's new terrain (`set_terrain`).
    Terrain(Pos),
}

/// One timed step of the event animation.
#[derive(Debug, Clone, PartialEq)]
pub struct Beat {
    pub kind: BeatKind,
    linked: bool,
    t: f32,
    started: bool,
    /// Internal progress marker (impact reached, results shown, ...).
    stage: u8,
    /// HP bars this beat is moving.
    drains: Vec<Drain>,
    /// Last walk step announced (camera follow / step sound).
    mark: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BeatKind {
    Together(Vec<Beat>),
    Technique(UnitId, String, Skill, i32),
    HalberdMark(Pos),
    FreshHorses(Vec<UnitId>),
    ActAgain(UnitId),
    Cleave {
        sequence: usize,
        caster: UnitId,
        end: Pos,
        hits: Vec<(StrategyHit, String)>,
    },
    Banner(BannerView),
    Phase {
        side: Side,
        turn: u32,
        limit: u32,
    },
    Weather(Weather),
    Walk {
        unit: UnitId,
        path: Vec<Pos>,
    },
    Strike {
        attacker: UnitId,
        defender: UnitId,
        damage: i32,
        // 每位攻方单独报数，反击紧随该次出手。
        report: Option<String>,
        morale_loss: i32,
        ranged: bool,
        counter: bool,
        wave_origin: Option<Pos>,
    },
    Strategy {
        target: Pos,
        skill: Option<Skill>,
        caster: UnitId,
        caption: String,
        fx: Option<String>,
        fx_len: f32,
        hits: Vec<StrategyHit>,
        /// 策略 the caster pays (0 when cast from a scroll).
        mp: i32,
        /// The strategy changes morale on purpose (morale-up/down); otherwise the morale lost
        /// to its damage is not shown, as for physical hits.
        morale_effect: bool,
        tactic: hero_core::data::Tactic,
    },
    Item {
        user: UnitId,
        target: UnitId,
        caption: String,
        healed: i32,
        morale: i32,
        /// Strategy scroll: the strategy beat that follows does the rest.
        scroll: bool,
    },
    Regen(Vec<(UnitId, i32, i32, i32)>),
    /// A `halve` event drained one side's troops or morale, unit by unit.
    Halved(Vec<(UnitId, HalveStat, i32)>),
    Confused(UnitId),
    Recovered(UnitId),
    Exp(Vec<(UnitId, u32)>),
    LevelUp {
        unit: UnitId,
        popup: Popup,
        level: u32,
        hp_gain: i32,
        mp_gain: i32,
    },
    Popup(Popup),
    Promoted {
        unit: UnitId,
        popup: Popup,
        to: String,
    },
    Retreat(UnitId, bool),
    Spawn(Vec<UnitId>),
    Treasure {
        banner: BannerView,
        gold: i64,
    },
    Drama(String, BTreeMap<String, String>),
    /// A tile's terrain changed: the view centres on it while the map shows the change.
    Terrain(Pos),
    Outcome(bool),
}

impl Beat {
    pub fn new(kind: BeatKind) -> Beat {
        Beat {
            kind,
            linked: false,
            t: 0.0,
            started: false,
            stage: 0,
            drains: Vec::new(),
            mark: 0,
        }
    }

    // 只有同一对交战者紧接着互换攻守才连招。技能、溅射和退场保留完整收势。
    fn links_to(&self, next: &Self, scene: &Scene) -> bool {
        let BeatKind::Strike {
            attacker,
            defender,
            damage,
            counter: false,
            wave_origin: None,
            ..
        } = &self.kind
        else {
            return false;
        };
        *damage > 0
            && scene.views[*defender].hp > *damage as f32
            && scene.views[*attacker].special.is_none()
            && scene.views[*defender].special.is_none()
            && matches!(&next.kind, BeatKind::Strike {
                attacker: a, defender: d, counter: true, wave_origin: None, ..
            } if a == defender && d == attacker)
    }
}

fn banner(
    title: impl Into<String>,
    subtitle: Option<String>,
    tone: Tone,
    duration: f32,
) -> BannerView {
    BannerView {
        title: title.into(),
        subtitle,
        icon: None,
        tone,
        age: 0.0,
        duration,
    }
}

fn popup(title: impl Into<String>, lines: Vec<String>, unit: Option<UnitId>) -> Popup {
    Popup {
        title: title.into(),
        lines,
        unit,
        age: 0.0,
    }
}

/// Seconds a popup stays up unless dismissed (and the minimum before a dismissal counts).
const POPUP_SECONDS: f32 = 1.8;
const POPUP_MIN: f32 = 0.35;
const OUTCOME_SECONDS: f32 = 2.6;
const OUTCOME_MIN: f32 = 0.8;
/// Seconds the view rests on a tile whose terrain an event changed.
const TERRAIN_SECONDS: f32 = 0.6;

/// Turn one batch of events into beats. Names are resolved now (the state is the one after
/// the events happened, but names and classes do not change).
pub fn plan(
    events: &[BattleEvent],
    state: &BattleState,
    pack: &Pack,
    fx: &BTreeMap<String, FxDef>,
) -> Vec<Beat> {
    let name = |u: UnitId| state.units[u].name.clone();
    let item_name = |id: &str| pack.item(id).map_or(id.to_string(), |i| i.name.clone());
    let mut beats: Vec<Beat> = Vec::new();
    // A strategy cast from a scroll follows its `ItemUsed` and costs no MP.
    let mut scroll_user: Option<UnitId> = None;
    let mut sweep_origin = None;
    let mut sweeping_unit = None;
    let mut sequence = 0;
    let pass = state.is_pass_battle();
    for ev in events {
        let kind = match ev {
            BattleEvent::HalberdMark { target } => BeatKind::HalberdMark(*target),
            BattleEvent::ActAgain { unit } => BeatKind::ActAgain(*unit),
            BattleEvent::FreshHorses { units } => BeatKind::FreshHorses(units.clone()),
            BattleEvent::PassCleave { caster, end, hits } => BeatKind::Cleave {
                sequence: {
                    sequence += 1;
                    sequence
                },
                caster: *caster,
                end: *end,
                hits: hits.iter().map(|h| (h.clone(), name(h.unit))).collect(),
            },
            BattleEvent::Technique { unit, title, sweep } => {
                sweep_origin = None;
                let skill = if *sweep { Skill::Sweep } else { Skill::Spear };
                sweeping_unit = (skill == Skill::Sweep).then_some(*unit);
                BeatKind::Technique(*unit, title.clone(), skill, 0)
            }
            BattleEvent::PhaseStart { side, turn } => BeatKind::Phase {
                side: *side,
                turn: *turn,
                limit: state.turn_limit,
            },
            BattleEvent::Moved { unit, path } => BeatKind::Walk {
                unit: *unit,
                path: path.clone(),
            },
            BattleEvent::Strike {
                attacker,
                defender,
                damage,
                morale_loss,
                counter,
            } => {
                let a = &state.units[*attacker];
                let ranged = a.pos.chebyshev(state.units[*defender].pos) > 1
                    || pack.class(&a.class).is_some_and(|c| c.family == "archer");
                let sweeping = !*counter && sweeping_unit == Some(*attacker);
                let wave_origin = if sweeping {
                    let previous = sweep_origin;
                    sweep_origin.get_or_insert(state.units[*defender].pos);
                    previous
                } else {
                    sweep_origin = None;
                    None
                };
                BeatKind::Strike {
                    wave_origin,
                    attacker: *attacker,
                    defender: *defender,
                    damage: *damage,
                    report: if pass && !*counter && a.side == Side::Enemy {
                        sequence += 1;
                        Some(format!("第{sequence}击　{} → {}", a.name, name(*defender)))
                    } else if pass && *counter {
                        Some(format!("反击　{} → {}", a.name, name(*defender)))
                    } else {
                        None
                    },
                    morale_loss: *morale_loss,
                    ranged,
                    counter: *counter,
                }
            }
            BattleEvent::StrategyUsed {
                caster,
                strategy,
                hits,
                target,
            } if strategy == "pierce" && !hits.is_empty() => {
                let s = pack.strategy(strategy).expect("validated strategy");
                let mp = if scroll_user.take() == Some(*caster) {
                    0
                } else {
                    s.mp
                };
                let skill = Skill::Spear;
                beats.push(Beat::new(BeatKind::Technique(
                    *caster,
                    format!("{} · {}", name(*caster), s.name),
                    skill,
                    mp,
                )));
                let mut victims = hits.clone();
                victims.sort_by_key(|h| state.units[h.unit].pos != *target);
                BeatKind::Together(
                    victims
                        .iter()
                        .enumerate()
                        .map(|(i, h)| {
                            Beat::new(BeatKind::Strike {
                                attacker: *caster,
                                defender: h.unit,
                                damage: h.damage,
                                morale_loss: -h.morale,
                                report: None,
                                ranged: false,
                                counter: false,
                                wave_origin: (i != 0).then_some(*target),
                            })
                        })
                        .collect(),
                )
            }
            BattleEvent::StrategyUsed {
                caster,
                strategy,
                hits,
                target,
            } => {
                let def = pack.strategy(strategy);
                let sname =
                    def.map_or_else(|| strategy.clone(), |s| state.skill_title(pack, *caster, s));
                let key = def.map(|s| s.fx.clone()).filter(|k| !k.is_empty());
                let fx_len = key
                    .as_deref()
                    .and_then(|k| fx.get(k))
                    .map_or(DEFAULT_FX_SECONDS, |d| d.duration());
                let from_scroll = scroll_user.take() == Some(*caster);
                BeatKind::Strategy {
                    skill: Skill::strategy(strategy),
                    target: *target,
                    caster: *caster,
                    caption: format!("{} · {sname}", name(*caster)),
                    fx: key,
                    fx_len,
                    hits: hits.clone(),
                    mp: if from_scroll {
                        0
                    } else {
                        def.map_or(0, |s| s.mp)
                    },
                    tactic: def.map(|s| s.tactic()).unwrap_or_default(),
                    morale_effect: def.is_some_and(|s| {
                        s.effects.iter().any(|e| {
                            matches!(
                                e,
                                hero_core::data::Effect::Morale { .. }
                                    | hero_core::data::Effect::MoraleLoss { .. }
                            )
                        })
                    }),
                }
            }
            BattleEvent::ItemUsed {
                user,
                target,
                item,
                healed,
                morale,
            } => {
                let scroll = pack.item(item).is_some_and(|d| d.strategy.is_some());
                if scroll {
                    scroll_user = Some(*user);
                }
                BeatKind::Item {
                    user: *user,
                    target: *target,
                    caption: format!("{} · {}", name(*user), item_name(item)),
                    healed: *healed,
                    morale: *morale,
                    scroll,
                }
            }
            BattleEvent::Regenerated {
                unit,
                hp,
                mp,
                morale,
            } => {
                let entry = (*unit, *hp, *mp, *morale);
                if let Some(Beat {
                    kind: BeatKind::Regen(list),
                    ..
                }) = beats.last_mut()
                {
                    list.push(entry);
                    continue;
                }
                BeatKind::Regen(vec![entry])
            }
            BattleEvent::Halved {
                unit,
                stat,
                from,
                to,
            } => {
                let entry = (*unit, *stat, to - from);
                if let Some(Beat {
                    kind: BeatKind::Halved(list),
                    ..
                }) = beats.last_mut()
                {
                    list.push(entry);
                    continue;
                }
                BeatKind::Halved(vec![entry])
            }
            BattleEvent::Confused { unit } => BeatKind::Confused(*unit),
            BattleEvent::StatusExpired { unit, .. } => BeatKind::Recovered(*unit),
            BattleEvent::WeatherChanged { weather } => BeatKind::Weather(*weather),
            BattleEvent::ExpGained { unit, amount } => {
                if let Some(Beat {
                    kind: BeatKind::Exp(list),
                    ..
                }) = beats.last_mut()
                {
                    list.push((*unit, *amount));
                    continue;
                }
                BeatKind::Exp(vec![(*unit, *amount)])
            }
            BattleEvent::LevelUp {
                unit,
                level,
                hp_gain,
                mp_gain,
            } => {
                let mut lines = vec![format!("等级 {} → {level}", level.saturating_sub(1))];
                lines.push(format!("兵力 +{hp_gain}"));
                if *mp_gain != 0 {
                    lines.push(format!("策略 {mp_gain:+}"));
                }
                BeatKind::LevelUp {
                    unit: *unit,
                    popup: popup(format!("{}升级！", name(*unit)), lines, Some(*unit)),
                    level: *level,
                    hp_gain: *hp_gain,
                    mp_gain: *mp_gain,
                }
            }
            BattleEvent::Promoted { unit, from, to } => {
                let cname = |id: &str| pack.class(id).map_or(id.to_string(), |c| c.name.clone());
                BeatKind::Promoted {
                    unit: *unit,
                    popup: popup(
                        format!("{}转职！", name(*unit)),
                        vec![format!("{} → {}", cname(from), cname(to))],
                        Some(*unit),
                    ),
                    to: to.clone(),
                }
            }
            BattleEvent::Learned { unit, strategy } => {
                let sname = pack
                    .strategy(strategy)
                    .map_or(strategy.clone(), |s| s.name.clone());
                BeatKind::Popup(popup(
                    "新计策",
                    vec![format!("{}习得{}！", name(*unit), text::object(&sname))],
                    Some(*unit),
                ))
            }
            BattleEvent::Retreated { unit } => BeatKind::Retreat(*unit, state.soul_earned(*unit)),
            BattleEvent::Spawned { units } => BeatKind::Spawn(units.clone()),
            BattleEvent::TreasureFound { unit, item, gold } => {
                let iname = item.as_deref().map(item_name);
                BeatKind::Treasure {
                    banner: banner(
                        text::treasure_text(iname.as_deref(), *gold),
                        Some(format!("{}发现了宝物", text::subject(&name(*unit)))),
                        Tone::Good,
                        1.6,
                    ),
                    gold: *gold,
                }
            }
            BattleEvent::ItemDropped { unit, item } => BeatKind::Banner(banner(
                format!("获得{}！", text::object(&item_name(item))),
                Some(format!("{}掉落的物品", text::subject(&name(*unit)))),
                Tone::Good,
                1.6,
            )),
            BattleEvent::Drama { scene, terrain } => {
                BeatKind::Drama(scene.clone(), terrain.clone())
            }
            BattleEvent::TerrainChanged { pos } => BeatKind::Terrain(*pos),
            BattleEvent::ObjectiveChanged { text } => {
                BeatKind::Banner(banner("目标变更", Some(text.clone()), Tone::Neutral, 2.0))
            }
            BattleEvent::BonusAchieved { exp } => BeatKind::Banner(banner(
                "达成奖励目标！",
                Some(format!("获胜后全体出战部队经验 +{exp}")),
                Tone::Good,
                1.8,
            )),
            BattleEvent::SoulBonusAchieved { amount } => BeatKind::Banner(banner(
                "达成奖励目标！",
                Some(format!("胜利结算时额外获得 {amount} 个魂魄")),
                Tone::Good,
                1.8,
            )),
            BattleEvent::Victory => BeatKind::Outcome(true),
            BattleEvent::Defeat(_) => BeatKind::Outcome(false),
        };
        beats.push(Beat::new(kind));
    }
    // 只把连续行军合在一起。前一击、反击、退场与后续补位之间禁止重排。
    // 单人的横扫仍按一次出手处理，目标各有独立的数字、受力和兵力条。
    let sweep = beats.iter().any(|b| {
        matches!(
            b.kind,
            BeatKind::Strike {
                wave_origin: Some(_),
                ..
            }
        )
    });
    if sweep {
        let mut groups: [Vec<Beat>; 5] = Default::default();
        let mut rest = false;
        for b in beats {
            let k = if rest {
                4
            } else {
                match &b.kind {
                    BeatKind::Technique(..) | BeatKind::Walk { .. } => 0,
                    BeatKind::Strike { counter: false, .. } => 1,
                    BeatKind::Strike { counter: true, .. } => 2,
                    BeatKind::Retreat(..) => 3,
                    BeatKind::Drama(..) | BeatKind::Phase { .. } | BeatKind::Outcome(..) => {
                        rest = true;
                        4
                    }
                    _ => 4,
                }
            };
            groups[k].push(b);
        }
        let mut merged = vec![];
        for (i, group) in groups.into_iter().enumerate() {
            if matches!(i, 1 | 3) && group.len() > 1 {
                merged.push(Beat::new(BeatKind::Together(group)));
            } else {
                merged.extend(group);
            }
        }
        return merged;
    }
    if !pass {
        return beats;
    }
    let mut ordered = vec![];
    let mut queue = beats.into_iter().peekable();
    let march =
        |b: &Beat| matches!(b.kind,BeatKind::Walk{unit,..} if state.units[unit].side==Side::Enemy);
    while let Some(b) = queue.next() {
        if march(&b) && queue.peek().is_some_and(march) {
            let mut group = vec![b];
            while queue.peek().is_some_and(march) {
                group.push(queue.next().unwrap());
            }
            ordered.push(Beat::new(BeatKind::Together(group)));
        } else {
            ordered.push(b);
        }
    }
    ordered
}

/// Plays beats in order. See the module docs.
#[derive(Debug, Default)]
pub struct EventPlayer {
    queue: VecDeque<Beat>,
    current: Option<Beat>,
    blocked: bool,
    /// A batch was pushed and [`EventPlayer::take_finished`] has not reported it yet.
    unsettled: bool,
}

impl EventPlayer {
    pub fn push(&mut self, beats: Vec<Beat>) {
        self.queue.extend(beats);
        self.unsettled = true;
    }

    /// Nothing is playing or waiting.
    pub fn is_idle(&self) -> bool {
        self.current.is_none() && self.queue.is_empty() && !self.blocked
    }

    /// Whether the pushed batches have all played out since the last report; `true` once per
    /// time the queue runs dry. The queue can run dry during [`EventPlayer::update`], at
    /// [`EventPlayer::resume`] (a batch whose last beat is a drama ends when the overlay closes,
    /// with no update in between) or right away (a batch with nothing to animate), so the
    /// screen asks this instead of watching `is_idle` around `update`.
    pub fn take_finished(&mut self) -> bool {
        let finished = self.unsettled && self.is_idle();
        if finished {
            self.unsettled = false;
        }
        finished
    }

    /// Scenes of the drama beats still queued, in order: not started yet, so a quick save has
    /// to keep them (the battle state is already past them). A drama beat that has started is
    /// no longer here: the overlay showing it is on the screen stack.
    pub fn pending_dramas(&self) -> Vec<String> {
        self.queue
            .iter()
            .filter_map(|beat| match &beat.kind {
                BeatKind::Drama(scene, _) => Some(scene.clone()),
                _ => None,
            })
            .collect()
    }

    /// Waiting for a drama overlay to close.
    #[cfg(test)]
    pub fn is_blocked(&self) -> bool {
        self.blocked
    }

    /// The drama overlay closed: continue with the next beat.
    pub fn resume(&mut self) {
        self.blocked = false;
    }

    /// Unit the current beat is about (the camera and info panel follow it).
    pub fn focus_unit(&self) -> Option<UnitId> {
        match &self.current.as_ref()?.kind {
            BeatKind::Walk { unit, .. } => Some(*unit),
            BeatKind::Strike { defender, .. } => Some(*defender),
            BeatKind::Strategy { caster, .. } | BeatKind::Cleave { caster, .. } => Some(*caster),
            _ => None,
        }
    }

    /// Advance by `dt` (already scaled by the battle speed). `skip` dismisses banners and
    /// popups (a confirm press).
    pub fn update(
        &mut self,
        dt: f32,
        skip: bool,
        scene: &mut Scene,
        fx: &BTreeMap<String, FxDef>,
        cues: &mut Vec<Cue>,
    ) {
        let mut budget = dt;
        // Several short beats may finish within one frame; bound the loop anyway.
        for _ in 0..16 {
            if self.blocked {
                return;
            }
            if self.current.is_none() {
                let Some(mut beat) = self.queue.pop_front() else {
                    return;
                };
                if let Some(next) = self.queue.front_mut() {
                    if beat.links_to(next, scene) {
                        beat.linked = true;
                        next.linked = true;
                    }
                }
                self.current = Some(beat);
            }
            let beat = self.current.as_mut().expect("current beat");
            let done = step(beat, budget, skip, scene, fx, cues);
            if let BeatKind::Drama(..) = beat.kind {
                self.blocked = true;
            }
            if !done {
                return;
            }
            self.current = None;
            // Following beats start at the next frame's time budget.
            budget = 0.0;
        }
    }
}

/// An HP bar moving from one value to another.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Drain {
    unit: UnitId,
    from: f32,
    to: f32,
}

/// Seconds an HP bar takes to reach its new value.
const DRAIN_SECONDS: f32 = 0.4;

/// Start moving `unit`'s displayed HP by `delta`.
fn drain(drains: &mut Vec<Drain>, scene: &Scene, unit: UnitId, delta: f32) {
    let v = &scene.views[unit];
    drains.push(Drain {
        unit,
        from: v.hp,
        to: (v.hp + delta).clamp(0.0, v.max_hp.max(1) as f32),
    });
}

/// Set the displayed HP of every drain `k` (0..=1) of the way.
fn apply_drains(drains: &[Drain], scene: &mut Scene, k: f32) {
    let k = k.clamp(0.0, 1.0);
    for d in drains {
        scene.views[d.unit].hp = d.from + (d.to - d.from) * k;
    }
}

/// Advance one beat; returns whether it finished.
fn step(
    beat: &mut Beat,
    dt: f32,
    skip: bool,
    scene: &mut Scene,
    fx: &BTreeMap<String, FxDef>,
    cues: &mut Vec<Cue>,
) -> bool {
    if let BeatKind::Strategy {
        skill: Some(skill), ..
    } = &beat.kind
    {
        if let Some(g) = skill.general() {
            return generals::step_general(g, beat, dt, scene, cues);
        }
    }
    let Beat {
        kind,
        linked,
        t: clock,
        started,
        stage,
        drains,
        mark,
    } = beat;
    let first = !*started;
    *started = true;
    *clock += dt;
    let t = *clock;
    match kind {
        BeatKind::ActAgain(unit) => {
            if first {
                scene.float(*unit, "可再行动", FloatKind::Info);
            }
            t >= 0.36 || skip
        }
        BeatKind::FreshHorses(units) => {
            if first {
                for &id in units.iter() {
                    scene.float(id, "下回合移动 +2", FloatKind::Info);
                }
            }
            t >= 0.48 || skip
        }
        BeatKind::HalberdMark(target) => {
            if first {
                cues.push(Cue::Center(*target));
                cues.push(Cue::Sfx("draw_steel"));
                scene.caption = Some(Caption {
                    text: "吕布 · 无双乱舞　蓄势".into(),
                    age: 0.,
                    life: 1.75,
                });
            }
            t >= 1.75 || (skip && t > 0.35)
        }
        BeatKind::Cleave {
            sequence,
            caster,
            end,
            hits,
        } => {
            let a = *caster;
            let pos = scene.views[a].tile();
            let dir = dir_vec(pos, *end);
            let release = super::cleave::RELEASE;
            let at = |p: Pos| super::cleave::arrival(pos.manhattan(p) as f32);
            if first {
                cues.push(Cue::Center(
                    pos.offset((end.x - pos.x) / 2, (end.y - pos.y) / 2),
                ));
                cues.push(Cue::Sfx("draw_steel"));
                scene.caption = Some(Caption {
                    text: format!("第{sequence}击　华雄 · 裂关斩　命中{}人", hits.len()),
                    age: 0.,
                    life: 1.48,
                });
                scene.views[a].facing = Dir::towards(pos, *end);
                scene.shake_dir = dir;
            }
            scene.cleave = Some(super::cleave::CleaveFx {
                caster: a,
                from: tile_pos(pos) + Vec2::splat(0.5),
                end: tile_pos(*end) + Vec2::splat(0.5),
                age: t,
            });
            let av = &mut scene.views[a];
            av.pose = Pose::Attack;
            av.pose_time = t;
            av.pose_frame = if t < release - 0.07 {
                4
            } else if t < release + 0.145 {
                5
            } else {
                6
            };
            av.offset = dir
                * (-0.112 * crate::performance::pulse(t, 0., 0.36, release)
                    + 0.25 * crate::performance::pulse(t, 0.37, release + 0.038, release + 0.43));
            if t >= release - 0.14 && *stage == 0 {
                *stage = 1;
                cues.push(Cue::Sfx("blade_wind"));
            }
            // 命中顺序由距离决定。快进跨过多个命中点时也逐个结算一次。
            while let Some((h, victim)) = hits.get(*mark) {
                let d = h.unit;
                let dp = scene.views[d].tile();
                if t < at(dp) {
                    break;
                }
                if *mark == 0 {
                    cues.push(Cue::Sfx("blade_bite"));
                    scene.hold = (0.07 - (t - at(dp))).max(0.);
                } else {
                    cues.push(Cue::Sfx("armor_hit"));
                }
                if let Some(c) = scene.caption.as_mut() {
                    if *mark == 0 {
                        c.text = format!("第{sequence}击　华雄 · 裂关斩");
                    }
                    if hits.len() <= 3 {
                        c.text.push_str(&format!("　{victim} -{}", h.damage));
                    } else {
                        c.text = format!(
                            "第{sequence}击　华雄 · 裂关斩　命中{}人　{victim} -{}",
                            hits.len(),
                            h.damage
                        );
                    }
                }
                scene.impacts.push(Impact {
                    caster: a,
                    defender: d,
                    art: ImpactArt::Cleave,
                    direction: dir,
                    primary: *mark == 0,
                    age: t - at(dp),
                });
                scene.damage_float(d, h.damage);
                scene.floats.last_mut().unwrap().life = 0.85;
                drain(drains, scene, d, -(h.damage as f32));
                let room = scene.clearance(d, dir);
                let v = &mut scene.views[d];
                v.facing = Dir::towards(dp, pos);
                v.morale = (v.morale + h.morale).clamp(0, 100);
                v.pose = Pose::Hurt;
                v.pose_time = 0.;
                v.clearance = room;
                v.reaction = Some(Reaction {
                    direction: dir,
                    force: if *mark == 0 { 0.95 } else { 0.7 },
                    weapon: Weapon::Blade,
                    special: true,
                });
                if v.hp <= h.damage as f32 {
                    v.knocked = Some(dir);
                }
                *mark += 1;
            }
            let mut landed = false;
            for dr in drains.iter() {
                let v = &mut scene.views[dr.unit];
                let local = t - at(v.tile());
                v.hp = dr.from + (dr.to - dr.from) * (local / DRAIN_SECONDS).clamp(0., 1.);
                if let Some(r) = v.reaction {
                    landed |= v.knocked.is_some() && local >= 0.24 && v.pose_time < 0.24;
                    v.pose_time = local;
                    (v.offset, v.lift) = r.stagger(local, v.knocked.is_some());
                    v.offset *= v.clearance;
                }
            }
            if landed {
                cues.push(Cue::Sfx("armor_fall"));
            }
            if *stage == 1 && t >= 1.15 {
                *stage = 2;
                cues.push(Cue::Sfx("boot_dust"));
            }
            if t >= (at(*end) + 0.63).max(super::cleave::LIFE) {
                scene.views[a].pose = Pose::Idle;
                scene.views[a].pose_time = 0.;
                scene.cleave = None;
                scene.views[a].offset = Vec2::ZERO;
                for (h, _) in hits.iter() {
                    let v = &mut scene.views[h.unit];
                    if v.knocked.is_none() {
                        v.pose = Pose::Idle;
                        v.offset = Vec2::ZERO;
                        v.lift = 0.;
                        v.reaction = None;
                    }
                }
                return true;
            }
            false
        }
        BeatKind::Technique(unit, title, skill, mp) => {
            scene.views[*unit].special = Some(*skill);
            scene.views[*unit].mp = (scene.views[*unit].mp - *mp).max(0);
            // 群攻伤害数字密集，把招式名留在上方的标题栏。
            scene.caption = Some(Caption {
                text: title.clone(),
                age: 0.0,
                life: scene.views[*unit].special.map_or(1.1, Skill::life),
            });
            true
        }
        BeatKind::Together(children) => {
            // 一轮并行行军只跟随一次镜头，同种音效每帧只触发一次。
            let mut pending = vec![];
            let mut follow = false;
            let mut sounds = Vec::new();
            let mut done = true;
            for b in children.iter_mut() {
                if b.stage == u8::MAX {
                    continue;
                }
                if step(b, dt, skip, scene, fx, &mut pending) {
                    b.stage = u8::MAX;
                } else {
                    done = false
                }
                for cue in pending.drain(..) {
                    match cue {
                        Cue::Follow(_) => {
                            if follow {
                                continue;
                            }
                            follow = true;
                        }
                        Cue::Sfx(key) => {
                            if sounds.contains(&key) {
                                continue;
                            }
                            sounds.push(key);
                        }
                        _ => {}
                    }
                    cues.push(cue);
                }
            }
            done
        }
        BeatKind::Banner(b) => {
            b.age = t;
            show_banner(b, first, skip, scene, cues, None)
        }
        BeatKind::Phase { side, turn, limit } => {
            if first {
                scene.hud.phase = *side;
                scene.hud.turn = *turn;
                // A new phase: nobody has acted in it yet.
                for v in &mut scene.views {
                    v.acted = false;
                }
                cues.push(Cue::PhaseMusic(*side));
                cues.push(Cue::Sfx(sfx::PHASE));
            }
            let mut b = banner(
                text::phase_title(*side),
                Some(text::turn_text(*turn, *limit)),
                Tone::of(*side),
                1.4,
            );
            b.age = t;
            show_banner(&b, first, skip, scene, cues, None)
        }
        BeatKind::Weather(w) => {
            if first {
                scene.hud.weather = *w;
            }
            let mut b = banner(
                format!("天气　{}", text::weather_name(*w)),
                None,
                Tone::Neutral,
                1.2,
            );
            b.icon = Some(text::weather_icon(*w));
            b.age = t;
            show_banner(&b, first, skip, scene, cues, None)
        }
        BeatKind::Walk { unit, path } => {
            let v = &mut scene.views[*unit];
            v.visible = true;
            if path.len() < 2 {
                if let Some(p) = path.first() {
                    v.pos = tile_pos(*p);
                }
                return true;
            }
            let steps = (path.len() - 1) as f32;
            let elapsed = (t / STEP_SECONDS).min(steps);
            // 首尾小半格做蹬地与制动，中段匀速过格，保持原有到达时刻。
            let ramp = |x: f32| x * (x / 0.39) * (2. - x / 0.39);
            let s = if elapsed < 0.39 {
                ramp(elapsed)
            } else if steps - elapsed < 0.39 {
                steps - ramp(steps - elapsed)
            } else {
                elapsed
            };
            let i = (s.floor() as usize).min(path.len() - 2);
            let f = s - i as f32;
            let (a, b) = (path[i], path[i + 1]);
            v.pos = tile_pos(a).lerp(tile_pos(b), f);
            if a != b {
                v.facing = Dir::towards(a, b);
            }
            v.pose = if a == b { Pose::Idle } else { Pose::Walk };
            v.pose_time = t;
            (v.stride, v.pace) = super::troops::stride(s, steps, &v.class);
            v.pose_frame = (s * 1.6).floor() as usize;
            if *mark != i + 1 {
                *mark = i + 1;
                cues.push(Cue::Follow(b));
                if i % 2 == 0 {
                    cues.push(Cue::Sfx(super::troops::footsteps(&v.class)));
                }
            }
            if s >= steps {
                v.pos = tile_pos(*path.last().expect("path has tiles"));
                v.pose = Pose::Idle;
                return true;
            }
            false
        }
        BeatKind::Strike {
            attacker,
            defender,
            damage,
            report,
            morale_loss,
            ranged,
            counter,
            wave_origin,
        } => {
            let (a, d) = (*attacker, *defender);
            let (ap, dp) = (scene.views[a].tile(), scene.views[d].tile());
            let secondary = wave_origin.is_some();
            let origin = wave_origin.unwrap_or(ap);
            let dir = dir_vec(origin, dp);
            // 主将只驱动一次。溅射的时钟由刀气传播距离决定，快进也不依赖主击是否已经收招。
            let blade = if secondary {
                Some(Skill::Sweep)
            } else {
                scene.views[a].special
            };
            let impact = blade.map_or(IMPACT, Skill::contact)
                + wave_origin.map_or(0., |p| {
                    crate::performance::magic::wave_delay(tile_pos(p).distance(tile_pos(dp)))
                });
            let weapon = Weapon::of(
                &scene.views[a].class,
                *ranged && !secondary && blade.is_none(),
            );
            // 兵种进化后，专属刀法和矛法仍使用对应兵器的声音。
            let sound_weapon = match blade {
                Some(Skill::Sweep) => Weapon::Blade,
                Some(Skill::Spear) => Weapon::Spear,
                _ => weapon,
            };
            let lethal = scene.views[d].hp <= *damage as f32;
            let share = (*damage as f32 / scene.views[d].max_hp.max(1) as f32).clamp(0., 1.);
            let heavy = lethal || *damage >= 300 || share >= SHAKE_SHARE;
            // 一帧跨过普攻命中点时，先把余量抵扣在顿帧里。大步快进则只播放
            // 扣完后剩下的时间，避免把已经穿过目标的刀尖和后仰姿势冻在空中。
            let t = if blade.is_none() && *stage == 0 && *damage > 0 && t >= impact {
                let remaining = weapon.stop(heavy, false) - (t - impact);
                scene.hold = scene.hold.max(remaining);
                *clock = impact + (-remaining).max(0.);
                *clock
            } else {
                t
            };
            if first {
                if !secondary {
                    cues.push(Cue::Follow(dp));
                    scene.views[a].facing = Dir::towards(ap, dp);
                    scene.views[a].swing = blade.is_none().then_some(Swing {
                        heavy,
                        weapon,
                        target: tile_pos(dp) + Vec2::splat(0.5),
                    });
                    if let Some(skill) = scene.views[a].special {
                        cues.push(Cue::Sfx("draw_steel"));
                        scene.techniques.push(TechniqueFx {
                            caster: a,
                            recipients: vec![],
                            skill,
                            from: tile_pos(ap) + Vec2::splat(0.5),
                            to: tile_pos(dp) + Vec2::splat(0.5),
                            age: t,
                        });
                    }
                }
                scene.views[d].facing = Dir::towards(dp, origin);
                if let Some(label) = report.as_ref() {
                    scene.caption = Some(Caption {
                        text: label.clone(),
                        age: 0.,
                        life: STRIKE_END,
                    });
                }

                if *counter && report.is_none() {
                    scene.float(a, "反击", FloatKind::Info);
                }
            }
            if !secondary {
                scene.views[a].pose = Pose::Attack;
                scene.views[a].pose_time = t;
                scene.views[a].pose_frame = if t < impact * 0.81 {
                    4
                } else if t < impact + 0.155 {
                    5
                } else {
                    6
                };
                let (lead, sound) = sound_weapon.lead();
                if t >= lead + (impact - IMPACT) && *mark == 0 {
                    *mark = 1;
                    cues.push(Cue::Sfx(sound));
                }
                let av = &mut scene.views[a];
                av.offset = if let Some(swing) = av.swing {
                    av.lift = if gait(&av.class) == Gait::Wheels {
                        0.
                    } else {
                        swing.lift(t)
                    };
                    swing.step(dir, t)
                } else {
                    use crate::performance::pulse;
                    dir * (-0.085 * pulse(t, 0., impact * 0.68, impact)
                        + 0.14 * pulse(t, impact * 0.68, impact, impact + 0.31))
                };
            }
            if t >= impact && *stage == 0 {
                *stage = 1;
                drain(drains, scene, d, -(*damage as f32));
                let victim = &mut scene.views[d];
                victim.morale = (victim.morale - *morale_loss).max(0);
                if let Some(label) = report.as_ref() {
                    if let Some(c) = &mut scene.caption {
                        c.text = format!("{label}　伤害 {damage}");
                    }
                }
                {
                    let special = blade.filter(|_| !*counter && *damage > 0);
                    if special.is_some() {
                        if let Some(technique) = scene
                            .techniques
                            .iter_mut()
                            .find(|e| e.caster == a && Some(e.skill) == special)
                        {
                            technique.recipients.push((d, true));
                        }
                    }
                    if *damage > 0 {
                        // Secondary victims never generate a second weapon sound or a second freeze.
                        if !secondary {
                            cues.push(Cue::Sfx(sound_weapon.bite()));
                            if heavy
                                && blade.is_none()
                                && (!weapon.projectile() || weapon == Weapon::Stone)
                            {
                                cues.push(Cue::HeavyContact);
                            }
                            if blade.is_some() {
                                scene.hold = scene
                                    .hold
                                    .max(weapon.stop(heavy, special.is_some()) - (t - impact));
                            }
                            if heavy {
                                scene.shake_dir = dir;
                            }
                        }
                        let force = (share.sqrt() * 0.68
                            + knockback(*damage) * 0.024
                            + if special.is_some() { 0.18 } else { 0. })
                        .clamp(0.13, 1.);
                        let incoming = Reaction {
                            direction: dir,
                            force: if heavy && blade.is_none() {
                                0.68 + 0.32 * force
                            } else {
                                force
                            },
                            weapon,
                            special: special.is_some(),
                        };
                        let room = scene.clearance(d, dir);
                        let victim = &mut scene.views[d];
                        victim.clearance = room;
                        victim.reaction = Some(incoming);
                        victim.facing = Dir::towards(dp, origin);
                        victim.pose = Pose::Hurt;
                        if lethal {
                            victim.knocked = Some(dir);
                        }
                        if let Some(art) = match special {
                            Some(Skill::Sweep) => Some(ImpactArt::Sweep),
                            Some(Skill::Spear) => Some(ImpactArt::Spear),
                            _ => None,
                        } {
                            scene.impacts.push(Impact {
                                caster: a,
                                defender: d,
                                art,
                                direction: dir,
                                primary: !secondary,
                                age: t - impact,
                            });
                        }
                    }
                    // 逐击报数时让上一击在下一击前淡出，防止同格数字堆叠。
                    scene.damage_float(d, *damage);
                    if report.is_some() {
                        scene.floats.last_mut().unwrap().life = STRIKE_END - 0.05;
                    }
                }
            }
            if *stage >= 1 {
                apply_drains(drains, scene, (t - impact) / DRAIN_SECONDS);
                let v = &mut scene.views[d];
                v.pose_time = t - impact;
                if let Some(r) = v.reaction {
                    (v.offset, v.lift) = v.recoil(r, v.pose_time);
                    if *stage == 1 && v.pose_time >= r.plant(v.knocked.is_some()) {
                        *stage = 2;
                        if v.knocked.is_some() {
                            cues.push(Cue::Sfx("armor_fall"));
                        } else if !secondary && r.force > 0.45 {
                            cues.push(Cue::Sfx("boot_dust"));
                        }
                    }
                }
            }
            if *linked {
                let (guard, wind, time) = if *counter {
                    (d, a, t)
                } else {
                    (a, d, (t - STRIKE_END).min(0.))
                };
                scene.views[guard].transfer = if (-0.375..IMPACT).contains(&time) {
                    Transfer::Guard(time)
                } else {
                    Transfer::None
                };
                scene.views[wind].transfer = if (-0.322..0.144).contains(&time) {
                    Transfer::Wind(time)
                } else {
                    Transfer::None
                };
            }
            if t >= blade.map_or(STRIKE_END, Skill::life) {
                apply_drains(drains, scene, 1.0);
                if !secondary {
                    let av = &mut scene.views[a];
                    av.offset = Vec2::ZERO;
                    av.lift = 0.;
                    av.pose = Pose::Idle;
                    av.special = None;
                    av.swing = None;
                }
                let dv = &mut scene.views[d];
                if dv.knocked.is_none() {
                    dv.offset = Vec2::ZERO;
                    dv.reaction = None;
                    dv.lift = 0.;
                    dv.pose = Pose::Idle;
                }
                return true;
            }
            false
        }
        BeatKind::Strategy {
            skill,
            target,
            caster,
            caption,
            fx: key,
            fx_len,
            hits,
            mp,
            morale_effect,
            ..
        } => {
            const CAST: f32 = 0.3;
            let c = *caster;
            let impact = skill.map_or(CAST + *fx_len * 0.5, Skill::contact);
            let end = skill.map_or((impact + 0.6).max(CAST + *fx_len), Skill::life);
            if first {
                if let Some(skill) = *skill {
                    if matches!(skill, Skill::Heal | Skill::Rally | Skill::Spell(_)) {
                        scene.views[c].special = Some(skill);
                        if scene.views[c].tile() != *target {
                            scene.views[c].facing = Dir::towards(scene.views[c].tile(), *target);
                        }
                    }
                    scene.techniques.push(TechniqueFx {
                        caster: c,
                        skill,
                        from: scene.views[c].pos + Vec2::splat(0.5),
                        to: tile_pos(*target) + Vec2::splat(0.5),
                        age: t,
                        recipients: hits
                            .iter()
                            .map(|h| {
                                (
                                    h.unit,
                                    h.success
                                        && (h.damage > 0
                                            || h.healed > 0
                                            || h.morale != 0
                                            || h.status.is_some()),
                                )
                            })
                            .collect(),
                    });
                }
                scene.views[c].pose = Pose::Attack;
                scene.views[c].pose_frame = 5;
                scene.views[c].mp = (scene.views[c].mp - *mp).max(0);
                scene.caption = Some(Caption {
                    text: caption.clone(),
                    age: 0.0,
                    life: end + 0.2,
                });
                if let Some(h) = hits.first() {
                    cues.push(Cue::Follow(scene.views[h.unit].tile()));
                }
            }
            scene.views[c].casting = t < impact;
            scene.views[c].pose_time = t;
            let audio = skill.and_then(Skill::spell_sounds);
            if first {
                if let Some(keys) = audio {
                    cues.push(Cue::Sfx(keys[0]));
                }
            }
            let release = match skill {
                Some(s @ Skill::Spell(_)) => s.launch(),
                Some(Skill::Heal | Skill::Rally) => impact * 0.52,
                _ => CAST,
            };
            if t >= release && *stage == 0 {
                *stage = 1;
                if let Some(keys) = audio {
                    cues.push(Cue::Sfx(keys[1]));
                } else if let Some(k) = key.as_deref() {
                    if skill.is_none() {
                        for h in hits.iter().filter(|h| h.success) {
                            scene.spawn_fx(k, scene.views[h.unit].pos, fx);
                        }
                    }
                    if let Some(s) = fx_sound(k) {
                        cues.push(Cue::Sfx(s));
                    }
                }
            }
            if t >= impact && *stage == 1 {
                *stage = 2;
                if scene.views[c].special.is_none() {
                    scene.views[c].pose = Pose::Idle;
                }
                let mut hurt = false;
                for h in hits.iter() {
                    let u = h.unit;
                    if !h.success {
                        scene.float(u, "失败", FloatKind::Miss);
                        continue;
                    }
                    if h.damage > 0 {
                        hurt = true;
                        scene.damage_float(u, h.damage);
                        let src = scene.views[c].tile();
                        let dir = dir_vec(src, scene.views[u].tile());
                        let room = scene.clearance(u, dir);
                        let victim = &mut scene.views[u];
                        victim.clearance = room;
                        victim.facing = Dir::towards(victim.tile(), src);
                        victim.pose = Pose::Hurt;
                        victim.reaction = Some(Reaction {
                            direction: dir,
                            force: (h.damage as f32 / victim.max_hp.max(1) as f32)
                                .sqrt()
                                .clamp(0.24, 0.86),
                            weapon: Weapon::Other,
                            special: true,
                        });
                        if (h.damage - h.healed) as f32 >= victim.hp {
                            victim.knocked = Some(dir);
                        }
                    }
                    if h.healed > 0 {
                        scene.float(u, format!("+{}", h.healed), FloatKind::Heal);
                    }
                    if h.morale != 0 {
                        if *morale_effect {
                            scene.float(u, text::morale_text(h.morale), FloatKind::Morale);
                            // Morale arrow (unless the strategy's own effect already is one).
                            let arrow = if h.morale > 0 {
                                "morale_up"
                            } else {
                                "morale_down"
                            };
                            if skill.is_none() && key.as_deref() != Some(arrow) {
                                let at = scene.views[u].pos;
                                scene.spawn_fx(arrow, at, fx);
                            }
                        }
                        let v = &mut scene.views[u];
                        v.morale = (v.morale + h.morale).clamp(0, 100);
                    }
                    if h.damage == 0 && h.healed == 0 && h.morale == 0 && h.status.is_none() {
                        if matches!(skill, Some(Skill::Rally | Skill::Heal)) {
                            if hits.len() == 1 {
                                scene.float(u, "已满", FloatKind::Info);
                            }
                        } else {
                            scene.float(u, "无效", FloatKind::Miss);
                        }
                    }
                    let delta = (h.healed - h.damage) as f32;
                    if delta != 0.0 {
                        drain(drains, scene, u, delta);
                    }
                }
                if hurt {
                    scene.shake_dir = dir_vec(scene.views[c].tile(), *target);
                    scene.hold = scene.hold.max((0.042 - (t - impact)).max(0.));
                }
                if let Some(keys) = audio {
                    if hits.iter().any(|h| {
                        h.success
                            && (h.damage > 0 || h.healed > 0 || h.morale != 0 || h.status.is_some())
                    }) {
                        cues.push(Cue::Sfx(keys[2]));
                    }
                } else if hurt {
                    cues.push(Cue::Sfx(sfx::HIT));
                }
            }
            if let Some(keys) = audio {
                if t >= end - 0.31 && *mark == 0 {
                    *mark = 1;
                    cues.push(Cue::Sfx(keys[3]));
                }
            }
            if *stage >= 2 {
                apply_drains(drains, scene, (t - impact) / DRAIN_SECONDS);
                let mut landed = false;
                for h in hits.iter().filter(|h| h.damage > 0) {
                    let v = &mut scene.views[h.unit];
                    v.pose_time = t - impact;
                    if let Some(r) = v.reaction {
                        (v.offset, v.lift) = r.stagger(v.pose_time, v.knocked.is_some());
                        v.offset *= v.clearance;
                        landed |= v.knocked.is_some() && v.pose_time >= 0.24;
                    }
                }
                if landed && *stage == 2 {
                    cues.push(Cue::Sfx("armor_fall"));
                    *stage = 3;
                }
            }
            if t >= end {
                apply_drains(drains, scene, 1.0);
                if scene.views[c].special.take().is_some() {
                    scene.views[c].pose = Pose::Idle;
                    scene.views[c].pose_time = 0.;
                }
                for h in hits.iter() {
                    let v = &mut scene.views[h.unit];
                    if v.pose == Pose::Hurt && v.knocked.is_none() {
                        v.pose = Pose::Idle;
                        v.offset = Vec2::ZERO;
                        v.lift = 0.;
                        v.reaction = None;
                    }
                }
                return true;
            }
            false
        }
        BeatKind::Item {
            user,
            target,
            caption,
            healed,
            morale,
            scroll,
        } => {
            scene.views[*user].pose_time = t;
            if first {
                scene.views[*user].pose = Pose::Attack;
                scene.views[*user].pose_frame = 4;
                scene.caption = Some(Caption {
                    text: caption.clone(),
                    age: 0.0,
                    life: 1.2,
                });
                cues.push(Cue::Follow(scene.views[*target].tile()));
            }
            if *scroll {
                // The strategy beat that follows shows the effect.
                if t >= 0.5 {
                    scene.views[*user].pose = Pose::Idle;
                    return true;
                }
                return false;
            }
            if t >= 0.2 && *stage == 0 {
                *stage = 1;
                let at = scene.views[*target].pos;
                if *healed > 0 {
                    scene.spawn_fx("heal", at, fx);
                    cues.push(Cue::Sfx(sfx::HEAL));
                } else if *morale > 0 {
                    scene.spawn_fx("morale_up", at, fx);
                    cues.push(Cue::Sfx(sfx::MORALE_UP));
                }
            }
            const SHOW: f32 = 0.45;
            if t >= SHOW && *stage == 1 {
                *stage = 2;
                scene.views[*user].pose = Pose::Idle;
                if *healed > 0 {
                    scene.float(*target, format!("+{healed}"), FloatKind::Heal);
                    drain(drains, scene, *target, *healed as f32);
                }
                if *morale != 0 {
                    scene.float(*target, text::morale_text(*morale), FloatKind::Morale);
                    let v = &mut scene.views[*target];
                    v.morale = (v.morale + *morale).clamp(0, 100);
                }
                if *healed == 0 && *morale == 0 {
                    scene.float(*target, "无效", FloatKind::Miss);
                }
            }
            if *stage >= 2 {
                apply_drains(drains, scene, (t - SHOW) / DRAIN_SECONDS);
            }
            if t >= 1.0 {
                apply_drains(drains, scene, 1.0);
                return true;
            }
            false
        }
        BeatKind::Regen(list) => {
            if first {
                let mut any_hp = false;
                for &(u, hp, mp, morale) in list.iter() {
                    if hp > 0 {
                        scene.float(u, format!("+{hp}"), FloatKind::Heal);
                        drain(drains, scene, u, hp as f32);
                        any_hp = true;
                    }
                    if mp > 0 {
                        scene.float(u, format!("策略 +{mp}"), FloatKind::Mp);
                        let v = &mut scene.views[u];
                        v.mp = (v.mp + mp).min(v.max_mp);
                    }
                    if morale > 0 {
                        scene.float(u, text::morale_text(morale), FloatKind::Morale);
                        let v = &mut scene.views[u];
                        v.morale = (v.morale + morale).min(100);
                    }
                }
                if any_hp {
                    cues.push(Cue::Sfx(sfx::HEAL));
                }
            }
            apply_drains(drains, scene, t / DRAIN_SECONDS);
            t >= 0.8
        }
        BeatKind::Halved(list) => {
            if first {
                let mut any_hp = false;
                for &(u, stat, delta) in list.iter() {
                    match stat {
                        HalveStat::Hp => {
                            scene.float(u, format!("兵力 {delta}"), FloatKind::Hit);
                            drain(drains, scene, u, delta as f32);
                            any_hp = true;
                        }
                        HalveStat::Morale => {
                            scene.float(u, text::morale_text(delta), FloatKind::Morale);
                            let v = &mut scene.views[u];
                            v.morale = (v.morale + delta).clamp(0, 100);
                        }
                    }
                }
                cues.push(Cue::Sfx(if any_hp {
                    sfx::HIT_HEAVY
                } else {
                    sfx::MORALE_DOWN
                }));
            }
            apply_drains(drains, scene, t / DRAIN_SECONDS);
            t >= 0.8
        }
        BeatKind::Confused(u) => {
            if first {
                let at = scene.views[*u].pos;
                scene.spawn_fx("confuse", at, fx);
                scene.float(*u, "混乱", FloatKind::Morale);
                scene.views[*u].confused = true;
                cues.push(Cue::Sfx(sfx::CONFUSE));
                cues.push(Cue::Follow(scene.views[*u].tile()));
            }
            t >= 0.8
        }
        BeatKind::Recovered(u) => {
            if first {
                scene.float(*u, "解除混乱", FloatKind::Info);
                scene.views[*u].confused = false;
            }
            t >= 0.6
        }
        BeatKind::Exp(list) => {
            if first {
                for &(u, amount) in list.iter() {
                    scene.float(u, format!("+{amount} 经验"), FloatKind::Exp);
                    let v = &mut scene.views[u];
                    v.exp = v.exp.saturating_add(amount);
                }
            }
            t >= 0.6
        }
        BeatKind::LevelUp {
            unit,
            popup,
            level,
            hp_gain,
            mp_gain,
        } => {
            if first {
                let at = scene.views[*unit].pos;
                scene.spawn_fx("levelup", at, fx);
                cues.push(Cue::Sfx(sfx::LEVELUP));
                cues.push(Cue::Follow(scene.views[*unit].tile()));
                let v = &mut scene.views[*unit];
                v.level = *level;
                v.max_hp += *hp_gain;
                v.hp = (v.hp + *hp_gain as f32).min(v.max_hp as f32);
                v.max_mp += *mp_gain;
                v.mp = (v.mp + *mp_gain).clamp(0, v.max_mp.max(0));
            }
            show_popup(popup, t, skip, scene)
        }
        BeatKind::Popup(p) => show_popup(p, t, skip, scene),
        BeatKind::Promoted { unit, popup, to } => {
            if first {
                let at = scene.views[*unit].pos;
                scene.spawn_fx("levelup", at, fx);
                cues.push(Cue::Sfx(sfx::LEVELUP));
                scene.views[*unit].class = to.clone();
            }
            show_popup(popup, t, skip, scene)
        }
        BeatKind::Retreat(u, earned) => {
            let u = *u;
            let down = scene.views[u].knocked.is_some();
            if first && *earned {
                scene.float(u, "魂魄 +1", FloatKind::Info);
            } else if first && !down {
                cues.push(Cue::Sfx(sfx::RETREAT));
                scene.float(u, "撤退", FloatKind::Info);
            }
            let len = if down { 0.39 } else { 0.7 };
            let k = (t / len).clamp(0., 1.);
            let v = &mut scene.views[u];
            match v.knocked {
                // The retreat is local: a short slide, settling into the dust at the point of impact.
                Some(dir) => {
                    v.pose = Pose::Hurt;
                    v.fall = k;
                    v.pose_time += dt;
                    v.offset = dir * v.clearance * (0.405 + 0.086 * (1. - (1. - k).powi(3)));
                    v.alpha = 1. - crate::performance::ease((k - 0.09) / 0.90);
                }
                // Retreat without a blow (event, rout): sink and fade.
                None => {
                    v.offset = vec2(0.0, ref_px(4.0 * k));
                    v.alpha = 1.0 - k;
                }
            }
            if t >= len {
                v.visible = false;
                v.alpha = 1.0;
                v.offset = Vec2::ZERO;
                v.knocked = None;
                v.reaction = None;
                v.lift = 0.;
                v.fall = 0.;
                v.pose = Pose::Idle;
                return true;
            }
            false
        }
        BeatKind::Spawn(units) => {
            if first {
                let n = units.len().max(1) as i32;
                let (sx, sy) = units.iter().fold((0, 0), |(x, y), &u| {
                    let p = scene.views[u].tile();
                    (x + p.x, y + p.y)
                });
                cues.push(Cue::Center(Pos::new(sx / n, sy / n)));
            }
            let fade = ((t - 0.3) / 0.6).clamp(0.0, 1.0);
            for &u in units.iter() {
                let v = &mut scene.views[u];
                v.visible = true;
                v.alpha = fade;
            }
            let tone = units
                .first()
                .map_or(Tone::Enemy, |&u| Tone::of(scene.views[u].side));
            let mut b = banner("援军抵达！", None, tone, 1.6);
            b.age = t;
            let done = show_banner(&b, first, skip && t > 0.9, scene, cues, Some(sfx::PHASE));
            if done {
                for &u in units.iter() {
                    scene.views[u].alpha = 1.0;
                }
            }
            done
        }
        BeatKind::Treasure { banner: b, gold } => {
            if first {
                scene.hud.gold_found += *gold;
            }
            b.age = t;
            show_banner(b, first, skip, scene, cues, Some(sfx::TREASURE))
        }
        BeatKind::Drama(scene_id, terrain) => {
            if first {
                cues.push(Cue::Drama(scene_id.clone(), terrain.clone()));
            }
            true
        }
        BeatKind::Terrain(pos) => {
            if first {
                cues.push(Cue::Center(*pos));
                cues.push(Cue::Terrain(*pos));
            }
            t >= TERRAIN_SECONDS || skip
        }
        BeatKind::Outcome(victory) => {
            if first {
                scene.outcome = Some(*victory);
                scene.outcome_age = 0.0;
                cues.push(Cue::Jingle(*victory));
            }
            let done = t >= OUTCOME_SECONDS || (skip && t > OUTCOME_MIN);
            if done {
                scene.outcome = None;
            }
            done
        }
    }
}

/// Show a banner whose age is already set; returns whether it has finished (a confirm press
/// dismisses it after a moment).
fn show_banner(
    b: &BannerView,
    first: bool,
    skip: bool,
    scene: &mut Scene,
    cues: &mut Vec<Cue>,
    sound: Option<&'static str>,
) -> bool {
    if first {
        if let Some(s) = sound {
            cues.push(Cue::Sfx(s));
        }
    }
    let done = b.age >= b.duration || (skip && b.age > 0.3);
    scene.banner = (!done).then(|| b.clone());
    done
}

fn show_popup(p: &mut Popup, t: f32, skip: bool, scene: &mut Scene) -> bool {
    p.age = t;
    let done = t >= POPUP_SECONDS || (skip && t > POPUP_MIN);
    scene.popup = (!done).then(|| p.clone());
    done
}

/// Sound of an effect strip.
pub fn fx_sound(key: &str) -> Option<&'static str> {
    Some(match key {
        "fire" => sfx::FIRE,
        "water" => sfx::WATER,
        "rock" => sfx::ROCK,
        "heal" => sfx::HEAL,
        "morale_up" => sfx::MORALE_UP,
        "morale_down" => sfx::MORALE_DOWN,
        "confuse" => sfx::CONFUSE,
        "arrow" => sfx::ARROW,
        "slash" => sfx::HIT,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::battle::testutil;
    use hero_core::battle::StrategyHit;

    #[test]
    fn breathing_pauses_on_contact_and_resumes_from_neutral_after_acting() {
        let (_, state) = testutil::sishui();
        let mut scene = Scene::new(&state);
        let id = scene.views.iter().position(|v| v.visible).unwrap();
        scene.breathe(0.8);
        scene.sync(&state);
        scene.hold = 0.06;
        let dt = scene.motion_dt(0.03);
        scene.breathe(dt);
        assert_eq!(scene.views[id].rest_time, 0.8);
        for pose in [Pose::Walk, Pose::Attack, Pose::Hurt] {
            scene.views[id].pose = pose;
            scene.breathe(0.1);
            assert_eq!(scene.views[id].rest_time, 0.);
            scene.views[id].pose = Pose::Idle;
            scene.breathe(0.1);
            assert_eq!(scene.views[id].rest_time, 0.1);
        }
        scene.views[id].knocked = Some(Vec2::X);
        scene.breathe(0.1);
        assert_eq!(scene.views[id].rest_time, 0.);
    }

    #[test]
    fn contact_holds_the_tip_once_even_when_a_frame_crosses_impact() {
        let (_, state) = testutil::sishui();
        let fx = BTreeMap::new();
        for (counter, damage, over) in [
            (false, 320, 0.011),
            (true, 320, 0.02),
            (false, 320, 0.16),
            (false, 80, 0.012),
            (true, 0, 0.012),
        ] {
            let mut scene = Scene::new(&state);
            scene.views[0].class = "serpent_guard".into();
            scene.views[1].hp = 800.;
            scene.views[1].max_hp = 800;
            let mut events = EventPlayer::default();
            events.push(vec![Beat::new(BeatKind::Strike {
                attacker: 0,
                defender: 1,
                report: None,
                damage,
                morale_loss: 2,
                ranged: false,
                counter,
                wave_origin: None,
            })]);
            let mut cues = vec![];
            events.update(IMPACT + over, false, &mut scene, &fx, &mut cues);
            let stop = if damage > 0 {
                Weapon::Spear.stop(damage >= 300, false)
            } else {
                0.
            };
            assert!((scene.hold - (stop - over).max(0.)).abs() < 0.0001);
            assert!((scene.views[0].pose_time - IMPACT - (over - stop).max(0.)).abs() < 0.0001);
            assert_eq!(scene.views[1].reaction.is_some(), damage > 0);
            if scene.hold > 0. {
                assert_eq!(scene.views[1].offset, Vec2::ZERO);
                let dt = scene.motion_dt(0.01);
                assert_eq!(dt, 0.);
                events.update(dt, false, &mut scene, &fx, &mut cues);
                assert_eq!(scene.views[0].pose_time, IMPACT);
            }
            let dt = scene.motion_dt(1.);
            events.update(dt, false, &mut scene, &fx, &mut cues);
            assert!(events.is_idle());
            assert_eq!(scene.views[1].hp, 800. - damage as f32);
            assert_eq!(scene.views[0].lift, 0.);
            assert_eq!(
                cues.iter().filter(|c| **c == Cue::HeavyContact).count(),
                usize::from(damage >= 300)
            );
            assert_eq!(
                cues.iter()
                    .filter(|c| **c == Cue::Sfx("lance_bite"))
                    .count(),
                usize::from(damage > 0)
            );
        }
    }

    #[test]
    fn counter_carries_the_guard_and_windup_across_the_beat_boundary() {
        use super::super::troops::whole_source;
        let (pack, mut state) = testutil::sishui();
        let fx = BTreeMap::new();
        let strike = |attacker, defender, damage, counter| BattleEvent::Strike {
            attacker,
            defender,
            damage,
            morale_loss: 0,
            counter,
        };
        for (i, class) in ["short_infantry", "long_infantry"].into_iter().enumerate() {
            let u = &mut state.units[i];
            u.pos = Pos::new(i as i32, 1);
            u.hp = 1300;
            u.max_hp = 1300;
            u.class = class.into();
        }
        let mut scene = Scene::new(&state);
        let beats = plan(
            &[strike(0, 1, 175, false), strike(1, 0, 474, true)],
            &state,
            &pack,
            &fx,
        );
        assert!(beats[0].links_to(&beats[1], &scene));
        let unrelated = plan(
            &[strike(1, 2, 175, true), strike(1, 0, 175, false)],
            &state,
            &pack,
            &fx,
        );
        assert!(unrelated.iter().all(|b| !beats[0].links_to(b, &scene)));
        let mut player = EventPlayer::default();
        player.push(beats);
        let mut cues = vec![];
        let sample = |scene: &Scene| {
            [0, 1].map(|i| {
                let v = &scene.views[i];
                let body = v.stance(i == 1, v.combat_lean(i == 1));
                let shoulder = body.upper(vec2(0., -92.)) + v.offset * 128.;
                let cell = whole_source(&v.class, v, false).unwrap();
                assert!(!v.resting() && cell.y > 0.);
                (shoulder, cell)
            })
        };
        // 快进到收势最后一毫秒，再跨入反击的第零帧。
        let stop = Weapon::Other.stop(false, false);
        player.update(STRIKE_END + stop - 0.001, false, &mut scene, &fx, &mut cues);
        let before = sample(&scene);
        player.update(0.002, false, &mut scene, &fx, &mut cues);
        assert_eq!(scene.views[1].pose, Pose::Attack);
        assert_eq!(scene.views[1].pose_time, 0.);
        for ((p, old), (q, new)) in before.into_iter().zip(sample(&scene)) {
            assert_eq!(old, new);
            assert!(p.distance(q) < 0.1);
        }
        player.update(IMPACT, false, &mut scene, &fx, &mut cues);
        assert!(scene.views[..2]
            .iter()
            .all(|v| v.transfer == Transfer::None));
        assert!(scene.views[0].stance(false, 0.).shift.y > 3.);
        let dt = scene.motion_dt(1.);
        player.update(dt, false, &mut scene, &fx, &mut cues);
        assert!(player.is_idle() && scene.views[..2].iter().all(UnitView::resting));
        assert_eq!((scene.views[0].hp, scene.views[1].hp), (826., 1125.));
        for cue in [
            Cue::Sfx("armor_hit"),
            Cue::Sfx("lance_bite"),
            Cue::HeavyContact,
        ] {
            assert_eq!(cues.iter().filter(|c| **c == cue).count(), 1);
        }
    }

    #[test]
    fn knockback_grows_with_damage() {
        assert_eq!(knockback(50), 0.0);
        assert_eq!(knockback(99), 0.0);
        assert_eq!(knockback(100), 3.0);
        assert_eq!(knockback(299), 3.0);
        assert_eq!(knockback(300), 6.0);
        assert!(knockback(600) > knockback(400));
        assert_eq!(knockback(100_000), 16.0);
    }

    /// A `halve` event shows what it took: red troop numbers (the bar draining) or a morale
    /// figure, grouped into one beat for the whole side.
    #[test]
    fn a_halving_says_what_it_took_from_each_unit() {
        let (pack, state) = testutil::sishui();
        let foe = state
            .units
            .iter()
            .position(|u| u.side == Side::Enemy)
            .unwrap();
        let ev = vec![
            BattleEvent::Halved {
                unit: foe,
                stat: HalveStat::Hp,
                from: 200,
                to: 100,
            },
            BattleEvent::Halved {
                unit: foe,
                stat: HalveStat::Morale,
                from: 100,
                to: 50,
            },
        ];
        let beats = plan(&ev, &state, &pack, &BTreeMap::new());
        assert_eq!(beats.len(), 1, "one beat for the one side");
        assert!(
            matches!(&beats[0].kind, BeatKind::Halved(l) if l.len() == 2),
            "{:?}",
            beats[0].kind
        );

        // Playing it drains the HP bar and takes the morale down with it.
        let mut scene = Scene::new(&state);
        let (hp, morale) = (scene.views[foe].hp, scene.views[foe].morale);
        let mut player = EventPlayer::default();
        player.push(beats);
        let mut cues = Vec::new();
        run(&mut player, &mut scene, &mut cues, 600);
        assert_eq!(scene.views[foe].hp, hp - 100.0, "the troop bar drained");
        assert_eq!(scene.views[foe].morale, morale - 50, "the morale bar fell");
        assert!(cues.contains(&Cue::Sfx(sfx::HIT_HEAVY)));
        let texts: Vec<&str> = scene.floats.iter().map(|f| f.text.as_str()).collect();
        assert!(texts.contains(&"兵力 -100"), "{texts:?}");
    }

    #[test]
    fn plan_merges_regeneration_and_exp_and_keeps_order() {
        let (pack, state) = testutil::sishui();
        let ev = vec![
            BattleEvent::PhaseStart {
                side: Side::Player,
                turn: 2,
            },
            BattleEvent::Regenerated {
                unit: 0,
                hp: 50,
                mp: 0,
                morale: 10,
            },
            BattleEvent::Regenerated {
                unit: 1,
                hp: 20,
                mp: 1,
                morale: 0,
            },
            BattleEvent::Strike {
                attacker: 1,
                defender: 4,
                damage: 120,
                morale_loss: 5,
                counter: false,
            },
            BattleEvent::ExpGained { unit: 1, amount: 6 },
            BattleEvent::ExpGained { unit: 0, amount: 8 },
            BattleEvent::Drama {
                scene: "sishui_duel".into(),
                terrain: BTreeMap::new(),
            },
            BattleEvent::Victory,
        ];
        let beats = plan(&ev, &state, &pack, &BTreeMap::new());
        let kinds: Vec<&str> = beats
            .iter()
            .map(|b| match &b.kind {
                BeatKind::Phase { .. } => "phase",
                BeatKind::Regen(l) if l.len() == 2 => "regen2",
                // Far apart in the fixture, so the strike is shown as a ranged one.
                BeatKind::Strike { ranged: true, .. } => "strike",
                BeatKind::Exp(l) if l.len() == 2 => "exp2",
                BeatKind::Drama(..) => "drama",
                BeatKind::Outcome(true) => "victory",
                _ => "other",
            })
            .collect();
        assert_eq!(
            kinds,
            ["phase", "regen2", "strike", "exp2", "drama", "victory"]
        );
    }

    /// Run the player until it is idle or blocked, collecting cues.
    fn run(player: &mut EventPlayer, scene: &mut Scene, cues: &mut Vec<Cue>, max_frames: usize) {
        let fx = BTreeMap::new();
        for _ in 0..max_frames {
            if player.is_idle() || player.is_blocked() {
                return;
            }
            player.update(1.0 / 60.0, false, scene, &fx, cues);
            scene.tick(1.0 / 60.0);
        }
        panic!("event queue did not settle");
    }

    #[test]
    fn queue_animates_in_order_and_waits_for_dramas() {
        let (pack, state) = testutil::sishui();
        let mut scene = Scene::new(&state);
        let guan_yu = state.find_unit("guan_yu").unwrap();
        let foe = state
            .units
            .iter()
            .position(|u| u.side == Side::Enemy)
            .unwrap();
        let start = state.units[guan_yu].pos;
        let path = vec![start, start.offset(0, -1), start.offset(0, -2)];
        let hp = scene.views[foe].hp;
        let ev = vec![
            BattleEvent::Moved {
                unit: guan_yu,
                path: path.clone(),
            },
            BattleEvent::Strike {
                attacker: guan_yu,
                defender: foe,
                damage: hp as i32 + 10,
                morale_loss: 50,
                counter: false,
            },
            BattleEvent::Retreated { unit: foe },
            BattleEvent::Drama {
                scene: "sishui_duel".into(),
                terrain: BTreeMap::new(),
            },
            BattleEvent::Victory,
        ];
        let mut player = EventPlayer::default();
        player.push(plan(&ev, &state, &pack, &BTreeMap::new()));
        assert!(!player.is_idle());
        let mut cues = Vec::new();
        run(&mut player, &mut scene, &mut cues, 2000);

        // Walked to the last tile, the defeated unit settled and faded out.
        assert_eq!(scene.views[guan_yu].tile(), start.offset(0, -2));
        assert!(!scene.views[foe].visible);
        assert_eq!(scene.views[foe].hp, 0.0);
        // Blocked at the drama; nothing after it has run yet.
        assert!(player.is_blocked());
        assert_eq!(
            cues.last(),
            Some(&Cue::Drama("sishui_duel".into(), BTreeMap::new()))
        );
        let hit = cues
            .iter()
            .position(|c| matches!(c, Cue::Sfx("arrow_bite" | "armor_hit")))
            .unwrap();
        let fall = cues
            .iter()
            .position(|c| *c == Cue::Sfx("armor_fall"))
            .unwrap();
        assert!(hit < fall && !cues.contains(&Cue::Sfx(sfx::RETREAT)));
        assert!(!cues.contains(&Cue::Jingle(true)));

        assert!(!player.take_finished());

        player.resume();
        cues.clear();
        run(&mut player, &mut scene, &mut cues, 2000);
        assert!(player.is_idle());
        assert_eq!(cues, vec![Cue::Jingle(true)]);
        assert_eq!(scene.outcome, None);
        assert!(player.take_finished());
        assert!(!player.take_finished());
    }

    /// Regression: a batch whose last beat is a drama (a `reach` event running `[drama]` after
    /// a move) runs dry when the overlay closes, without another `update`. The screen must
    /// still learn that it finished, or the move never opens the command menu (soft lock in
    /// `Mode::Walking`).
    #[test]
    fn a_batch_ending_in_a_drama_finishes_when_resumed() {
        let (pack, state) = testutil::sishui();
        let mut scene = Scene::new(&state);
        let gy = state.find_unit("guan_yu").unwrap();
        let start = state.units[gy].pos;
        let ev = vec![
            BattleEvent::Moved {
                unit: gy,
                path: vec![start, start.offset(0, -1)],
            },
            BattleEvent::Drama {
                scene: "sishui_duel".into(),
                terrain: BTreeMap::new(),
            },
        ];
        let mut player = EventPlayer::default();
        assert!(!player.take_finished(), "nothing was pushed");
        player.push(plan(&ev, &state, &pack, &BTreeMap::new()));
        assert!(!player.take_finished());
        let mut cues = Vec::new();
        run(&mut player, &mut scene, &mut cues, 600);
        assert!(player.is_blocked());
        assert_eq!(
            cues.last(),
            Some(&Cue::Drama("sishui_duel".into(), BTreeMap::new()))
        );
        assert!(!player.take_finished(), "the drama is still open");

        player.resume();
        assert!(player.is_idle());
        assert!(player.take_finished());
        assert!(!player.take_finished(), "reported once");
    }

    #[test]
    fn a_batch_with_nothing_to_animate_finishes_at_once() {
        let mut player = EventPlayer::default();
        player.push(Vec::new());
        assert!(player.take_finished());
        assert!(!player.take_finished());
    }

    #[test]
    fn strategy_misses_and_heals_are_shown() {
        let (pack, state) = testutil::sishui();
        let mut scene = Scene::new(&state);
        let foe = state
            .units
            .iter()
            .position(|u| u.side == Side::Enemy)
            .unwrap();
        let hp = scene.views[1].hp;
        scene.views[1].hp = hp - 100.0;
        let ev = vec![BattleEvent::StrategyUsed {
            caster: 0,
            strategy: "scorch".into(),
            target: state.units[foe].pos,
            hits: vec![
                StrategyHit {
                    unit: foe,
                    success: false,
                    damage: 0,
                    healed: 0,
                    morale: 0,
                    status: None,
                },
                StrategyHit {
                    unit: 1,
                    success: true,
                    damage: 0,
                    healed: 60,
                    morale: 0,
                    status: None,
                },
            ],
        }];
        let mut player = EventPlayer::default();
        player.push(plan(&ev, &state, &pack, &BTreeMap::new()));
        let mut cues = Vec::new();
        let fx = BTreeMap::new();
        let mut texts = Vec::new();
        for _ in 0..600 {
            if player.is_idle() {
                break;
            }
            player.update(1.0 / 60.0, false, &mut scene, &fx, &mut cues);
            texts.extend(scene.floats.iter().map(|f| f.text.clone()));
        }
        assert!(player.is_idle());
        assert!(texts.iter().any(|t| t == "失败"));
        assert!(texts.iter().any(|t| t == "+60"));
        assert_eq!(scene.views[1].hp, hp - 40.0);
    }

    #[test]
    fn successive_hits_report_two_attackers_and_one_defeat() {
        let (pack, mut state) = testutil::sishui();
        state.battle_id = "c0_s0_b5".into();
        let d = state.find_unit("guan_yu").unwrap();
        let enemy: Vec<_> = state
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy)
            .take(2)
            .map(|u| u.id)
            .collect();
        state.units[d].pos = Pos::new(5, 5);
        state.units[d].hp = 100;
        let mut events = vec![];
        for (i, &a) in enemy.iter().enumerate() {
            state.units[a].ai_pos = Some(Pos::new(17, 10));
            state.units[a].pos = Pos::new(4 + 2 * i as i32, 5);
            state.units[a].class = "short_infantry".into();
            events.push(BattleEvent::Strike {
                attacker: a,
                defender: d,
                damage: [45, 75][i],
                morale_loss: 2,
                counter: false,
            });
        }
        events.push(BattleEvent::Retreated { unit: d });
        let fx = BTreeMap::new();
        let mut scene = Scene::new(&state);
        let mut player = EventPlayer::default();
        let beats = plan(&events, &state, &pack, &fx);
        assert_eq!(beats.len(), 3);
        player.push(beats);
        let mut cues = vec![];
        let mut seen = vec![];
        let mut held = 0;
        for _ in 0..180 {
            let dt = scene.motion_dt(1. / 60.);
            if dt == 0. {
                held += 1;
            }
            scene.tick(dt);
            let start = cues.len();
            player.update(dt, false, &mut scene, &fx, &mut cues);
            assert!(scene.views.iter().filter(|v| v.swing.is_some()).count() <= 1);
            if cues[start..].contains(&Cue::Sfx("armor_hit")) {
                let label = &scene.caption.as_ref().unwrap().text;
                assert!(label.contains(&format!("第{}击", seen.len() + 1)));
                assert_eq!(scene.floats.len(), 1, "同一目标上只显示当前伤害");
                let hit = scene.floats.last().unwrap().text.clone();
                assert!(label.ends_with(&hit));
                seen.push(hit);
            }
            if let Some(dir) = scene.views[d].knocked {
                assert_eq!(dir, Vec2::NEG_X);
                assert!(scene.views[d].offset.length() < 0.18);
                assert_eq!(scene.views[d].pose, Pose::Hurt);
            }
        }
        assert_eq!(seen, ["45", "75"]);
        assert!(held > 0 && player.is_idle() && !scene.views[d].visible);
        assert_eq!(scene.views[d].hp, 0.);
        assert_eq!(
            cues.iter()
                .filter(|c| **c == Cue::Sfx("armor_fall"))
                .count(),
            1
        );
        assert!(!cues.contains(&Cue::Sfx(sfx::RETREAT)));
    }

    #[test]
    fn pass_walks_together_but_does_not_move_into_a_falling_soldier() {
        let (pack, mut state) = testutil::sishui();
        state.battle_id = "c0_s0_b5".into();
        let g = state.find_unit("guan_yu").unwrap();
        let mut enemies = state
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy)
            .map(|u| u.id);
        let (front, rear) = (enemies.next().unwrap(), enemies.next().unwrap());
        let pos = |x| Pos::new(x, 5);
        state.units[g].pos = pos(6);
        state.units[front].ai_pos = Some(pos(17));
        state.units[front].pos = pos(4);
        state.units[front].hp = 5;
        state.units[rear].pos = pos(3);
        let walk = |unit, x| BattleEvent::Moved {
            unit,
            path: vec![pos(x), pos(x + 1)],
        };
        let strike = |attacker, defender, counter| BattleEvent::Strike {
            attacker,
            defender,
            damage: 10,
            morale_loss: 1,
            counter,
        };
        let events = [
            walk(front, 4),
            walk(rear, 3),
            strike(front, g, false),
            strike(g, front, true),
            BattleEvent::Retreated { unit: front },
            walk(rear, 4),
            strike(rear, g, false),
        ];
        let fx = BTreeMap::new();
        let mut scene = Scene::new(&state);
        let mut player = EventPlayer::default();
        let beats = plan(&events, &state, &pack, &fx);
        assert_eq!(beats.len(), 6);
        assert!(matches!(&beats[0].kind,BeatKind::Together(v) if v.len()==2));
        player.push(beats);
        let mut captions = vec![];
        for _ in 0..360 {
            let dt = scene.motion_dt(1. / 60.);
            scene.tick(dt);
            player.update(dt, false, &mut scene, &fx, &mut Vec::new());
            if scene.views[rear].pos.x > 4. {
                assert!(!scene.views[front].visible);
            }
            if let Some(c) = &scene.caption {
                if c.text.contains("伤害") && captions.last() != Some(&c.text) {
                    captions.push(c.text.clone());
                }
            }
        }
        assert_eq!(captions.len(), 3);
        assert!(
            captions[0].starts_with("第1击")
                && captions[1].starts_with("反击")
                && captions[2].starts_with("第2击")
        );
        assert!(player.is_idle() && !scene.views[front].visible);
        assert_eq!(scene.views[rear].tile(), pos(5));
        assert_eq!(scene.views[g].hp, state.units[g].hp as f32 - 20.);
    }

    #[test]
    fn cleave_times_each_impact_by_distance_even_when_fast_forwarding() {
        let (pack, mut state) = testutil::sishui();
        let caster = state
            .units
            .iter()
            .find(|u| u.side == Side::Enemy)
            .unwrap()
            .id;
        let g = state.find_unit("guan_yu").unwrap();
        let z = state.find_unit("zhang_fei").unwrap();
        state.units[caster].pos = Pos::new(3, 5);
        state.units[g].pos = Pos::new(4, 5);
        state.units[z].pos = Pos::new(8, 5);
        let hit = |unit, damage| StrategyHit {
            unit,
            success: true,
            damage,
            healed: 0,
            morale: -12,
            status: None,
        };
        let events = [BattleEvent::PassCleave {
            caster,
            end: Pos::new(8, 5),
            hits: vec![hit(g, 80), hit(z, 37)],
        }];
        let fx = BTreeMap::new();
        for dt in [1. / 60., 0.96] {
            let mut scene = Scene::new(&state);
            let mut player = EventPlayer::default();
            player.push(plan(&events, &state, &pack, &fx));
            let mut cues = vec![];
            let mut first = false;
            let mut both = false;
            let mut audio = Vec::new();
            let mut frames = Vec::new();
            for i in 0..160 {
                let start = cues.len();
                let step = scene.motion_dt(dt);
                scene.tick(step);
                player.update(step, dt > 0.5, &mut scene, &fx, &mut cues);
                for cue in &cues[start..] {
                    if let Cue::Sfx(k) = cue {
                        audio.push(format!("{i}={k}"));
                    }
                }
                if let Some(v) = scene.cleave {
                    frames.push((59.*(v.age/super::super::cleave::LIFE).min(1.)).round() as usize);
                    assert_eq!(scene.views[caster].pose, Pose::Attack);
                    assert_eq!(v.age, scene.views[caster].pose_time);
                }
                if let Some(c) = &scene.caption {
                    if c.text.ends_with("-80") {
                        first = true;
                        assert_eq!(scene.views[z].hp, state.units[z].hp as f32);
                        assert_eq!(scene.impacts[0].defender, g);
                    }
                    if !both && c.text.ends_with("-37") {
                        both = true;
                        assert!(c.text.contains("-80"));
                        assert_eq!(scene.impacts.len(), 2);
                        assert_eq!(scene.impacts[1].defender, z);
                        assert!(scene.impacts.iter().all(|i| i.art == ImpactArt::Cleave));
                    }
                }
                if player.is_idle() {
                    break;
                }
            }
            assert!((dt > 0.5 || first) && both && player.is_idle());
            assert!(scene.cleave.is_none());
            for (id, dmg) in [(g, 80), (z, 37)] {
                assert_eq!(scene.views[id].hp, (state.units[id].hp - dmg) as f32);
                assert_eq!(scene.views[id].morale, state.units[id].morale - 12);
            }
            if dt < 0.5 && std::env::var_os("SHIN_DEV_CONTACTS").is_some() {
                eprintln!("试听 hua {} {frames:?}", audio.join(","));
            }
            for key in [
                "draw_steel",
                "blade_wind",
                "blade_bite",
                "armor_hit",
                "boot_dust",
            ] {
                assert_eq!(cues.iter().filter(|c| **c == Cue::Sfx(key)).count(), 1);
            }
        }
    }

    #[test]
    fn one_phoenix_follows_a_group_with_independent_healing_and_misses() {
        let (pack, state) = testutil::sishui();
        let ids = ["liu_bei", "guan_yu", "zhang_fei"].map(|name| state.find_unit(name).unwrap());
        let [l, g, z] = ids;
        let events = [BattleEvent::StrategyUsed {
            caster: l,
            strategy: "rally_army".into(),
            target: state.units[l].pos,
            hits: ids
                .iter()
                .zip([12, 27, 0])
                .map(|(&unit, healed)| StrategyHit {
                    unit,
                    success: unit != z,
                    healed,
                    damage: 0,
                    morale: 0,
                    status: None,
                })
                .collect(),
        }];
        let fx = BTreeMap::new();
        for dt in [1. / 60., 0.2, 1.1] {
            let mut scene = Scene::new(&state);
            for i in ids {
                scene.views[i].hp -= 60.;
            }
            let mut player = EventPlayer::default();
            player.push(plan(&events, &state, &pack, &fx));
            let mut cues = vec![];
            let mut numbers = vec![];
            for _ in 0..125 {
                scene.tick(dt);
                let old = scene.floats.len();
                player.update(dt, false, &mut scene, &fx, &mut cues);
                numbers.extend(scene.floats[old..].iter().map(|f| f.text.clone()));
                if let Some(e) = scene.techniques.first() {
                    assert_eq!(scene.techniques.len(), 1);
                    assert_eq!(e.skill, Skill::Rally);
                    assert_eq!(scene.views[l].pose, Pose::Attack);
                    assert_eq!(scene.views[l].special, Some(Skill::Rally));
                    assert_eq!(e.recipients, [(l, true), (g, true), (z, false)]);
                    if e.age < e.skill.contact() {
                        assert!(numbers.is_empty());
                    }
                }
                if player.is_idle() {
                    break;
                }
            }
            assert!(player.is_idle());
            assert!(scene.techniques.is_empty());
            assert_eq!(numbers, ["+12", "+27", "失败"]);
            for (id, hp) in ids.iter().zip([12, 27, 0]) {
                assert_eq!(scene.views[*id].hp, (state.units[*id].hp - 60 + hp) as f32);
            }
        }
    }

    #[test]
    fn strategy_kill_stays_down_until_removal() {
        let (pack, state) = testutil::sishui();
        let d = state
            .units
            .iter()
            .find(|u| u.side == Side::Enemy)
            .unwrap()
            .id;
        let mut scene = Scene::new(&state);
        let mut player = EventPlayer::default();
        let events = [BattleEvent::StrategyUsed {
            caster: 0,
            strategy: "scorch".into(),
            target: state.units[d].pos,
            hits: vec![StrategyHit {
                unit: d,
                success: true,
                damage: state.units[d].hp,
                healed: 0,
                morale: 0,
                status: None,
            }],
        }];
        let mut cues = vec![];
        player.push(plan(&events, &state, &pack, &BTreeMap::new()));
        run(&mut player, &mut scene, &mut cues, 400);
        let fallen = &scene.views[d];
        assert_eq!(fallen.pose, Pose::Hurt);
        assert!(fallen.knocked.is_some() && fallen.lift == 0.);
        assert_eq!(fallen.hp, 0.);
        assert_eq!(
            cues.iter()
                .filter(|c| **c == Cue::Sfx("armor_fall"))
                .count(),
            1
        );
        player.push(vec![Beat::new(BeatKind::Retreat(d, false))]);
        run(&mut player, &mut scene, &mut cues, 200);
        assert!(!scene.views[d].visible);
        assert!(!cues.contains(&Cue::Sfx(sfx::RETREAT)));
    }

    #[test]
    fn blade_sweep_strikes_at_the_wave_front_and_recovers_once() {
        let (pack, mut state) = testutil::sishui();
        let gy = state.find_unit("guan_yu").unwrap();
        state.units[gy].class = "azure_dragon".into();
        let victims: Vec<_> = state
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy)
            .take(3)
            .map(|u| u.id)
            .collect();
        assert_eq!(victims.len(), 3);
        state.units[gy].pos = Pos::new(2, 4);
        for (&id, pos) in victims
            .iter()
            .zip([Pos::new(3, 4), Pos::new(4, 4), Pos::new(4, 5)])
        {
            state.units[id].pos = pos;
        }
        let mut events = vec![BattleEvent::Technique {
            unit: gy,
            sweep: true,
            title: "横扫".into(),
        }];
        for &defender in &victims {
            events.push(BattleEvent::Strike {
                attacker: gy,
                defender,
                damage: 20,
                morale_loss: 0,
                counter: false,
            });
        }
        let fx = BTreeMap::new();
        for dt in [1. / 60., 1. / 24., 0.97, 1.65] {
            let mut scene = Scene::new(&state);
            let mut player = EventPlayer::default();
            player.push(plan(&events, &state, &pack, &fx));
            let mut seen = [false; 3];
            let mut cues = vec![];
            let mut spent = 0.;
            for i in 0..128 {
                let delta = scene.motion_dt(dt);
                if i > 0 {
                    spent += delta;
                }
                scene.tick(delta);
                player.update(delta, dt > 0.5, &mut scene, &fx, &mut cues);
                let v = &scene.views[gy];
                if let Some(e) = scene.techniques.first() {
                    assert_eq!(scene.techniques.len(), 1);
                    assert_eq!(e.skill, Skill::Sweep);
                    assert_eq!(
                        e.to,
                        tile_pos(state.units[victims[0]].pos) + Vec2::splat(0.5)
                    );
                    if e.age < e.skill.life() {
                        assert_eq!(v.pose, Pose::Attack);
                        assert!(v.swing.is_none());
                        assert!((v.pose_time - e.age).abs() < 0.0001);
                    }
                    assert!((spent - e.age).abs() < 0.0001);
                }
                for (j, &id) in victims.iter().enumerate() {
                    let at = [0.56, 0.675, 0.56 + 0.115 * 2f32.sqrt()][j];
                    if let Some(hit) = scene.impacts.iter().find(|h| h.defender == id) {
                        if !seen[j] {
                            assert!(
                                (spent - at - hit.age).abs() < 0.001,
                                "dt={dt} j={j} t={spent} at={at} hit={}",
                                hit.age
                            );
                            assert_eq!(hit.primary, j == 0);
                            assert_eq!(hit.art, ImpactArt::Sweep);
                            if spent < Skill::Sweep.life() {
                                assert_eq!(scene.views[id].pose, Pose::Hurt);
                                assert!(scene.views[id].reaction.is_some());
                            }
                            seen[j] = true;
                        }
                    }
                    if spent < at && !player.is_idle() {
                        assert!(!seen[j]);
                        assert_eq!(scene.views[id].hp, state.units[id].hp as f32);
                    }
                }
                if player.is_idle() {
                    break;
                }
            }
            assert!(player.is_idle() && seen.iter().all(|v| *v));
            assert_eq!(scene.views[gy].pose, Pose::Idle);
            assert!(scene.views[gy].special.is_none());
            assert_eq!(
                cues.iter()
                    .filter(|c| **c == Cue::Sfx("draw_steel"))
                    .count(),
                1
            );
            assert!(scene.floats.len() <= 3);
            for &id in &victims {
                assert_eq!(scene.views[id].hp, (state.units[id].hp - 20) as f32);
            }
            scene.tick(2.);
            assert!(scene.techniques.is_empty() && scene.impacts.is_empty());
        }
    }

    #[test]
    fn only_the_critical_spear_strike_emits_sparks() {
        let (pack, mut state) = testutil::sishui();
        let z = state.find_unit("zhang_fei").unwrap();
        state.units[z].class = "serpent_guard".into();
        let enemy = state
            .units
            .iter()
            .find(|u| u.side == Side::Enemy)
            .unwrap()
            .id;
        for (critical, damage) in [(false, 30), (true, 0), (true, 60)] {
            let mut events = Vec::new();
            if critical {
                events.push(BattleEvent::Technique {
                    unit: z,
                    sweep: false,
                    title: "破阵 · 暴击".into(),
                });
            }
            events.push(BattleEvent::Strike {
                attacker: z,
                defender: enemy,
                damage,
                morale_loss: 0,
                counter: false,
            });
            events.push(BattleEvent::Strike {
                attacker: enemy,
                defender: z,
                damage: 10,
                morale_loss: 0,
                counter: true,
            });
            let mut scene = Scene::new(&state);
            let mut player = EventPlayer::default();
            let fx = BTreeMap::new();
            player.push(plan(&events, &state, &pack, &fx));
            let mut seen = false;
            for _ in 0..55 {
                scene.tick(0.04);
                player.update(0.04, false, &mut scene, &fx, &mut Vec::new());
                for hit in &scene.impacts {
                    assert_eq!(hit.defender, enemy);
                    assert!(hit.primary && hit.art == ImpactArt::Spear);
                    seen = true;
                }
            }
            assert_eq!(seen, critical && damage > 0);
            assert!(scene.impacts.is_empty());
        }
    }

    #[test]
    fn enhanced_hits_show_red_numbers_and_shake_on_heavy_blows() {
        let (pack, state) = testutil::sishui();
        let gy = state.find_unit("guan_yu").unwrap();
        let foe = state
            .units
            .iter()
            .position(|u| u.side == Side::Enemy)
            .unwrap();
        let max = state.units[foe].max_hp;
        let strike = |damage: i32| BattleEvent::Strike {
            attacker: gy,
            defender: foe,
            damage,
            morale_loss: 0,
            counter: false,
        };
        // Floats and the most shake seen while one strike plays.
        let play = |enhanced: bool, damage: i32| {
            let mut scene = Scene::new(&state);
            scene.enhanced = enhanced;
            let mut player = EventPlayer::default();
            player.push(plan(&[strike(damage)], &state, &pack, &BTreeMap::new()));
            let (mut floats, mut shake) = (Vec::new(), 0.0f32);
            for _ in 0..600 {
                if player.is_idle() {
                    break;
                }
                player.update(
                    1.0 / 60.0,
                    false,
                    &mut scene,
                    &BTreeMap::new(),
                    &mut Vec::new(),
                );
                floats.extend(scene.floats.iter().map(|f| (f.text.clone(), f.kind)));
                shake = shake.max(scene.shake);
                scene.tick(1.0 / 60.0);
            }
            floats.dedup();
            (floats, shake, scene.shake_offset())
        };
        let light = max / 10;
        let heavy = max / 3;

        // The original presentation: plain numbers, no shake, whatever the damage.
        let (floats, shake, _) = play(false, heavy);
        assert_eq!(floats, vec![(heavy.to_string(), FloatKind::Damage)]);
        assert_eq!(shake, 0.0);

        // Enhanced: a red minus number; only a heavy hit shakes, and the shake runs out.
        let (floats, shake, _) = play(true, light);
        assert_eq!(floats, vec![(format!("-{light}"), FloatKind::Hit)]);
        assert_eq!(shake, 0.0);
        let (_, shake, rest) = play(true, heavy);
        assert_eq!(shake, SHAKE_SECONDS);
        assert_eq!(rest, Vec2::ZERO);

        let mut scene = Scene::new(&state);
        scene.shake = SHAKE_SECONDS;
        let first = scene.shake_offset();
        assert_eq!(first.x.abs(), SHAKE_PX);
        assert!(first.y.abs() <= SHAKE_PX);
        scene.tick(0.04);
        assert_eq!(scene.shake_offset().x.signum(), -first.x.signum());
    }

    #[test]
    fn reinforcements_fade_in_with_a_banner() {
        let (pack, mut state) = testutil::sishui();
        // Pretend unit 5 has just been spawned: hidden in the scene, active in the state.
        let mut scene = Scene::new(&state);
        scene.views[5].visible = false;
        state.units[5].pos = Pos::new(4, 4);
        scene.views[5].pos = vec2(4.0, 4.0);
        let ev = vec![BattleEvent::Spawned { units: vec![5] }];
        let mut player = EventPlayer::default();
        player.push(plan(&ev, &state, &pack, &BTreeMap::new()));
        let mut cues = Vec::new();
        let fx = BTreeMap::new();
        player.update(0.1, false, &mut scene, &fx, &mut cues);
        assert!(scene.views[5].visible);
        assert_eq!(scene.views[5].alpha, 0.0);
        assert_eq!(
            scene.banner.as_ref().map(|b| b.title.as_str()),
            Some("援军抵达！")
        );
        assert!(cues.contains(&Cue::Center(Pos::new(4, 4))));
        let mut guard = 0;
        while !player.is_idle() && guard < 1000 {
            player.update(1.0 / 60.0, false, &mut scene, &fx, &mut cues);
            guard += 1;
        }
        assert_eq!(scene.views[5].alpha, 1.0);
        assert!(scene.banner.is_none());
    }

    #[test]
    fn level_up_popup_updates_the_view() {
        let (pack, state) = testutil::sishui();
        let mut scene = Scene::new(&state);
        let (hp, max_hp) = (scene.views[0].hp, scene.views[0].max_hp);
        let ev = vec![
            BattleEvent::LevelUp {
                unit: 0,
                level: 2,
                hp_gain: 50,
                mp_gain: 1,
            },
            BattleEvent::Learned {
                unit: 0,
                strategy: "scorch".into(),
            },
        ];
        let mut player = EventPlayer::default();
        player.push(plan(&ev, &state, &pack, &BTreeMap::new()));
        let mut cues = Vec::new();
        let fx = BTreeMap::new();
        player.update(0.05, false, &mut scene, &fx, &mut cues);
        assert_eq!(scene.views[0].level, 2);
        assert_eq!(scene.views[0].max_hp, max_hp + 50);
        assert_eq!(scene.views[0].hp, hp + 50.0);
        assert!(cues.contains(&Cue::Sfx(sfx::LEVELUP)));
        let title = scene.popup.as_ref().map(|p| p.title.clone()).unwrap();
        assert!(title.contains("升级"), "{title}");
        // Confirm dismisses it after a moment; then the strategy popup follows.
        player.update(0.5, true, &mut scene, &fx, &mut cues);
        player.update(0.05, false, &mut scene, &fx, &mut cues);
        let p = scene.popup.as_ref().unwrap();
        assert_eq!(p.title, "新计策");
        assert!(p.lines[0].contains("习得초열"), "{:?}", p.lines);
    }

    #[test]
    fn banners_can_be_dismissed() {
        let (pack, state) = testutil::sishui();
        let mut scene = Scene::new(&state);
        let ev = vec![BattleEvent::PhaseStart {
            side: Side::Enemy,
            turn: 1,
        }];
        let mut player = EventPlayer::default();
        player.push(plan(&ev, &state, &pack, &BTreeMap::new()));
        let mut cues = Vec::new();
        let fx = BTreeMap::new();
        player.update(0.1, false, &mut scene, &fx, &mut cues);
        assert!(scene.banner.is_some());
        assert_eq!(scene.hud.phase, Side::Enemy);
        assert!(cues.contains(&Cue::PhaseMusic(Side::Enemy)));
        // Too early to dismiss, then dismissed.
        player.update(0.1, true, &mut scene, &fx, &mut cues);
        assert!(!player.is_idle());
        player.update(0.2, true, &mut scene, &fx, &mut cues);
        assert!(player.is_idle());
        assert!(scene.banner.is_none());
    }
}
