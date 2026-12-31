//! Effekseer 只记录局部运动。按当前演出时间反查每片金箔与每粒刃光出生时的姿势。
//! 这样跳过、暂停或低帧率都不用在军帐保存额外的粒子状态。
use super::*;
use crate::performance::magic::effekseer::{ceremony_frame, Sprite};

const LEAD: i32 = 68;
const SCALE: Vec2 = Vec2::splat(100. / 4096.);

pub(super) struct Pose {
    pub feet: Vec2,
    pub scale: f32,
    pub edge: f32,
    pub jolt: Vec2,
    pub zoom: f32,
    pub motion: f32,
}
impl Pose {
    pub fn at(line: Line, t: f32, width: f32) -> Self {
        let age = t - IMPACT;
        let power = pulse(age, -0.06, 0.03, 0.39);
        let jolt = vec2((age * 73.).sin(), (age * 94.).sin())
            * power
            * match line {
                Line::Liu => 0.55,
                Line::Guan => 1.65,
                Line::Zhang => 3.2,
            };
        let focus = ease((t - 0.46) / 0.89) - ease((age - 0.02) / 0.78);
        let zoom = 1. + focus * 0.075 + 0.026 * power;
        let here = vec2(width * 0.675 + 7. * power, 238. + focus * 3.) + jolt;
        let scale = (if line == Line::Liu { 1.54 } else { 1.39 })
            * FIGURE_SCALE
            * (1. + focus * 0.04 + power * 0.012);
        let edge = here.y + (21. - 217. * ease((age + 0.14) / 0.32)) * scale;
        Self {
            feet: here,
            scale,
            edge,
            jolt,
            zoom,
            motion: (t - CAST) - age.clamp(0., 0.11),
        }
    }
}

// 主表 60 帧/秒。第 68 帧正对出招顿帧。幕布另用第六层，不随主表重复播放。
fn sample(line: Line, t: f32) -> &'static [u8] {
    ceremony_frame(line, LEAD + ((t - IMPACT) * 60.).floor() as i32)
}

pub(super) fn behind(b: &mut Brush, line: Line, feet: Vec2, t: f32) {
    for p in sample(line, t).chunks_exact(20).filter(|p| p[0] / 16 == 0) {
        Sprite::decode(p, SCALE * FIGURE_SCALE).draw(b, feet);
    }
}

/// 劲风向外抛出的粒子使用出生时的光带位置，之后的重力与自旋由 Effekseer 控制。
fn sweep(line: Line, feet: Vec2, dt: f32) -> Vec2 {
    let offset = match line {
        Line::Liu => {
            let s = ease((dt + 0.17) / 0.58);
            let theta = PI * (1.1 + s * 1.47);
            vec2(theta.cos() * 136., theta.sin() * 23. - s * 137. - 22.)
        }
        Line::Guan => {
            let r = ease((dt + 0.14) / 0.6);
            let angle = -2.63 + 5. * r;
            vec2(143. * angle.cos(), 98. * angle.sin() - 107.)
        }
        Line::Zhang => vec2(28. + 139. * ease((dt + 0.06) / 0.19), -109. + dt * 34.),
    };
    feet + offset * FIGURE_SCALE
}

pub(super) fn front(
    b: &mut Brush,
    line: Line,
    t: f32,
    width: f32,
    tiers: [u8; 2],
    feet: Vec2,
    tip: Vec2,
) {
    let time = IMPACT + ((t - IMPACT) * 60.).floor() / 60.;
    let face = feet - vec2(0., if line == Line::Liu { 151. } else { 143. }) * FIGURE_SCALE;
    for p in sample(line, t).chunks_exact(20) {
        let layer = p[0] / 16;
        if !(1..=5).contains(&layer) {
            continue;
        }
        let mut sprite = Sprite::decode(p, SCALE * FIGURE_SCALE);
        let birth = time - (sprite.age * 60.).round() / 60.;
        let at = match sprite.layer {
            1 => feet,
            2 => {
                let old = Pose::at(line, birth, width);
                vec2(old.feet.x, old.edge)
            }
            3 => tip,
            4 => {
                let old = Pose::at(line, birth, width);
                let tier = tiers[usize::from(old.edge < old.feet.y - 100. * old.scale)];
                old.feet + ceremony::tip(line, tier, old.motion) * old.scale
            }
            5 => sweep(line, Pose::at(line, birth, width).feet, birth - IMPACT),
            _ => unreachable!(),
        };
        let center = at + sprite.offset;
        // 不让前景火星盖住武将的脸、立绘和转职文字。
        sprite.opacity *= 0.12 + 0.88 * ease((center.distance(face) / FIGURE_SCALE - 23.) / 36.);
        sprite.opacity *=
            ease((center.x - width * 0.34) / 65.) * ease((feet.y + 13. - center.y) / 21.);
        sprite.draw(b, at);
    }
}

