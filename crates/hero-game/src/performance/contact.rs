//! 只描述动作与受力，和战斗数值及随机判定分离。时间以秒计，位移以格计。
use super::{ease, pulse, Hero, CONTACT};
use macroquad::prelude::*;
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weapon {
    Sword,
    Blade,
    // 关羽和华雄共用刀法时钟与声音，受击事件需要区分两人的刃光。
    Glaive,
    Spear,
    Bow,
    Bolt,
    Pike,
    Charge,
    Stone,
    Lash,
    Other,
}
pub const SOUNDS: [&str; 10] = [
    "draw_steel",
    "blade_wind",
    "lance_wind",
    "sword_bite",
    "blade_bite",
    "lance_bite",
    "armor_hit",
    "arrow_bite",
    "boot_dust",
    "armor_fall",
];
impl Hero {
    pub fn weapon(self) -> Weapon {
        match self {
            Self::Liu => Weapon::Sword,
            Self::Guan => Weapon::Glaive,
            Self::Zhang => Weapon::Spear,
        }
    }
}
impl Weapon {
    pub fn of(class: &str, ranged: bool) -> Self {
        match class.strip_suffix("_master").unwrap_or(class) {
            "catapult" => return Self::Stone,
            "crossbow" => return Self::Bolt,
            "beast" | "beast_2" | "beast_3" | "beast_4" => return Self::Lash,
            "archer" => return Self::Bow,
            _ => {}
        }
        if ranged {
            return Self::Bow;
        }
        use hero_core::career::Line;
        if let Some(line) = Line::of(class) {
            return match line {
                Line::Liu => Self::Sword,
                Line::Guan => Self::Glaive,
                Line::Zhang => Self::Spear,
            };
        }
        match class.strip_suffix("_master").unwrap_or(class) {
            "pass_warlord" => Self::Blade,
            "long_infantry" | "gate_guard" | "bandit" => Self::Pike,
            "light_cavalry" | "heavy_cavalry" | "guard_cavalry" | "gate_elite" | "chariot" => {
                Self::Charge
            }
            _ => Self::Other,
        }
    }
    pub fn projectile(self) -> bool {
        matches!(self, Self::Bow | Self::Bolt | Self::Stone)
    }
    pub fn lead(self) -> (f32, &'static str) {
        match self {
            Self::Blade | Self::Glaive => (0.052, "blade_wind"),
            Self::Spear => (0.103, "lance_wind"),
            Self::Bow | Self::Bolt => (0.098, crate::audio::sfx::ARROW),
            Self::Pike => (0.126, "lance_wind"),
            Self::Charge => (0.081, "blade_wind"),
            Self::Stone => (0.012, "catapult"),
            Self::Lash => (0.05, "whip"),
            _ => (0.110, "draw_steel"),
        }
    }
    pub fn bite(self) -> &'static str {
        match self {
            Self::Sword => "sword_bite",
            Self::Blade | Self::Glaive => "blade_bite",
            Self::Spear => "lance_bite",
            Self::Bow | Self::Bolt => "arrow_bite",
            Self::Pike => "lance_bite",
            Self::Charge => "sword_bite",
            Self::Stone => "catapult_hit",
            Self::Lash => "armor_hit",
            Self::Other => "armor_hit",
        }
    }
    pub fn stop(self, heavy: bool, special: bool) -> f32 {
        let (light, hard) = match (self, special) {
            (Self::Blade | Self::Glaive, true) => (0.078, 0.078),
            (Self::Spear, true) => (0.090, 0.090),
            (_, true) => (0.033, 0.054),
            (Self::Bow | Self::Bolt, _) => (0.023, 0.043),
            (Self::Blade | Self::Glaive | Self::Stone, _) => (0.051, 0.078),
            (Self::Spear | Self::Charge, _) => (0.043, 0.069),
            _ => (0.035, 0.058),
        };
        if heavy {
            hard
        } else {
            light
        }
    }

    pub(crate) fn light_color(self) -> u32 {
        match self {
            Self::Blade | Self::Glaive => 0x36ffcc,
            Self::Spear => 0xff7223,
            Self::Pike | Self::Bolt => 0xa8d8ef,
            Self::Bow => 0xf6dfac,
            Self::Lash => 0xcf8dff,
            Self::Charge => 0xffc886,
            Self::Other => 0xffda97,
            _ => 0xffb641,
        }
    }

    pub fn step(self, dir: Vec2, t: f32) -> Vec2 {
        self.stride(dir, t, false)
    }

    /// 重心先收紧，蹬地后加速穿过接触点。出手和过刃两段在命中时速度连续。
    fn stride(self, dir: Vec2, t: f32, heavy: bool) -> Vec2 {
        let (back, reach, launch, through, finish) = match self {
            Self::Blade | Self::Glaive => (0.137, 0.29, 0.146, 0.075, 0.72),
            Self::Spear => (0.142, 0.385, 0.175, 0.042, 0.62),
            Self::Sword => (0.088, 0.32, 0.154, 0.043, 0.57),
            Self::Bow | Self::Bolt => {
                let kick = if self == Self::Bolt { 0.055 } else { 0.032 };
                return -dir
                    * (0.045 * pulse(t, 0., 0.084, 0.216)
                        + kick * pulse(t, super::SHOT_RELEASE, 0.15, 0.30));
            }
            Self::Stone => return -dir * 0.065 * pulse(t, 0.065, 0.148, 0.386),
            Self::Charge => (0.09, 0.275, 0.104, 0.082, 0.704),
            Self::Pike => (0.093, 0.30, 0.163, 0.048, 0.56),
            Self::Lash => (0.055, 0.31, 0.127, 0.052, 0.59),
            Self::Other => (0.075, 0.266, 0.149, 0.049, 0.60),
        };
        // 重击后撤更深，着力时身子继续向前，手腕稍后才收。
        // 重击晚半拍蹬地、过刃后更快刹住。缩短送刃时间以限制最大前移量。
        let back = if heavy { back * 1.41 } else { back };
        let launch = if heavy { launch + 0.009 } else { launch };
        let through = if heavy { through * 0.68 } else { through };
        let reach = if heavy { reach + 0.028 } else { reach };
        let wind = ease(t / launch);
        let u = ((t - launch) / (CONTACT - launch)).clamp(0., 1.);
        let speed = if heavy { 0.99 } else { 0.54 };
        let drive = u * u * (3. - speed - (2. - speed) * u);
        let v = ((t - CONTACT) / through).clamp(0., 1.);
        let follow = (reach + back) * 0.5 * speed * through / (CONTACT - launch);
        let planted = CONTACT + through;
        let q = ((t - planted) / (finish - planted)).clamp(0., 1.);
        let return_step = ease(if heavy { q * (0.48 + 0.52 * q) } else { q });
        let stride = (-back * wind + (reach + back) * drive + follow * v * (2. - v))
            * (1. - return_step)
            - 0.022 * pulse(t, finish - 0.13, finish, finish + 0.08);
        let mut shift = dir * stride;
        if matches!(self, Self::Blade | Self::Glaive) {
            // 挥刃方向与刀光一致，左右镜像时不反转上下重心。
            let cross = dir.perp() * if dir.x < 0. { -1. } else { 1. };
            shift += cross
                * (0.054 * pulse(t, 0.207, 0.342, finish) - 0.046 * pulse(t, 0., launch, CONTACT));
        }
        shift
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub weapon: Weapon,
    pub target: Vec2,
    pub heavy: bool,
}

