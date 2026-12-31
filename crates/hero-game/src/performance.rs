//! 刘关张独立逐帧图集。画面按时间选格，动作位移和命中事件共用同一时钟。
//! 图集保持原始像素，脚底锚点与刀尖、矛尖的跨格范围单独登记。
use macroquad::prelude::*;
use std::f32::consts::TAU;
pub(crate) mod breath;
pub(crate) mod brush;
mod contact;
pub(crate) mod edge;
pub(crate) mod lighting;
pub(crate) mod impact;
pub(crate) mod magic;
pub(crate) mod particles;
pub(crate) mod stance;
pub use contact::{drill_beat, dust, Reaction, Swing, Weapon, DRILL_ROUND, DRILL_START, SOUNDS};
pub use impact::IMPACT_LIFE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hero {
    Liu,
    Guan,
    Zhang,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Rest,
    Walk,
    Attack,
    Hurt,
    Skill,
}
pub const CONTACT: f32 = 0.27;
/// 弓弦松开、弩机击发和飞行物起点共用的时刻。
pub(crate) const SHOT_RELEASE: f32 = 0.11;
pub const SKILLS: &str = "heroes/skills";
pub const TRIO: [Hero; 3] = [Hero::Liu, Hero::Guan, Hero::Zhang];

pub struct Frame<'a> {
    pub tex: &'a Texture2D,
    pub feet: Vec2,
    pub height: f32,
    pub lean: f32,
    pub flip: bool,
    pub field: bool,
    pub back: bool,
    pub act: Act,
    pub time: f32,
    pub tint: Color,
}