// 墨锋的位置与 page.glsl 共用归一化曲线。尾尘少量滞后，仍可看到笔锋前端的亮边。
pub(super) fn curtain(b: &mut Brush, line: Line, size: Vec2, phase: f32, back: bool) {
    let close = phase < 1.;
    let reverse = close == back;
    let dir = if back { -1. } else { 1. };
    let clock = phase.fract();
    let frame = (clock * 36.).floor() as i32;
    for p in ceremony_frame(line, frame)
        .chunks_exact(20)
        .filter(|p| p[0] / 16 == 6)
    {
        let mut s = Sprite::decode(p, SCALE);
        let follow = (clock - s.age * 0.15).max(0.);
        let q = ease(if close { follow } else { 1. - follow });
        let y = 0.5 + s.offset.y / 360.;
        let bend = match line {
            Line::Liu => 0.094 * (6.28 * y + 0.42).sin(),
            Line::Guan => 0.84 * (y - 0.5).powi(2) - 0.39 * (y - 0.5) - 0.14,
            Line::Zhang => 0.126 * (11. * y).sin(),
        };
        let u = 2. * q - 0.5 + bend;
        let u = if reverse { 1. - u } else { u };
        let sign = if s.seed < 0.5 { -1. } else { 1. };
        let (anchor, axis) = match line {
            Line::Liu => (vec2(y, 1. - u), -Vec2::Y),
            Line::Guan => (vec2(u, y), Vec2::X),
            Line::Zhang => (vec2(0.5 + 0.5 * sign * u, y), Vec2::X * sign),
        };
        let axis = axis * dir;
        let rotate = |v: Vec2| axis * v.x + axis.perp() * v.y;
        s.x = rotate(s.x);
        s.y = rotate(s.y);
        s.offset = axis * s.offset.x;
        s.opacity *= pulse(clock, 0., 0.46, 1.);
        s.draw(b, anchor * size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effekseer_ceremony_layers_and_replay() {
        let size = vec2(640., 360.);
        for (line, tiers) in [
            (Line::Liu, [1, 2]),
            (Line::Guan, [2, 3]),
            (Line::Zhang, [3, 4]),
        ] {
            assert!(sample(line, 0.).is_empty());
            assert!(sample(line, DONE).is_empty());
            let mut layers = [false; 7];
            let mut b = Brush::new(None);
            for frame in 0..166 {
                let t = IMPACT + (frame as f32 + 0.5 - LEAD as f32) / 60.;
                let bytes = sample(line, t);
                assert_eq!(bytes.len() % 20, 0);
                for p in bytes.chunks_exact(20) {
                    let sprite = Sprite::decode(p, SCALE);
                    assert!(sprite.brush <= 13);
                    layers[sprite.layer as usize] = true;
                }
                let pose = Pose::at(line, t, size.x);
                assert!(pose.scale <= if line == Line::Liu { 1.14 } else { 1.03 });
                let tip = pose.feet + ceremony::tip(line, tiers[1], pose.motion) * pose.scale;
                behind(&mut b, line, pose.feet, t);
                front(&mut b, line, t, size.x, tiers, pose.feet, tip);
                b.flush();
            }
            assert!(layers.into_iter().all(|used| used));
            assert_ne!(b.signature, 0);
            let transition = |back| {
                let mut b = Brush::new(None);
                for phase in [0.45, 1.45] {
                    curtain(&mut b, line, size, phase, back);
                    b.flush();
                }
                b.signature
            };
            let enter = transition(false);
            assert_ne!(enter, 0);
            assert_ne!(enter, transition(true));
            assert_eq!(enter, transition(false));
        }
    }
}