impl Swing {
    pub(crate) fn step(self, dir: Vec2, t: f32) -> Vec2 {
        self.weapon.stride(dir, t, self.heavy)
    }

    /// 冲出和撤步各换一次支撑脚。接触时落地，射手和器械始终站定。
    pub(crate) fn lift(self, t: f32) -> f32 {
        let (height, start, end) = match self.weapon {
            Weapon::Bow | Weapon::Bolt | Weapon::Stone => return 0.,
            Weapon::Blade | Weapon::Glaive | Weapon::Charge => (0.044, 0.123, 0.70),
            Weapon::Spear => (0.035, 0.152, 0.62),
            _ => (0.022, 0.143, 0.57),
        };
        height
            * (if self.heavy { 1.24 } else { 1. })
            * (pulse(t, start, 0.214, CONTACT) + 0.63 * pulse(t, 0.38, 0.49, end))
    }

    pub(crate) fn lean(self, t: f32) -> f32 {
        let (weight, peak) = match self.weapon {
            Weapon::Bow | Weapon::Bolt | Weapon::Stone => return 0.,
            Weapon::Blade | Weapon::Glaive => (0.63, CONTACT + 0.052),
            Weapon::Spear | Weapon::Charge => (0.56, CONTACT + 0.018),
            _ => (1., CONTACT + 0.026),
        };
        let weight = if self.heavy { weight * 1.34 } else { weight };
        weight
            * (-0.133 * pulse(t, 0., 0.147, CONTACT) + 0.163 * pulse(t, 0.16, peak, 0.494)
                - 0.062 * pulse(t, 0.422, 0.552, 0.717))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reaction {
    pub direction: Vec2,
    pub force: f32,
    pub weapon: Weapon,
    pub special: bool,
}
impl Reaction {
    /// 轻击与重击之间平滑过渡，专属招式有独立的受击演出。
    pub(crate) fn shock(self) -> f32 {
        if self.special {
            0.
        } else {
            ease((self.force - 0.45) / 0.32)
        }
    }

    fn timing(self) -> (f32, f32, f32) {
        match self.weapon {
            Weapon::Bow | Weapon::Bolt => (0.095, 0.32, 0.015),
            Weapon::Blade | Weapon::Glaive | Weapon::Stone => (0.142, 0.46, 0.085),
            Weapon::Charge | Weapon::Spear => (0.125, 0.43, 0.064),
            _ => (0.108, 0.38, 0.043),
        }
    }

    pub(crate) fn plant(self, defeated: bool) -> f32 {
        if defeated {
            0.24
        } else if self.special {
            0.198
        } else {
            self.timing().0 + 0.025 + 0.054 * self.force
        }
    }
    /// 一次击中时先压缩，随后后仰、回弹，脚下始终保持同一逻辑站位。
    pub fn stagger(self, t: f32, defeated: bool) -> (Vec2, f32) {
        let f = self.force;
        if !self.special && !defeated {
            let (push, brace, height) = self.timing();
            // 先受力后滑步，重击落脚更迟。回正时微微越过静止点，不反复振荡。
            let shock = self.shock();
            let peak = 0.072 + 0.285 * f + 0.054 * shock;
            let brake_in = 1. - (t / push).clamp(0., 1.);
            let kick = 1. - brake_in.powi(3) * (1. - shock * (1. - brake_in));
            let plant = self.plant(false);
            // 脚跟先着地，惯性再将人带出一小段，身体压住后才发力回正。
            let brake = plant + 0.059 * shock;
            let slide = 0.19 * shock * (1. - ease((t - push * 0.42) / (brake - push * 0.42)));
            let settle = ease((t - brake) / (brace + 0.05 * f - brake));
            let rebound = 0.041 * f * pulse(t, brace - 0.055, brace + 0.042, brace + 0.146);
            let air = (t / plant).clamp(0., 1.);
            let lift = height * f * f * 4. * air * (1. - air);
            return (
                self.direction * (peak * kick * (1. - slide) * (1. - settle) - rebound),
                lift,
            );
        }
        let duration = 0.17 + 0.05 * f;
        let peak = if defeated { 0.405 } else { 0.075 + 0.245 * f };
        let impulse = 1. - (1. - (t / duration).clamp(0., 1.)).powi(3);
        let settle = if defeated {
            1.
        } else {
            1. - ease((t - duration) / 0.318)
        };
        let recoil = if defeated {
            0.
        } else {
            0.034 * f * pulse(t, 0.385, 0.51, 0.615)
        };
        let air = if defeated { 0.108 } else { 0.061 * f * f };
        let lift = air * ((t / 0.259).clamp(0., 1.) * PI).sin().max(0.);
        (self.direction * (peak * impulse * settle - recoil), lift)
    }
}

/// 尘土沿运动的反方向翻起，使用稳定序列，快进、回放都走相同的轨迹。
pub fn dust(foot: Vec2, unit: f32, dir: Vec2, time: f32, weight: f32) {
    if !(0.0..0.38).contains(&time) || weight <= 0. {
        return;
    }
    for i in 0..9 {
        let seed = ((i * 7) % 9) as f32 / 9.;
        let k = ((time - 0.064 * seed) / (0.234 + seed * 0.078)).clamp(0., 1.);
        if k <= 0. || k >= 1. {
            continue;
        }
        let velocity = vec2((seed - 0.45) * 0.58, -0.06 - 0.31 * (i % 4) as f32 / 4.) - dir * 0.23;
        let centre = foot + unit * (velocity * (1. - (1. - k).powi(2)) + vec2(0., 0.075 * k * k));
        let r = unit * (0.04 + seed * 0.08 + 0.09 * k);
        let alpha = weight * 0.37 * (1. - k).powi(2);
        draw_ellipse(
            centre.x,
            centre.y,
            r,
            r * 0.65,
            0.,
            Color::new(0.94, 0.78, 0.52, alpha),
        );
        if i % 2 == 0 {
            draw_circle(
                centre.x,
                centre.y - r,
                0.024 * unit,
                Color::new(0.47, 0.29, 0.115, alpha * 2.),
            );
        }
    }
}

impl Weapon {
    fn swing_arc(self) -> bool {
        matches!(
            self,
            Weapon::Blade | Weapon::Glaive | Weapon::Other | Weapon::Charge | Weapon::Lash
        )
    }
}

impl Swing {
    /// Sample the painted weapon at a particle's birth, independent of render FPS.
    pub(crate) fn tip(
        self,
        from: Vec2,
        to: Vec2,
        tile: f32,
        launch: Option<Vec2>,
        t: f32,
        u: f32,
    ) -> Vec2 {
        let delta = to - from;
        let dir = delta.normalize_or_zero();
        if self.weapon.projectile() {
            let s = (t - super::SHOT_RELEASE) / (CONTACT - super::SHOT_RELEASE);
            let drop = delta.length().min(5. * tile)
                * match self.weapon {
                    Weapon::Bolt => 0.048,
                    Weapon::Stone => 0.24,
                    _ => 0.13,
                };
            let start = launch.unwrap_or(from + dir * tile * 0.31 - Vec2::Y * tile * 0.094);
            start.lerp(to, s) + vec2(0., -drop * 4. * s * (1. - s))
        } else if self.weapon.swing_arc() {
            let weight = pulse(t, 0.135, CONTACT, 0.422);
            let cross = dir.perp();
            let blade = matches!(self.weapon, Weapon::Blade | Weapon::Glaive);
            let side = if dir.x < 0. { -1. } else { 1. };
            let radius = if blade { 1.36 } else { 0.59 };
            let head = if t < CONTACT {
                -1.28 * (1. - ((t - 0.135) / (CONTACT - 0.135)).max(0.).powi(2))
            } else {
                1.26 * (1. - (1. - (t - CONTACT) / 0.145).max(0.).powi(2))
            };

            let angle = head - (1. - u) * (0.24 + 1.16 * weight);
            to + tile * radius * (dir * ((angle.cos() - 1.) * 0.48) + side * cross * angle.sin())
        } else {
            let u = ((t - 0.141) / (CONTACT - 0.141)).clamp(0., 1.);
            let through = 1. - (1. - (t - CONTACT) / 0.09).clamp(0., 1.).powi(2);
            from.lerp(to, u * u * (2.35 - 1.35 * u)) + dir * tile * (0.15 * through)
        }
    }

    // 从交锋双方的格心算出兵刃的轨迹。斜向作战和纵向出招都落在受击者身上。
    pub fn draw(self, from: Vec2, to: Vec2, tile: f32, t: f32, launch: Option<Vec2>) {
        use super::impact::{ink, stroke};
        let delta = to - from;
        let dir = delta.normalize_or_zero();
        if dir == Vec2::ZERO {
            return;
        }
        let cross = dir.perp();
        if self.weapon.projectile() {
            let k = (t - super::SHOT_RELEASE) / (CONTACT - super::SHOT_RELEASE);
            if !(0.0..1.).contains(&k) {
                return;
            }
            let flight = |s| {
                self.tip(
                    from,
                    to,
                    tile,
                    launch,
                    super::SHOT_RELEASE + s * (CONTACT - super::SHOT_RELEASE),
                    1.,
                )
            };
            let tip = flight(k);
            let d = (tip - flight(k - 0.04)).normalize_or_zero();
            if self.weapon == Weapon::Stone {
                for n in (1..=5).rev() {
                    let w = 1. - n as f32 / 6.;
                    let p = flight((k - 0.046 * n as f32).max(0.));
                    draw_circle(p.x, p.y, tile * 0.115 * w, ink(0xf3d29c, 0.48 * w));
                }
                // 石筐里的灰岩保持相同轮廓与棱面明暗，离斗后随飞行滚动。
                let rim = |i: usize| {
                    let a = (i as f32 / 9. + 0.82 * k) * 2. * PI;
                    tip + Vec2::from_angle(a) * tile * if i % 3 == 0 { 0.119 } else { 0.128 }
                };
                draw_poly(tip.x, tip.y, 9, tile * 0.143, 295.2 * k, ink(0x31221f, 1.));
                let hub = tip - vec2(0.021, 0.035) * tile;
                for (i, rgb) in [
                    0x9c887a, 0x76645e, 0x4c4144, 0x685556, 0xa59282, 0xb6a090, 0xe2cdb6, 0xc8b5a8,
                    0x85756b,
                ]
                .into_iter()
                .enumerate()
                {
                    draw_triangle(hub, rim(i), rim(i + 1), ink(rgb, 1.));
                }
                return;
            }
            let tail = tip - d * tile * 0.57;
            let feather = d.perp() * tile;
            stroke(
                10,
                |u| flight(k * (0.46 + u * 0.54)),
                0.036 * tile,
                ink(0xffdd9d, 0.48),
            );
            draw_line(
                tip.x,
                tip.y,
                tail.x,
                tail.y,
                0.055 * tile,
                ink(0x482918, 1.),
            );
            draw_line(
                tip.x,
                tip.y,
                tail.x,
                tail.y,
                0.016 * tile,
                ink(0xffdaa6, 1.),
            );
            let p = tip - d * tile * 0.14;
            draw_triangle(
                tip,
                p + feather * 0.056,
                p - feather * 0.056,
                ink(0xf7f4ef, 1.),
            );
            draw_triangle(
                tail + d * 0.17 * tile,
                tail + feather * 0.062,
                tail - feather * 0.062,
                ink(0xe38840, 1.),
            );
            return;
        }
        let weight = pulse(t, 0.135, CONTACT, 0.422);
        if weight == 0. {
            return;
        }
        let (rim, bright) = match self.weapon {
            Weapon::Blade | Weapon::Glaive => (0x0bb98b, 0xd5fff3),
            Weapon::Spear => (0xf46018, 0xfff2af),
            _ => (0xdf993a, 0xfffae0),
        };
        if self.weapon.swing_arc() {
            let arc = |u| self.tip(from, to, tile, launch, t, u);
            stroke(21, arc, 0.115 * tile * weight, ink(rim, 0.40 * weight));
            stroke(21, arc, 0.038 * tile * weight, ink(bright, weight));
            stroke(
                21,
                |k| arc(k) + dir * tile * 0.079,
                0.012 * tile * weight,
                ink(0xffdf86, weight),
            );
        } else {
            let tip = self.tip(from, to, tile, launch, t, 1.);
            let start = 0.22 + 0.58 * ease((t - CONTACT) / 0.125);
            let trail = |u: f32| from.lerp(tip, start + u * (1. - start));
            stroke(10, trail, 0.086 * tile * weight, ink(rim, 0.61 * weight));
            stroke(10, trail, 0.024 * tile * weight, ink(bright, weight));
            for side in [-1., 1.] {
                stroke(
                    9,
                    |u| trail(u * 0.91) + side * cross * tile * 0.12 * (1. - u),
                    0.015 * tile * weight,
                    ink(bright, 0.69 * weight),
                );
            }
        }
    }
}

impl Reaction {
    // 脚跟擦地时沿受力方向铲起两侧的浮土，落地后很快散开。
    pub(crate) fn skid(self, mask: &Texture2D, at: Vec2, tile: f32, dt: f32) {
        let weight = self.shock();
        if weight <= 0. || !(0.0..0.28).contains(&dt) {
            return;
        }
        let q = dt / 0.28;
        let spread = q * (2. - q);
        let alpha = weight * pulse(q, 0., 0.14, 1.);
        for side in [-1., 1.] {
            let dir = self.direction + self.direction.perp() * side;
            let center =
                at + tile * (dir * (0.064 + 0.28 * spread) * vec2(1., 0.48) - Vec2::Y * q * 0.13);
            let r = tile * vec2(0.29 + 0.17 * q, 0.066 + 0.21 * q);
            draw_texture_ex(
                mask,
                center.x - r.x,
                center.y - r.y,
                Color::new(0.98, 0.8, 0.5, 0.54 * alpha),
                DrawTextureParams {
                    dest_size: Some(r * 2.),
                    ..Default::default()
                },
            );
        }
    }

    /// 顿帧第一格已有短促的金属裂光，粒子随后接棒。斩击沿刃面切下，枪箭向前迸射。
    pub(crate) fn glint(self, at: Vec2, tile: f32, age: f32) {
        use super::impact::ink;
        if self.special || !(0.0..0.096).contains(&age) {
            return;
        }
        let axis = self.direction;
        let side = axis.perp() * if axis.x < 0. { -1. } else { 1. };
        let (cut, spread, size) = match self.weapon {
            Weapon::Blade | Weapon::Glaive => (side, axis, 1.1),
            Weapon::Bow | Weapon::Bolt => (axis, side, 0.60),
            Weapon::Spear | Weapon::Pike => (axis, side, 0.96),
            _ => (axis * 0.8 + side * 0.6, side * 0.8 - axis * 0.6, 0.88),
        };
        let power = tile * size * (0.61 + 0.63 * self.force);
        let u = age / 0.096;
        let fade = (1. - u).powi(2);
        // 重击在短轴收细，长轴沿破甲方向贯穿。火花从同一个裂口展开。
        let stretch = if matches!(self.weapon, Weapon::Blade | Weapon::Glaive) {
            0.20
        } else {
            0.47
        };
        let cut = cut * (1. + stretch * self.shock());
        let spread = spread * (1. - 0.24 * self.shock());
        for (along, across, len) in [
            (1., 0.23, 0.53),
            (0.54, -0.84, 0.36),
            (-0.51, 0.87, 0.31),
            (-0.91, -0.43, 0.26),
            (0.95, -0.31, 0.42),
        ] {
            let d = cut * along + spread * across;
            let end = at + d * (len * power * (0.79 + u));
            let p = at.lerp(end, u);
            let wing = d.perp() * power * 0.039 * (1. - u);
            draw_triangle(
                p - wing,
                p + wing,
                end,
                ink(self.weapon.light_color(), fade),
            );
            let core = wing * 0.51;
            draw_triangle(p - core, p + core, end.lerp(p, 0.18), ink(0xfffada, fade));
        }
    }

    // 亮点只在接触瞬间出现，碎屑离开受击者后按原来的速度和重力下落。
    pub fn sparks(self, centre: Vec2, tile: f32, t: f32) {
        use super::impact::ink;
        if !(0.0..0.41).contains(&t) {
            return;
        }
        let axis = self.direction;
        let cross = axis.perp();
        let heat = 1. - ease(t / 0.14);
        let power = 0.62 + 0.38 * self.force;
        let count = if self.special { 6 } else { 9 };
        let core = if matches!(self.weapon, Weapon::Blade | Weapon::Glaive) {
            0xd2ffef
        } else {
            0xffefad
        };
        if heat > 0. && !self.special {
            for j in 1..=4 {
                draw_circle(
                    centre.x,
                    centre.y,
                    tile * power * heat * j as f32 * 0.085,
                    ink(core, heat * 0.16),
                );
            }
            // Light follows the blade. Taper each ray to a point and let the chips outlive it.
            let tangent = axis * 0.92 - cross * 0.39;
            for ray in [
                tangent * 0.39,
                -tangent * 0.27,
                tangent.perp() * 0.21,
                -tangent.perp() * 0.16,
            ] {
                let edge = ray.normalize().perp() * tile * 0.04 * heat;
                draw_triangle(
                    centre - edge,
                    centre + edge,
                    centre + ray * tile * power * heat,
                    ink(0xfff8d3, heat),
                );
            }
        }
        for i in 0..count {
            let noise = (((i * 7 + 2) % 11) as f32) / 11.;
            let life = 0.16 + noise * 0.24;
            let a = t / life;
            if a >= 1. {
                continue;
            }
            let angle = 2.40 * i as f32;
            let speed = 0.31 + noise * 0.36;
            let vel = (cross * angle.cos() + axis * (angle.sin() * 0.67 + 0.27) - Vec2::Y * 0.30)
                * speed
                * tile
                * power;
            let at = |k: f32| centre + vel * (1. - (1. - k).powi(2)) + Vec2::Y * tile * 0.4 * k * k;
            let head = at(a);
            let tail = at((a - 0.22).max(0.));
            let wing = (head - tail).normalize_or_zero().perp() * tile * 0.024;
            draw_triangle(
                tail,
                head + wing,
                head - wing,
                ink(if i % 2 == 0 { core } else { 0xffad37 }, 1. - a * a),
            );
        }
    }
}

pub const DRILL_START: f32 = 0.90;
pub const DRILL_ROUND: f32 = 1.40;
pub fn drill_beat(t: f32) -> (usize, f32) {
    let turn = (((t - DRILL_START) / DRILL_ROUND).floor() as i32).clamp(0, 2) as usize;
    let elapsed = t - DRILL_START - DRILL_ROUND * turn as f32;
    let stop = super::TRIO[turn].weapon().stop(false, turn != 0);
    let local = if elapsed <= CONTACT {
        elapsed
    } else if elapsed < CONTACT + stop {
        CONTACT
    } else {
        elapsed - stop * (1. - ease((elapsed - 0.68) / 0.39))
    };
    (turn, local)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promoted_units_keep_their_weapons() {
        for ranged in [true, false] {
            assert_eq!(Weapon::of("catapult_master", ranged), Weapon::Stone);
        }
        assert_eq!(Weapon::of("chariot_master", false), Weapon::Charge);
        assert_eq!(Weapon::of("beast_4", false), Weapon::Lash);
    }

    #[test]
    fn windup_contact_and_recovery_follow_the_same_axis() {
        for weapon in [
            Weapon::Blade,
            Weapon::Spear,
            Weapon::Sword,
            Weapon::Other,
            Weapon::Pike,
            Weapon::Charge,
            Weapon::Lash,
        ] {
            let dir = vec2(-0.8, 0.6);
            assert!(weapon.step(dir, 0.097).dot(dir) < 0.);
            assert!(weapon.step(dir, CONTACT).dot(dir) > 0.22);
            assert_eq!(weapon.step(dir, 0.81), Vec2::ZERO);
            assert!(weapon.lead().0 < CONTACT);
            let reaction = Reaction {
                direction: dir,
                weapon,
                special: false,
                force: 0.8,
            };
            let (kick, lift) = reaction.stagger(0.116, false);
            assert!(kick.dot(dir) > 0.20 && lift > 0.);
            assert_eq!(reaction.stagger(0.62, false), (Vec2::ZERO, 0.));
            for frame in 0..55 {
                let (offset, lift) = reaction.stagger(frame as f32 / 60., true);
                assert!(offset.length() < 0.406 && (0.0..0.11).contains(&lift));
            }
        }
        for class in ["archer", "catapult", "crossbow"] {
            let weapon = Weapon::of(class, true);
            assert!(weapon.projectile());
            assert!(weapon.step(Vec2::X, 0.124).x < 0.);
            assert_eq!(weapon.step(Vec2::X, 0.5), Vec2::ZERO);
        }
    }

    #[test]
    fn heavy_stride_lands_on_contact_and_keeps_projectiles_fixed() {
        for weapon in [
            Weapon::Glaive,
            Weapon::Spear,
            Weapon::Sword,
            Weapon::Charge,
            Weapon::Other,
            Weapon::Pike,
            Weapon::Bow,
            Weapon::Bolt,
            Weapon::Stone,
        ] {
            let light = Swing {
                weapon,
                heavy: false,
                target: Vec2::X,
            };
            let hard = Swing {
                heavy: true,
                ..light
            };
            for t in [0., CONTACT, 0.81] {
                assert_eq!(hard.lift(t), 0.);
            }
            if weapon.projectile() {
                for t in [super::super::SHOT_RELEASE, 0.21, CONTACT, 0.475] {
                    assert_eq!(hard.step(Vec2::X, t), light.step(Vec2::X, t));
                    assert_eq!((hard.lean(t), hard.lift(t)), (0., 0.));
                }
                continue;
            }
            let d = |t| hard.step(Vec2::X, t).x;
            assert!(d(0.13) < light.step(Vec2::X, 0.13).x && hard.lift(0.21) > 0.);
            assert!(d(CONTACT) > light.step(Vec2::X, CONTACT).x);
            let dt = 0.0001;
            let approach = (d(CONTACT) - d(CONTACT - dt)) / dt;
            let follow = (d(CONTACT + dt) - d(CONTACT)) / dt;
            let normal = (light.step(Vec2::X, CONTACT) - light.step(Vec2::X, CONTACT - dt)).x / dt;
            assert!(approach > 1.5 * normal);
            assert!(follow > 0. && (approach - follow).abs() < 0.05);
            assert_eq!(hard.step(Vec2::X, 0.81), Vec2::ZERO);
        }
    }

    #[test]
    fn rehearsal_holds_the_actual_impact_frame_once() {
        for i in 0..3 {
            let start = DRILL_START + DRILL_ROUND * i as f32;
            let stop = super::super::TRIO[i].weapon().stop(false, i > 0);
            assert_eq!(drill_beat(start + CONTACT + stop * 0.5), (i, CONTACT));
            assert!(drill_beat(start + CONTACT + stop + 0.01).1 > CONTACT);
            assert!((drill_beat(start + 1.12).1 - 1.12).abs() < 0.0001);
        }
    }
}