pub(crate) fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
pub(crate) fn pulse(x: f32, a: f32, b: f32, c: f32) -> f32 {
    if x < b {
        ease((x - a) / (b - a))
    } else {
        1. - ease((x - b) / (c - b))
    }
}
fn phase(t: f32, steps: [f32; 5]) -> usize {
    steps.partition_point(|&v| v <= t)
}
impl Hero {
    pub fn from_model(key: &str) -> Option<Self> {
        match key {
            "cast00" => Some(Self::Zhang),
            "cast01" => Some(Self::Guan),
            "cast02" => Some(Self::Liu),
            _ => None,
        }
    }
    pub fn sheet(self, field: bool) -> &'static str {
        match (self, field) {
            (Self::Liu, true) => "heroes/liu_field",
            (Self::Liu, false) => "heroes/liu_camp",
            (Self::Guan, true) => "heroes/guan_field",
            (Self::Guan, false) => "heroes/guan_camp",
            (Self::Zhang, true) => "heroes/zhang_field",
            (Self::Zhang, false) => "heroes/zhang_camp",
        }
    }
    fn stride(self, time: f32, field: bool) -> f32 {
        let seconds = match (self, field) {
            (Self::Liu, true) => 0.44,
            (Self::Guan, true) => 0.41,
            (Self::Zhang, true) => 0.36,
            (Self::Liu, false) => 0.49,
            (Self::Guan, false) => 0.55,
            (Self::Zhang, false) => 0.43,
        };
        (time / seconds).rem_euclid(1.)
    }
    fn cell(self, field: bool, back: bool, act: Act, t: f32) -> (usize, usize) {
        let walk_row = if !field && back { 3 } else { 0 };
        match act {
            Act::Rest => (walk_row, 0),
            Act::Walk => (walk_row, (self.stride(t, field) * 6.) as usize % 6),
            Act::Hurt => (
                2,
                phase(
                    t,
                    match self {
                        Self::Liu => [0.025, 0.078, 0.16, 0.29, 0.46],
                        Self::Guan => [0.022, 0.085, 0.175, 0.32, 0.49],
                        Self::Zhang => [0.02, 0.065, 0.15, 0.255, 0.425],
                    },
                ),
            ),
            Act::Attack | Act::Skill => {
                let skill = field && act == Act::Skill;
                // 进剑晚一格到达剑尖，出招时刻仍与实际扣血同步。
                let cuts = match (self, field, skill) {
                    (Self::Liu, true, true) => [0.07, 0.17, 0.295, 0.47, 0.58],
                    (Self::Liu, false, _) => [0.038, 0.11, 0.195, CONTACT, 0.50],
                    (Self::Liu, _, _) => [0.06, 0.135, CONTACT, 0.36, 0.54],
                    (Self::Guan, _, _) => [0.05, 0.15, CONTACT, 0.365, 0.53],
                    (Self::Zhang, _, _) => [0.05, 0.16, CONTACT, 0.338, 0.485],
                };
                (if skill { 3 } else { 1 }, phase(t, cuts))
            }
        }
    }
    fn anchor(self, field: bool, row: usize, c: usize) -> Vec2 {
        // 锚点由每帧的躯干和支撑脚决定，腾空帧沿用落地时的地面高度。
        let (xs, ground) = match (self, field, row) {
            (Self::Liu, true, 1) => ([130, 126, 129, 110, 100, 136], 237),
            (Self::Liu, true, _) => ([130, 131, 131, 131, 130, 129], 237),
            (Self::Guan, true, 1 | 3) => ([127, 128, 130, 117, 111, 126], 237),
            (Self::Guan, true, _) => ([128, 129, 129, 127, 125, 125], 237),
            (Self::Zhang, true, 1 | 3) => ([127, 129, 128, 119, 118, 126], 234),
            (Self::Zhang, true, _) => ([127, 128, 127, 128, 127, 127], 234),
            (Self::Liu, false, 0) => ([155, 151, 143, 132, 126, 121], 243),
            (Self::Liu, false, 1) => ([155, 157, 152, 145, 133, 147], 237),
            (Self::Liu, false, 2) => ([155, 151, 143, 140, 142, 136], 238),
            (Self::Liu, false, _) => ([151, 144, 138, 134, 128, 121], 240),
            (Self::Guan, false, 0) => ([168, 164, 157, 144, 142, 133], 246),
            (Self::Guan, false, 1) => ([163, 154, 157, 149, 143, 133], 239),
            (Self::Guan, false, 2) => ([167, 166, 156, 152, 137, 134], 242),
            (Self::Guan, false, _) => ([160, 147, 139, 127, 119, 112], 240),
            (Self::Zhang, false, 0) => ([164, 165, 165, 164, 165, 164], 236),
            (Self::Zhang, false, 1) => ([160, 160, 155, 146, 143, 152], 227),
            (Self::Zhang, false, 2) => ([165, 163, 156, 155, 148, 144], 233),
            (Self::Zhang, false, _) => ([165, 158, 149, 143, 137, 136], 240),
        };
        vec2(xs[c] as f32, ground as f32)
    }
    // 部分兵器伸到了相邻单元的留白内。只拆分纹理取样窗口，不拉伸图像。
    fn edge(self, field: bool, row: usize, edge: usize, y: i32) -> i32 {
        match (self, field, row, edge) {
            (Self::Liu, false, 1, 4) if (104..152).contains(&y) => -66,
            (Self::Zhang, false, 1, 2) if (48..88).contains(&y) => -21,
            (Self::Zhang, false, 1, 3) if (128..192).contains(&y) => -47,
            (Self::Zhang, false, 1, 4) if (112..176).contains(&y) => -42,
            (Self::Zhang, false, 1, 5) if (160..240).contains(&y) => 24,
            (Self::Guan, false, 1, 4) => -30,
            (Self::Guan, false, 1, 5) => -9,
            (Self::Guan, true, 1, 4) => -6,
            (Self::Guan, true, 1, 5) => 5,
            (Self::Guan, false, 2, 4) => 14,
            (Self::Zhang, true, 1 | 3, 4) => 6,
            (Self::Zhang, true, 1, 5) => 10,
            (Self::Zhang, true, 1 | 3, 2) => -8,
            _ => 0,
        }
    }
    pub fn draw(self, frame: Frame<'_>) {
        let Frame {
            tex,
            feet,
            height,
            lean,
            flip,
            field,
            back,
            act,
            time: t,
            tint,
        } = frame;
        let (row, col) = self.cell(field, back, act, t);
        let anchor = self.anchor(field, row, col);
        let scale = height / if field { 224. } else { 230. };
        let direction = if flip == field { -1. } else { 1. };
        let v = match act {
            Act::Rest => Vec2::ZERO,
            Act::Walk => {
                let a = TAU * self.stride(t, field);
                let dy = if field && self != Self::Liu {
                    a.sin() * 0.019
                } else {
                    -0.021 * a.sin().abs()
                };
                vec2(0.009 * direction * a.sin(), dy)
            }
            Act::Hurt => vec2(
                -direction * (if field { 0.018 } else { 0.061 }) * pulse(t, 0., 0.12, 0.52),
                0.024 * pulse(t, 0.09, 0.235, 0.47),
            ),
            Act::Skill if self == Self::Liu => vec2(0., -0.045 * pulse(t, 0., 0.30, 0.61)),
            _ => vec2(
                direction
                    * (0.046 * pulse(t, 0.18, CONTACT, 0.53)
                        - 0.054 * pulse(t, 0., 0.145, CONTACT)),
                0.012 * pulse(t, 0., 0.15, 0.32),
            ),
        };
        let feet = feet + v * height;
        let (top, bottom) = match (self, field, row, col) {
            (Self::Guan, false, 0, 2) | (Self::Guan, true, 2, 1) => (0, 250),
            (Self::Guan, false, 1, 2) | (Self::Guan, true, 3, 1) => (-6, 256),
            _ => (0, 256),
        };
        let cuts: &[i32] = match (self, field, row) {
            (Self::Liu, false, 1) => &[104, 152, 256],
            (Self::Zhang, false, 1) => &[48, 88, 112, 128, 160, 176, 192, 240, 256],
            _ => &[bottom],
        };
        let mut y = top;
        for &end in cuts {
            let a = self.edge(field, row, col, y);
            let b = 256 + self.edge(field, row, col + 1, y);
            let src = Rect::new(
                (col as i32 * 256 + a) as f32,
                (row as i32 * 256 + y) as f32,
                (b - a) as f32,
                (end - y) as f32,
            );
            let x = if flip {
                anchor.x - b as f32
            } else {
                a as f32 - anchor.x
            };
            let dest = feet + vec2(x, y as f32 - anchor.y) * scale;
            if act == Act::Rest {
                // 兼容只有三英旧图集的资源包。
                let rig = if field && self != Self::Liu {
                    breath::RIDER
                } else {
                    breath::CAMP
                };
                let body = Rect::new(dest.x, dest.y, src.w * scale, src.h * scale);
                breath::Breath::new(t, self as usize).draw(rig, tex, src, body, flip, tint);
                return;
            }
            draw_texture_ex(
                tex,
                dest.x,
                dest.y,
                tint,
                DrawTextureParams {
                    source: Some(src),
                    dest_size: Some(src.size() * scale),
                    flip_x: flip,
                    rotation: lean,
                    pivot: Some(feet),
                    ..Default::default()
                },
            );
            y = end;
        }
        if act == Act::Attack && !field {
            let a = pulse(t, 0.16, CONTACT, 0.445);
            if a > 0. {
                let c = match self {
                    Hero::Liu => 0xfff2ad,
                    Hero::Guan => 0x8fffe5,
                    Hero::Zhang => 0xff993f,
                };
                let mut color = Color::from_hex(c);
                let hand = feet - vec2(0., height * 0.405);
                let sweep = ease((t - 0.145) / 0.235);
                for i in 0..14 {
                    let point = |n: usize| {
                        let k = (sweep - (14 - n) as f32 / 25.).clamp(0., 1.);
                        let (x, y) = match self {
                            Self::Guan => (
                                0.12 + 0.74 * ((k - 0.5) * 2.65).cos(),
                                0.48 * ((k - 0.5) * 2.65).sin(),
                            ),
                            Self::Zhang => (0.26 + k * 0.72, -0.08 - k * 0.045),
                            Self::Liu => (0.29 + 0.50 * ((k - 0.6) * 1.86).cos(), 0.38 * k - 0.22),
                        };
                        hand + vec2(direction * x, y) * height
                    };
                    let (p, q) = (point(i), point(i + 1));
                    if p == q {
                        continue;
                    }
                    let weight = (i + 1) as f32 / 14.;
                    color.a = a * weight * 0.85;
                    draw_line(p.x, p.y, q.x, q.y, height * 0.075 * weight, color);
                    draw_line(
                        p.x,
                        p.y,
                        q.x,
                        q.y,
                        height * 0.024 * weight,
                        Color::new(1., 1., 1., a * weight),
                    );
                }
            }
        }
    }
}

