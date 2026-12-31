//! 整身兵种图集。每格 256 × 208，六组动作各四格，脚底与战场武将对齐。
//! 动作只读表现层的时钟，不参与寻路、碰撞、伤害、回合或随机判定。
use super::{anim::UnitView, sprites::Pose};
use crate::performance::{breath, dust, ease, pulse, CONTACT, SHOT_RELEASE};
use hero_core::{battledef::Side, geom::Dir};
use macroquad::prelude::*;
use std::f32::consts::TAU;

pub const SOUNDS: [&str; 5] = [
    "step_cavalry",
    "step_wagon",
    "catapult",
    "catapult_hit",
    "whip",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rig {
    Sword,
    Pike,
    Horse,
    Bow,
    Cart,
    Engine,
    Band,
    Supply,
    Beast,
    Mage,
    Civilian,
}

fn strong_action(v: &UnitView, promoted: bool) -> bool {
    promoted
        || v.casting
        || v.special.is_some()
        || v.level >= hero_core::career::RANKS[0]
        || v.class.ends_with("_master")
}

// 松弦、弩头和投石斗相对脚底的图集坐标。跪射单独取点，朝左只反转横向距离。
pub(super) fn shot_offset(sprite: &str, v: &UnitView, promoted: bool, left: bool) -> Option<Vec2> {
    let enemy = v.side == Side::Enemy;
    let (x, height) = match (sprite, enemy, strong_action(v, promoted)) {
        ("archer", false, false) => (46., 60.),
        ("archer", false, true) => (47., 54.),
        ("archer", true, false) => (47., 57.),
        ("archer", true, true) => (43., 46.),
        ("crossbow", false, false) => (55., 60.),
        ("crossbow", false, true) => (57., 64.),
        ("crossbow", true, _) => (57., 58.),
        // 出石格石筐口在 (88,49) 或 (88,44)，石心比筐口高 13px。
        ("catapult", _, _) => (-28., 152.),
        ("catapult_master", _, _) => (-28., 157.),
        _ => return None,
    };
    Some(vec2(if left { -x } else { x }, -height) / 128.)
}

// 进阶的原画按职业号独立导出，动作与旧包回退仍按兵种骨架读取。
// 三英的独立职业分支在武将图集上装甲，不用职业号猜图集文件名。
pub(super) fn uniform<'a>(sprite: &'a str, class: &'a str, tier: u8) -> &'a str {
    match (sprite, tier) {
        ("band" | "beast" | "martial" | "sorcerer" | "supply" | "tribe", 2..=4)
            if class
                .strip_prefix(sprite)
                .is_some_and(|n| matches!(n, "_2" | "_3" | "_4")) =>
        {
            class
        }
        ("guard_cavalry" | "outlaw" | "chariot" | "catapult", 4)
            if class.strip_suffix("_master") == Some(sprite) =>
        {
            class
        }
        _ => sprite,
    }
}

pub(super) fn whole_source(sprite: &str, v: &UnitView, promoted: bool) -> Option<Rect> {
    Some(whole_rect(Rig::of(sprite)?.whole_cell(sprite, v, promoted)))
}

fn whole_rect(cell: usize) -> Rect {
    Rect::new(
        (cell % 6) as f32 * 256.,
        (cell / 6) as f32 * 208.,
        256.,
        208.,
    )
}

impl Rig {
    fn of(sprite: &str) -> Option<Self> {
        let base = sprite
            .rsplit_once('_')
            .filter(|(_, n)| matches!(*n, "master" | "2" | "3" | "4"))
            .map_or(sprite, |(id, _)| id);
        Some(match base {
            "short_infantry" | "bandit" | "brigand" | "outlaw" | "martial" | "tribe" => Self::Sword,
            "long_infantry" => Self::Pike,
            "light_cavalry" | "heavy_cavalry" | "guard_cavalry" => Self::Horse,
            "archer" | "crossbow" => Self::Bow,
            "chariot" => Self::Cart,
            "catapult" => Self::Engine,
            "band" => Self::Band,
            "supply" => Self::Supply,
            "beast" => Self::Beast,
            "sorcerer" => Self::Mage,
            "civilian" => Self::Civilian,
            _ => return None,
        })
    }

    fn rest(self) -> breath::Rig {
        match self {
            Self::Horse | Self::Beast => breath::CAVALRY,
            Self::Engine | Self::Cart | Self::Supply => breath::DRIVER,
            _ => breath::SOLDIER,
        }
    }

    // 第一组的第 2 格有时已经平刺到头，第 3 格反而在收刀。按原画编排
    // 撤手、发力和回撤，短刀与长兵在接触瞬间才伸直。出手只由事件结算一次。
    fn attack_cell(self, sprite: &str, v: &UnitView, strong: bool) -> usize {
        let t = v.pose_time;
        let enemy = v.side == Side::Enemy;
        let base = if strong { 16 } else { 8 };
        let hit = if strong { 18 } else { 10 };
        let keys: &[(f32, usize)] = match self {
            Self::Horse => &[
                (0.028, 8),
                (0.101, 9),
                (0.181, 17),
                (CONTACT, hit),
                (0.359, 19),
                (0.471, 11),
                (0.648, 0),
            ],
            Self::Pike => &[
                (0.029, 8),
                (0.119, 16),
                (0.199, 9),
                (CONTACT, hit),
                (0.358, 17),
                (0.437, 19),
                (0.536, 11),
                (0.632, 0),
            ],
            Self::Sword
                if (sprite == "short_infantry" && !enemy) || sprite.starts_with("martial") =>
            {
                &[
                    (0.025, 8),
                    (0.145, 16),
                    (CONTACT, if strong { 17 } else { 9 }),
                    (0.367, if strong { 18 } else { 10 }),
                    (0.466, 19),
                    (0.589, 11),
                    (0.664, 0),
                ]
            }
            Self::Sword => &[
                (0.025, 8),
                (0.126, 9),
                (0.196, 17),
                (CONTACT, hit),
                (0.39, 19),
                (0.532, 11),
                (0.655, 0),
            ],
            _ => {
                let times = match self {
                    Self::Bow if sprite == "archer" => [0.029, 0.061, SHOT_RELEASE, 0.313],
                    Self::Bow => [0.046, SHOT_RELEASE, 0.226, 0.445],
                    Self::Engine => [0.04, SHOT_RELEASE, SHOT_RELEASE + 0.042, 0.38],
                    Self::Cart | Self::Supply => [0.105, CONTACT, 0.442, 0.673],
                    Self::Beast => [0.142, CONTACT, 0.373, 0.58],
                    _ => [0.13, CONTACT, 0.384, 0.612],
                };
                let k = times.partition_point(|&at| t >= at);
                return if k < 4 { base + k } else { 0 };
            }
        };
        let next = keys.partition_point(|&(at, _)| t >= at);
        if next == 0 {
            return 0;
        }
        keys[next - 1].1
    }

    // 画格直接取自动作原画。轻重两组出手只影响演出，不触发第二次命中。
    fn whole_cell(self, sprite: &str, v: &UnitView, promoted: bool) -> usize {
        let t = v.pose_time;
        if v.knocked.is_some() {
            return match t {
                t if t < 0.06 => 12,
                t if t < 0.15 => 20,
                t if t < 0.24 => 21,
                t if t < 0.37 => 22,
                _ => 23,
            };
        }
        let cell = match v.pose {
            Pose::Idle => 0,
            Pose::Walk if v.pace <= 0. => 0,
            Pose::Walk => 4 + (v.stride * 4.) as usize % 4,
            Pose::Hurt if v.reaction.is_some_and(|hit| !hit.special) => {
                [12, 13, 14, 15, 0][v.hurt_phase()]
            }
            Pose::Hurt => match t {
                t if t < 0.06 => 12,
                t if t < 0.18 => 13,
                t if t < 0.32 => 14,
                t if t < 0.48 => 15,
                _ => 0,
            },
            Pose::Attack if v.swing.is_some() && !v.casting && v.special.is_none() => {
                let heavy = v.swing.is_some_and(|s| s.heavy && !s.weapon.projectile());
                self.attack_cell(sprite, v, heavy || strong_action(v, promoted))
            }
            Pose::Attack => {
                let base = if strong_action(v, promoted) { 16 } else { 8 };
                let shot = matches!(self, Self::Bow | Self::Engine);
                let release = if let Some(skill) = v.special {
                    skill.launch()
                } else if v.casting {
                    0.30
                } else if shot {
                    SHOT_RELEASE
                } else {
                    CONTACT
                };
                // 弓的第四张才松弦。弩机和抛石臂第三张已经脱手。
                let times = if sprite == "archer" {
                    [release * 0.31, release * 0.62, release, release + 0.29]
                } else if self == Self::Engine {
                    [release * 0.36, release, release + 0.042, release + 0.27]
                } else if matches!(self, Self::Band | Self::Mage) {
                    [release, release + 0.12, release + 0.24, release + 0.41]
                } else {
                    [release * 0.42, release, release + 0.14, release + 0.37]
                };
                let phase = times.partition_point(|at| *at <= t);
                if phase < 4 {
                    base + phase
                } else {
                    0
                }
            }
        };
        let raised = matches!(self, Self::Bow | Self::Engine) && strong_action(v, promoted);
        v.transfer_cell(cell, 15, if raised { 16 } else { 8 })
    }

    // 旧资源包的单行图集沿用各自的列序与步态。
    fn cols(self) -> usize {
        match self {
            Self::Horse | Self::Engine => 10,
            Self::Sword | Self::Pike | Self::Cart => 8,
            Self::Bow | Self::Beast => 6,
            Self::Band | Self::Supply => 9,
            Self::Mage => 11,
            Self::Civilian => 3,
        }
    }

    // 前摇、发力、过刃、撤步。弓兵离弦、发石车抛石必须先于靶心受击。
    fn attack(self, t: f32) -> usize {
        let keys: &[(f32, usize)] = match self {
            Self::Sword => &[
                (0.035, 1),
                (0.085, 4),
                (0.231, 5),
                (0.365, 3),
                (0.51, 1),
                (0.625, 0),
            ],
            Self::Pike => &[
                (0.032, 1),
                (0.092, 4),
                (0.222, 5),
                (0.395, 2),
                (0.52, 1),
                (0.66, 0),
            ],
            Self::Horse => &[
                (0.033, 1),
                (0.093, 2),
                (0.162, 6),
                (0.228, 7),
                (0.364, 5),
                (0.46, 4),
                (0.54, 3),
                (0.676, 0),
            ],
            Self::Cart => &[
                (0.055, 1),
                (0.11, 4),
                (0.228, 5),
                (0.392, 3),
                (0.51, 2),
                (0.644, 0),
            ],
            Self::Bow => &[(0.018, 1), (0.11, 2), (0.243, 3), (0.512, 0)],
            // 两格为一组，偶数为车身，奇数为操作者。
            Self::Engine => &[(0.018, 2), (0.11, 4), (0.41, 2), (0.61, 0)],
            Self::Beast => &[(0.048, 1), (0.19, 2), (0.391, 1), (0.575, 0)],
            Self::Band => &[
                (0.04, 1),
                (0.14, 4),
                (0.22, 5),
                (0.30, 6),
                (0.405, 4),
                (0.55, 1),
                (0.68, 0),
            ],
            Self::Supply => &[
                (0.045, 1),
                (0.145, 4),
                (0.23, 5),
                (0.36, 6),
                (0.52, 2),
                (0.65, 0),
            ],
            Self::Mage => &[
                (0.038, 1),
                (0.10, 2),
                (0.165, 3),
                (0.238, 4),
                (0.32, 5),
                (0.415, 6),
                (0.53, 7),
                (0.625, 8),
                (0.742, 0),
            ],
            Self::Civilian => &[(0.12, 1), (0.485, 0)],
        };
        keys.iter()
            .rev()
            .find(|(at, _)| t >= *at)
            .map_or(0, |(_, frame)| *frame)
    }

    fn hurt(self, t: f32, dead: bool) -> usize {
        let stride = if self == Self::Engine { 2 } else { 1 };
        let hit = self.cols() - stride * 2;
        let down = self.cols() - stride;
        if self == Self::Civilian {
            return if dead || t < 0.32 { down } else { 0 };
        }
        if dead {
            if t < 0.132 {
                hit
            } else {
                down
            }
        } else if t < 0.136 {
            hit
        } else if t < 0.315 {
            match self {
                Self::Bow => 3,
                Self::Horse => 1,
                Self::Pike | Self::Sword | Self::Supply | Self::Band | Self::Cart => 1,
                Self::Mage => 8,
                _ => 0,
            }
        } else {
            0
        }
    }

    fn walk(self, phase: f32) -> usize {
        let cycle = match self {
            Self::Horse => [3, 4, 5, 4],
            Self::Sword | Self::Pike | Self::Cart | Self::Band => [1, 2, 3, 2],
            Self::Supply => [0, 1, 2, 1],
            Self::Mage => [0, 1, 2, 1],
            // 不把已拉弦的弓、狂奔的虎和抛出的石块当成步态。
            _ => [0; 4],
        };
        cycle[((phase * 4.) as usize) % 4]
    }
}

pub fn sheet(sprite: &str, side: Side) -> Option<String> {
    Rig::of(sprite)?;
    let army = if side == Side::Enemy {
        "enemy"
    } else {
        "player"
    };
    Some(format!("combat/{sprite}_{army}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gait {
    Foot,
    Mounted,
    Wheels,
}

pub(super) fn gait(class: &str) -> Gait {
    use hero_core::career::Line;
    if matches!(Line::of(class), Some(Line::Guan | Line::Zhang)) {
        return Gait::Mounted;
    }
    match class.strip_suffix("_master").unwrap_or(class) {
        "light_cavalry" | "heavy_cavalry" | "guard_cavalry" | "gate_elite" | "pass_warlord" => {
            Gait::Mounted
        }
        "supply" | "supply_2" | "supply_3" | "supply_4" | "catapult" | "chariot" => Gait::Wheels,
        _ => Gait::Foot,
    }
}

pub fn footsteps(class: &str) -> &'static str {
    match gait(class) {
        Gait::Mounted => "step_cavalry",
        Gait::Wheels => "step_wagon",
        Gait::Foot => crate::audio::sfx::STEP,
    }
}

/// 以走过的路程驱动步态。转角不重置腿部，短程最后一步也收回到双脚着地。
pub fn stride(distance: f32, length: f32, class: &str) -> (f32, f32) {
    let period = match footsteps(class) {
        "step_cavalry" => 2.0,
        "step_wagon" => 1.72,
        _ => 1.48,
    };
    let cycles = (length / period).round().max(1.);
    (
        distance / length * cycles,
        ease(distance.min(length - distance) / 0.32),
    )
}

#[derive(Clone, Copy, Debug, Default)]
struct Motion {
    cell: usize,
    angle: f32,
    shift: Vec2,
    legs: f32,
    settle: f32,
}

impl Rig {
    fn sample(self, v: &UnitView) -> Motion {
        let t = v.pose_time;
        let mut m = Motion::default();
        match v.pose {
            Pose::Idle => {}
            Pose::Walk => {
                let phase = v.stride;
                let p = TAU * phase;
                let bounce = p.sin().abs() * v.pace;
                m.cell = self.walk(phase);
                match self {
                    Self::Horse => {
                        m.angle = (0.036 + 0.068 * p.sin()) * v.pace;
                        m.shift.y = -0.072 * (p * 0.5).sin().powi(2) * v.pace;
                        m.shift.x = 0.036 * p.sin() * v.pace;
                    }
                    Self::Engine | Self::Cart | Self::Supply => {
                        m.angle = 0.019 * p.sin() * v.pace;
                        m.shift.y = -0.014 * bounce;
                    }
                    _ => {
                        m.angle = (0.068 + 0.025 * p.cos()) * v.pace;
                        m.shift.x = 0.014 * p.sin() * v.pace;
                        m.shift.y = -0.041 * bounce;
                        if matches!(self, Self::Bow | Self::Pike | Self::Sword | Self::Mage) {
                            m.legs = if self == Self::Bow { 1. } else { 0.53 };
                        }
                    }
                }
            }
            Pose::Attack => {
                let release = if matches!(self, Self::Bow | Self::Engine) {
                    SHOT_RELEASE
                } else {
                    CONTACT
                };
                let draw = pulse(t, 0., release * 0.59, release);
                let drive = pulse(t, release * 0.65, release + 0.035, release + 0.316);
                let recover = pulse(t, release + 0.16, release + 0.345, release + 0.49);
                m.cell = self.attack(t);
                if self == Self::Bow || self == Self::Engine {
                    m.angle = 0.031 * draw - 0.053 * drive + 0.021 * recover;
                    m.shift.x = -0.046 * drive;
                } else {
                    let power = match self {
                        Self::Horse | Self::Cart => 0.64,
                        Self::Pike => 0.78,
                        _ => 1.,
                    };
                    m.angle = (-0.148 * draw + 0.106 * drive - 0.041 * recover) * power;
                    m.settle = (0.048 * draw + 0.044 * drive - 0.012 * recover) * power;
                    m.shift.y = -0.036 * pulse(t, 0.139, 0.211, 0.303);
                }
            }
            Pose::Hurt => {
                let down = v.knocked.is_some();
                m.cell = self.hurt(t, down);
                let brace = pulse(t, 0., 0.058, 0.153);
                let landing = pulse(t, 0.211, 0.269, 0.377);
                if down {
                    // 身体先离地再触地，躯干和甲片回弹一次，最后才淡出。
                    let drop = ease((t - 0.108) / 0.156);
                    let rebound = pulse(t, 0.263, 0.326, 0.42);
                    let weight = match self {
                        Self::Cart | Self::Engine | Self::Supply => 0.12,
                        Self::Horse => 0.42,
                        Self::Band | Self::Beast | Self::Mage | Self::Civilian => 0.22,
                        _ => 0.47,
                    };
                    m.angle = -weight * (drop - 0.14 * rebound + 0.12 * v.fall) - 0.068 * brace;
                    // 保持腰胯落在影子内，抵消以脚底为轴旋转时的侧移。
                    m.shift.x = weight * 0.29 * drop;
                    m.shift.y = 0.108 * drop - 0.034 * rebound;
                    m.settle = 0.16 * drop + 0.077 * landing;
                } else {
                    m.angle = -0.077 * brace + 0.072 * pulse(t, 0.184, 0.31, 0.49);
                    m.settle = 0.062 * brace + 0.049 * landing;
                }
            }
        }
        m
    }
}

/// 膝盖以下分别驱动，两脚轮流支撑重心。弓手收弓待命时没有独立的迈步列。
fn stride_mesh(
    tex: &Texture2D,
    src: Rect,
    body: Rect,
    tint: Color,
    flip: bool,
    angle: f32,
    v: &UnitView,
    gain: f32,
) {
    let mut mesh = Mesh {
        vertices: Vec::with_capacity(42),
        indices: Vec::with_capacity(180),
        texture: Some(tex.clone()),
    };
    let centre = vec2(body.x + body.w * 0.5, body.bottom());
    let (sin, cos) = angle.sin_cos();
    let phase = v.stride * TAU;
    // 靴尖分组相反，腰带、上身、手臂及弓弦保持刚性。
    for (j, y) in [0., 0.635, 0.735, 0.84, 0.943, 1.].into_iter().enumerate() {
        for (i, x) in [0., 0.21, 0.34, 0.439, 0.57, 0.76, 1.]
            .into_iter()
            .enumerate()
        {
            let sign = 2. * ease((x - 0.34) / 0.23) - 1.;
            let weight = gain * v.pace * ease((y - 0.67) / 0.245);
            let mut delta = vec2(x - 0.5, y - 1.);
            delta.x += weight * (0.072 * sign * phase.cos() + 0.025 * phase.sin());
            delta.y -= weight * 0.096 * (sign * phase.sin()).max(0.);
            if flip {
                delta.x = -delta.x;
            }
            delta *= body.size();
            let pos = centre + vec2(delta.x * cos - delta.y * sin, delta.x * sin + delta.y * cos);
            mesh.vertices.push(Vertex::new(
                pos.x,
                pos.y,
                0.,
                (src.x + 0.5 + x * (src.w - 1.)) / tex.width(),
                (0.5 + y * (src.h - 1.)) / tex.height(),
                tint,
            ));
            if i > 0 && j > 0 {
                let n = (j * 7 + i) as u16;
                mesh.indices.extend([n - 8, n - 7, n, n - 8, n, n - 1]);
            }
        }
    }
    draw_mesh(&mesh);
}

pub struct Soldier<'a> {
    pub view: &'a UnitView,
    pub feet: Vec2,
    pub tile: f32,
    pub tint: Color,
    pub id: usize,
    pub promoted: bool,
    pub lean: f32,
    pub left: bool,
}

impl Soldier<'_> {
    fn draw_dust(&self, feet: Vec2, mounted: bool) {
        let tile = self.tile;
        let v = self.view;
        if v.pose == Pose::Walk {
            let direction = match v.facing {
                Dir::Left => Vec2::NEG_X,
                Dir::Right => Vec2::X,
                Dir::Up => Vec2::NEG_Y,
                Dir::Down => Vec2::Y,
            };
            let past = if mounted {
                v.stride.fract()
            } else {
                (v.stride * 2.).fract()
            };
            let heel = feet - direction * tile * (0.13 + 0.44 * past);
            dust(
                heel,
                tile,
                direction,
                past * 0.31,
                v.pace * if mounted { 0.78 } else { 0.34 },
            );
        }
    }

    fn draw_whole(&self, rig: Rig, sprite: &str, tex: &Texture2D, light: Option<&Material>) {
        let source = whole_rect(rig.whole_cell(sprite, self.view, self.promoted));
        let size = vec2(256., 208.);
        let anchor = vec2(if self.left { size.x - 116. } else { 116. }, 188.);
        let scale = self.tile / 128.;
        let origin = self.feet - anchor * scale;
        self.draw_dust(
            self.feet,
            matches!(rig, Rig::Horse | Rig::Cart | Rig::Beast),
        );
        if let Some(material) = light {
            let ground_y = self.feet.y + self.tile * self.view.lift;
            crate::performance::lighting::sprite(material, tex, source, self.left, ground_y);
        }
        if self.view.resting() && !self.view.acted {
            let dest = Rect::new(origin.x, origin.y, size.x * scale, size.y * scale);
            breath::Breath::new(self.view.rest_time, self.id).draw(
                rig.rest(),
                tex,
                source,
                dest,
                self.left,
                self.tint,
            );
        } else {
            self.view
                .stance(self.left, self.lean)
                .draw(tex, source, self.feet, scale, self.left, self.tint);
        }
        if light.is_some() {
            gl_use_default_material();
        }
    }

    /// 缺少合适的动作表时由调用方退回地图兵种图，以兼容旧资源包。
    pub fn draw(&self, sprite: &str, tex: &Texture2D, light: Option<&Material>) -> bool {
        let Some(rig) = Rig::of(sprite) else {
            return false;
        };
        if tex.width() == 1536. && tex.height() == 832. {
            self.draw_whole(rig, sprite, tex, light);
            return true;
        }
        if tex.width() != tex.height() * rig.cols() as f32 {
            return false;
        }
        let v = self.view;
        let tile = self.tile;
        let m = rig.sample(v);
        let sign = if self.left { -1. } else { 1. };
        let mounted = matches!(rig, Rig::Horse | Rig::Cart);
        let size = match rig {
            Rig::Horse | Rig::Cart => 1.025,
            Rig::Engine | Rig::Band | Rig::Beast | Rig::Supply | Rig::Civilian => 1.04,
            Rig::Mage => 1.11,
            _ => {
                if sprite == "martial" {
                    1.23
                } else {
                    1.135
                }
            }
        } * tile;
        let mid = if mounted {
            0.
        } else if matches!(rig, Rig::Sword | Rig::Pike | Rig::Bow) {
            0.043
        } else {
            0.
        };
        let mut feet = self.feet + vec2(sign * (mid + m.shift.x), m.shift.y) * tile;
        let angle = sign * m.angle + self.lean;
        self.draw_dust(feet, mounted);
        // 车身与车夫各占一列，保持相同地平线，避免把相邻两列当作连续动作。
        let count = if rig == Rig::Engine { 2 } else { 1 };
        let h = tex.height();
        for part in 0..count {
            let cell = m.cell + part;
            let piece = if count == 2 { size * 0.72 } else { size };
            if count == 2 {
                feet.x += sign * tile * if part == 0 { 0.178 } else { -0.464 };
            }
            let height = piece * (1. - m.settle);
            let body = Rect::new(feet.x - piece * 0.5, feet.y - 0.972 * height, piece, height);
            let src = Rect::new(cell as f32 * h, 0., h, h);
            if v.resting() && !v.acted && !matches!(rig, Rig::Cart | Rig::Engine | Rig::Supply) {
                let pose = if rig == Rig::Horse {
                    breath::RIDER
                } else {
                    breath::CAMP
                };
                breath::Breath::new(v.rest_time, self.id)
                    .draw(pose, tex, src, body, self.left, self.tint);
            } else if m.legs > 0. {
                stride_mesh(tex, src, body, self.tint, self.left, angle, v, m.legs);
            } else {
                draw_texture_ex(
                    tex,
                    body.x,
                    body.y,
                    self.tint,
                    DrawTextureParams {
                        source: Some(src),
                        dest_size: Some(body.size()),
                        flip_x: self.left,
                        rotation: angle,
                        pivot: Some(feet),
                        ..Default::default()
                    },
                );
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::battle::testutil;
    use std::collections::BTreeSet;

    #[test]
    fn troops_release_on_the_right_cell_and_settle_after_contact() {
        use crate::performance::{Swing, Weapon};
        let (_, state) = testutil::sishui();
        let mut v = UnitView::new(&state.units[0], Side::Player);
        v.level = 1;
        v.pose = Pose::Attack;
        for (sprite, side, normal, strong) in [
            ("short_infantry", Side::Player, 9, 17),
            ("short_infantry", Side::Enemy, 10, 18),
            ("long_infantry", Side::Enemy, 10, 18),
            ("heavy_cavalry", Side::Player, 10, 18),
            ("archer", Side::Enemy, 11, 19),
            ("crossbow", Side::Player, 10, 18),
            ("catapult", Side::Enemy, 10, 18),
        ] {
            v.side = side;
            v.class = sprite.into();
            let rig = Rig::of(sprite).unwrap();
            let weapon = Weapon::of(sprite, false);
            let when = if weapon.projectile() {
                SHOT_RELEASE
            } else {
                CONTACT
            };
            for (promoted, heavy, expected) in [
                (false, false, normal),
                (true, false, strong),
                (
                    false,
                    true,
                    if weapon.projectile() { normal } else { strong },
                ),
            ] {
                v.swing = Some(Swing {
                    weapon,
                    target: v.pos + Vec2::X,
                    heavy,
                });
                v.pose_time = when - 0.001;
                assert_ne!(rig.whole_cell(sprite, &v, promoted), expected, "{sprite}");
                v.pose_time = when;
                assert_eq!(rig.whole_cell(sprite, &v, promoted), expected, "{sprite}");
                if weapon.projectile() {
                    let grip = vec2(42., -60.);
                    assert_eq!(v.stance(false, v.combat_lean(false)).upper(grip), grip);
                }
                v.pose_time = 0.83;
                assert_eq!(rig.whole_cell(sprite, &v, promoted), 0);
            }
        }
    }

    #[test]
    fn receiving_units_brace_at_their_own_weight_and_return_to_rest() {
        use crate::performance::{Reaction, Weapon};
        let (_, state) = testutil::sishui();
        let mut v = UnitView::new(&state.units[0], Side::Player);
        let hit = Reaction {
            weapon: Weapon::Pike,
            direction: Vec2::X,
            force: 0.82,
            special: false,
        };
        v.reaction = Some(hit);
        v.pose = Pose::Hurt;
        let [foot, rider, wheel] = ["short_infantry", "heavy_cavalry", "catapult"].map(|sprite| {
            v.class = sprite.into();
            let rig = Rig::of(sprite).unwrap();
            let plant = hit.plant(false);
            for (t, cell) in [(0., 12), (0.075, 13), (plant, 14), (0.37, 15), (0.61, 0)] {
                v.pose_time = t;
                assert_eq!(rig.whole_cell(sprite, &v, false), cell, "{sprite} at {t}");
            }
            assert_eq!(v.recoil(hit, 0.625), (Vec2::ZERO, 0.));
            assert_eq!(v.stance(false, v.combat_lean(false)).shift, Vec2::ZERO);
            assert_eq!(v.recoil(hit, plant).1, 0.);
            v.recoil(hit, 0.086)
        });
        assert!(foot.0.x > rider.0.x && rider.0.x > wheel.0.x && wheel.0.x > 0.);
        assert!(foot.1 > rider.1 && rider.1 > 0. && wheel.1 == 0.);
    }

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn promoted_sheets_use_the_same_rig_and_exist_for_both_sides() {
        use hero_core::pack::{DirSource, Pack};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let pack = Pack::load(&DirSource { root: root.clone() }).unwrap();
        let mut sheets = BTreeSet::new();
        for c in pack.classes.values() {
            let id = uniform(&c.sprite, &c.id, c.tier);
            assert_eq!(Rig::of(id), Rig::of(&c.sprite), "{}", c.id);
            if c.id.starts_with(&format!("{}_", c.sprite)) {
                assert_eq!(id, c.id);
            }
            for side in [Side::Enemy, Side::Player, Side::Ally] {
                let file = sheet(id, side).unwrap();
                assert!(root.join(format!("gfx/{file}.png")).is_file(), "{file}");
                sheets.insert(file);
            }
        }
        assert_eq!(sheets.len(), 82);
    }

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn all_classes_stay_inside_both_battle_atlases_and_legacy_strips() {
        let pack = testutil::base_pack();
        let mut checked = BTreeSet::new();
        for class in pack.classes.values() {
            let name = class.sprite.as_str();
            let rig = Rig::of(name).unwrap_or_else(|| panic!("未配置动作 {name}"));
            checked.insert(name);
            for army in [Side::Enemy, Side::Player, Side::Ally] {
                let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../资源/core/gfx/remaster")
                    .join(format!("{}.png", sheet(name, army).unwrap()));
                let mut header = [0; 24];
                use std::io::Read;
                std::fs::File::open(path)
                    .unwrap()
                    .read_exact(&mut header)
                    .unwrap();
                let w = u32::from_be_bytes(header[16..20].try_into().unwrap());
                let h = u32::from_be_bytes(header[20..24].try_into().unwrap());
                assert_eq!((w, h), (256 * 6, 208 * 4), "{name}");
            }
            let parts = if rig == Rig::Engine { 2 } else { 1 };
            for frame in 0..=120 {
                let t = frame as f32 / 120.;
                for cell in [
                    rig.attack(t),
                    rig.walk(t),
                    rig.hurt(t, false),
                    rig.hurt(t, true),
                ] {
                    assert!(cell + parts <= rig.cols(), "{name} 第 {cell} 列裁切越界");
                }
            }
            assert_ne!(rig.attack(CONTACT), 0, "{name}");
            assert_eq!(rig.attack(0.84), 0);
            assert_eq!(rig.hurt(0.52, false), 0);
            assert_eq!(rig.hurt(0.52, true), rig.cols() - parts);
        }
        assert_eq!(checked.len(), 19);
        assert!(sheet("unknown", Side::Enemy).is_none());
    }

    #[test]
    fn whole_sprites_cover_every_pose_and_match_projectile_release() {
        let (pack, state) = testutil::sishui();
        let mut v = UnitView::new(&state.units[0], Side::Player);
        let mut checked = BTreeSet::new();
        for class in pack.classes.values() {
            let sprite = class.sprite.as_str();
            if !checked.insert(sprite) {
                continue;
            }
            v.class = sprite.to_owned();
            let rig = Rig::of(sprite).unwrap();
            let mut used = BTreeSet::new();
            v.acted = false;
            for (pose, down, level) in [
                (Pose::Idle, false, 1),
                (Pose::Walk, false, 1),
                (Pose::Attack, false, 1),
                (Pose::Attack, false, hero_core::career::RANKS[0]),
                (Pose::Hurt, false, 1),
                (Pose::Hurt, true, 1),
            ] {
                v.knocked = down.then_some(Vec2::X);
                v.pose = pose;
                v.level = level;
                v.pace = 1.;
                for i in 0..=180 {
                    let t = i as f32 / 120.;
                    v.pose_time = t;
                    v.stride = t;
                    used.insert(rig.whole_cell(sprite, &v, false));
                }
            }
            // 1–3 是眨眼、抬蹄等大幅姿势，仅保留在原画检查页。
            assert_eq!(used, std::iter::once(0).chain(4..24).collect(), "{sprite}");
            v.pose = Pose::Attack;
            v.knocked = None;
            v.pose_time = SHOT_RELEASE;
            if matches!(rig, Rig::Bow | Rig::Engine) {
                let release = if sprite == "archer" { 11 } else { 10 };
                assert_eq!(rig.whole_cell(sprite, &v, false), release);
                v.pose_time -= 0.001;
                assert_eq!(rig.whole_cell(sprite, &v, false), release - 1);
            }
            v.pose_time = CONTACT;
            assert!(rig.whole_cell(sprite, &v, true) >= 16);
            v.special = Some(crate::performance::Skill::Heal);
            assert!(rig.whole_cell(sprite, &v, false) >= 16);
            v.special = None;
        }
        assert_eq!(checked.len(), 19);
    }

    #[test]
    fn projectiles_launch_on_the_weapon_side_of_the_sprite() {
        let (_, state) = testutil::sishui();
        for side in [Side::Ally, Side::Player, Side::Enemy] {
            let mut v = UnitView::new(&state.units[0], side);
            v.level = 1;
            v.class = "archer".to_owned();
            for sprite in ["archer", "crossbow", "catapult", "catapult_master"] {
                for promoted in [false, true] {
                    let right = shot_offset(sprite, &v, promoted, false).unwrap();
                    let left = shot_offset(sprite, &v, promoted, true).unwrap();
                    assert_eq!(left, vec2(-right.x, right.y));
                    if sprite.starts_with("catapult") {
                        assert!(right.x < 0. && right.y < -1.1);
                    } else {
                        assert!(right.x > 0. && right.y < 0.);
                    }
                }
            }
            assert!(
                shot_offset("archer", &v, true, false).unwrap().y
                    > shot_offset("archer", &v, false, false).unwrap().y
            );
        }
    }

    #[test]
    fn marching_lands_on_the_last_tile_at_any_distance() {
        for class in ["gate_picket", "gate_elite", "archer", "supply"] {
            for n in 1..=10 {
                let length = n as f32;
                assert_eq!(stride(0., length, class), (0., 0.));
                assert_eq!(stride(0.5, length, class).1, 1.);
                let (phase, pace) = stride(length, length, class);
                assert_eq!(pace, 0.);
                assert_eq!(phase.fract(), 0.);
            }
        }
        assert_ne!(footsteps("gate_elite"), footsteps("gate_guard"));
        assert_ne!(footsteps("chariot"), footsteps("gate_elite"));
        for class in [
            "chariot_master",
            "catapult_master",
            "supply_2",
            "supply_3",
            "supply_4",
        ] {
            assert_eq!(footsteps(class), "step_wagon");
        }
    }

    #[test]
    fn infantry_horse_bow_and_engine_have_distinct_poses() {
        let (_, state) = testutil::sishui();
        let mut v = UnitView::new(&state.units[0], Side::Player);
        v.pose = Pose::Attack;
        v.pose_time = 0.115;
        assert_eq!(Rig::Bow.sample(&v).cell, 2);
        assert_eq!(Rig::Sword.sample(&v).cell, 4);
        assert_eq!(Rig::Engine.sample(&v).cell, 4);
        v.pose_time = CONTACT;
        assert_eq!(Rig::Bow.sample(&v).cell, 3);
        assert_eq!(Rig::Horse.sample(&v).cell, 7);
        assert_eq!(Rig::Pike.sample(&v).cell, 5);
        v.pose = Pose::Hurt;
        v.knocked = Some(Vec2::X);
        let pose = Rig::Sword.sample(&v);
        assert!(pose.angle < -0.4 && pose.shift.y > 0.09 && pose.cell == 7);
        v.pose_time = 0.51;
        assert_eq!(Rig::Sword.sample(&v).cell, 7);
        v.knocked = None;
        assert_eq!(Rig::Sword.sample(&v).cell, 0);
    }
}