/// 在上传 GPU 前消去半透明雾层。保留高亮的白色火芯，并让每格边缘柔和收束。
/// 只处理技能贴图的混合权重，方便更换原画和复用游戏的普通透明混合管线。
pub fn prepare_skills(image: &mut Image) {
    let w = image.width as usize;
    for (i, p) in image.bytes.chunks_exact_mut(4).enumerate() {
        let x = i % w % 256;
        let y = i / w % 256;
        let rim = x.min(255 - x).min(y.min(255 - y)) as f32;
        let chroma = p[0].max(p[1]).max(p[2]) - p[0].min(p[1]).min(p[2]);
        let alpha = p[3] as f32;
        let pigment = ease((chroma as f32 - 8.) / 54.);
        let core = ease((alpha - 248.) / 7.);
        // 原画金凤周围有高亮残雾，按光心到边缘的椭圆距离保护白色火芯。
        let dx = (x as f32 - 127.5) / 127.5;
        let dy = (y as f32 - 127.5) / 127.5;
        let core = core * ease((0.67 - dx * dx - dy * dy) / 0.33);
        p[3] = (alpha * pigment.max(core) * ease(rim / 25.)).round() as u8;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skill {
    Sweep,
    Spear,
    Heal,
    Rally,
    Spell(magic::Spell),
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effect_edges_disappear_and_cores_keep_their_light() {
        let mut image = Image::gen_image_color(512, 256, WHITE);
        let point = |x: usize| 128 * 512 + x;
        image.get_image_data_mut()[point(85)] = [250, 250, 252, 160];
        image.get_image_data_mut()[point(98)] = [48, 208, 150, 197];
        prepare_skills(&mut image);
        for x in [0, 85, 255, 256, 511] {
            assert_eq!(image.get_image_data()[point(x)][3], 0);
        }
        assert_eq!(image.get_image_data()[point(98)][3], 197);
        assert_eq!(image.get_image_data()[point(128)][3], 255);
    }

    #[test]
    fn six_distinct_cels_and_valid_weapons() {
        for hero in TRIO {
            for field in [false, true] {
                for act in [Act::Walk, Act::Attack, Act::Hurt, Act::Skill] {
                    let mut frames = [false; 6];
                    for i in 0..90 {
                        let (row, c) = hero.cell(field, false, act, i as f32 / 100.);
                        frames[c] = true;
                        for y in 0..256 {
                            let x = c as i32 * 256 + hero.edge(field, row, c, y);
                            let right = (c + 1) as i32 * 256 + hero.edge(field, row, c + 1, y);
                            assert!(x >= 0 && right <= 1536 && x < right);
                        }
                    }
                    assert!(frames.into_iter().all(|v| v));
                }
            }
            assert_eq!(hero.cell(false, true, Act::Walk, 0.).0, 3);
            assert_eq!(hero.cell(true, false, Act::Skill, 0.3).0, 3);
        }
    }
}

// Developer-only frame capture during SHIN_DEV_SMOKE. This calls the same
// atlas sampler and skill renderer as the playable campaign.
#[cfg(not(target_arch = "wasm32"))]
pub fn contact_sheet(ctx: &crate::app::Ctx, t: f32) -> bool {
    use crate::gfx::{Align, TextStyle};
    let media = &ctx.media;
    media.preload_textures(&TRIO.map(|h| h.sheet(false)));
    media.preload_textures(&TRIO.map(|h| h.sheet(true)));
    if media.pending() != 0 {
        return false;
    }
    let text = |label: &str, center: f32, y: f32, color: Color| {
        ctx.gfx.text_aligned(
            label,
            center - 100.,
            y,
            200.,
            Align::Center,
            TextStyle::main(color).shadow(BLACK),
        );
    };
    let field = t >= 4.2;
    let (act, local, label) = if t < 1.25 {
        (Act::Walk, t, "军帐   ·   行走")
    } else if t < 2.2 {
        (Act::Walk, t - 1.25, "军帐   ·   背向行走")
    } else if t < 3.24 {
        (Act::Attack, t - 2.2, "军帐   ·   出招")
    } else if t < 4.2 {
        (Act::Hurt, t - 3.24, "军帐   ·   受击")
    } else if t < 5.65 {
        (Act::Walk, t - 4.2, "战场   ·   进军")
    } else if t < 6.65 {
        (Act::Attack, t - 5.65, "战场   ·   攻击")
    } else if t < 7.5 {
        (Act::Hurt, t - 6.65, "战场   ·   受击")
    } else {
        (Act::Skill, (t - 7.5) % 1.35, "战场   ·   武将技")
    };
    let gold = Color::from_hex(0xf3cf8a);
    let ivory = Color::from_hex(0xffefd6);
    ctx.gfx.canvas.begin();
    clear_background(Color::from_hex(0x0d1216));
    for y in 0..180 {
        let value = 1. - ((y as f32 - 90.) / 90.).powi(2);
        let col = if field {
            Color::new(
                0.028 + 0.063 * value,
                0.052 + 0.11 * value,
                0.065 + 0.13 * value,
                1.,
            )
        } else {
            Color::new(
                0.065 + 0.17 * value,
                0.049 + 0.088 * value,
                0.042 + 0.053 * value,
                1.,
            )
        };
        draw_rectangle(0., y as f32 * 2., 640., 2., col);
    }
    for y in [20., 339.] {
        draw_line(23., y, 617., y, 0.6, Color::new(0.76, 0.55, 0.28, 0.7));
        for x in [23., 617.] {
            draw_poly(x, y, 4, 2.8, 0., gold)
        }
    }
    text(label, 320., 32., gold);
    for i in 0..3 {
        let hero = TRIO[i];
        let x = 104. + 201. * i as f32;
        let skill = match hero {
            Hero::Guan => Skill::strategy("crescent").unwrap(),
            Hero::Zhang => Skill::Spear,
            _ if t < 8.85 => Skill::Heal,
            _ => Skill::Rally,
        };
        let is_skill = act == Act::Skill;
        let sub = if is_skill {
            match skill {
                Skill::Sweep => "横扫",
                s if s.is_sundering() => "武圣断岳",
                Skill::Spear => "破阵暴击",
                Skill::Heal => "仁心",
                Skill::Rally => "鼓舞",
                Skill::Spell(_) => unreachable!(),
            }
        } else if field {
            ["仁德亲卫", "青龙刀骑", "燕云铁骑"][i]
        } else {
            ["玄德", "云长", "翼德"][i]
        };
        let size = if is_skill { 98. } else { 116. };
        let step = match act {
            Act::Attack => 14. * pulse(local, 0.13, 0.27, 0.66),
            Act::Hurt => -11. * pulse(local, 0., 0.105, 0.55),
            _ => 0.,
        };
        let offset = match act {
            Act::Skill if i != 0 => 29.,
            Act::Attack => 17.,
            _ => 0.,
        };
        let pos = vec2(x + step - offset, 241.);
        draw_ellipse(
            pos.x,
            242.,
            size * 0.41,
            6.,
            0.,
            Color::new(0., 0., 0., 0.42),
        );
        hero.draw(Frame {
            tex: &media.texture(hero.sheet(field)).unwrap(),
            feet: pos,
            height: size,
            lean: 0.,
            flip: !field,
            field,
            back: (1.25..2.2).contains(&t),
            act,
            time: local,
            tint: WHITE,
        });
        if is_skill {
            let from = pos - vec2(0., 45.);
            let to = if i == 0 { from } else { from + vec2(76., -6.) };
            let unit = [80., 54., 64.][i];
            let mut brush = brush::Brush::new(ctx.gfx.skill_light.as_ref());
            let cast = magic::Cast {
                rank: 0,
                skill,
                from,
                to,
                tile: unit,
                age: local,
                targets: &[magic::Target {
                    pos: to,
                    id: 0,
                    landed: true,
                }],
            };
            cast.foreground(&mut brush, None);
            brush.flush();
        }
        text(["刘  备", "关  羽", "张  飞"][i], x, 271., ivory);
        ctx.gfx.text_aligned(
            sub,
            x - 95.,
            298.,
            190.,
            Align::Center,
            TextStyle::small(gold),
        );
    }
    ctx.gfx.canvas.present(BLACK);
    true
}
