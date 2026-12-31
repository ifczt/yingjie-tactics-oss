//! 待机专用骨架。始终采样站姿原画，同一次呼吸带动胸肩、头手与刃饰。
//! 动作权重由 dev/poses/breath.js 导出，坐标相对图集脚底 (116,188)。
use super::ease;
use macroquad::prelude::*;

mod rigs;
pub(crate) use rigs::*;

pub(crate) type Rig = &'static [[i16; 5]];
const SIZE: Vec2 = vec2(256., 208.);
const FEET: Vec2 = vec2(116., 188.);

#[derive(Clone, Copy)]
pub(crate) struct Breath {
    chest: f32,
    follow: f32,
}

fn lift(t: f32) -> f32 {
    if t < 0.40 {
        ease(t / 0.40)
    } else {
        ease((0.96 - t) / 0.56)
    }
}

impl Breath {
    // 编号只用于错开相位与周期，不读战斗随机数。换步或收招后从原姿渐入。
    pub fn new(seconds: f32, id: usize) -> Self {
        let period = 3.30 + ((id % 13 * 7 + 6) % 13) as f32 * 0.05;
        let phase = (seconds / period + (id % 89) as f32 * (34. / 89.)).fract();
        let gain = ease(seconds / 0.48) * 0.01;
        Self {
            chest: lift(phase) * gain,
            follow: lift((phase + 0.97).fract()) * gain,
        }
    }

    fn offset(self, [_, _, chest, follow, spread]: [i16; 5]) -> Vec2 {
        vec2(
            spread as f32 * self.chest,
            -(chest as f32 * self.chest + follow as f32 * self.follow),
        )
    }

    // 两套武将骨架的第一点与剑刃、刀头、矛尖共用跟随权重。
    pub fn blade(self, rig: Rig) -> Vec2 {
        self.offset(rig[0])
    }

    pub fn draw(self, rig: Rig, tex: &Texture2D, src: Rect, dest: Rect, flip: bool, tint: Color) {
        let mut mesh = Mesh {
            vertices: Vec::with_capacity(rig.len()),
            indices: Vec::with_capacity((rig.len() / 6 - 1) * 30),
            texture: Some(tex.weak_clone()),
        };
        let size = tex.size();
        let origin = vec2(dest.x + if flip { dest.w } else { 0. }, dest.y);
        let scale = vec2(if flip { -dest.w } else { dest.w }, dest.h) / SIZE;
        for (i, &joint) in rig.iter().enumerate() {
            let p = FEET + vec2(joint[0] as f32, -joint[1] as f32);
            let uv = (src.point() + src.size() * (p / SIZE)) / size;
            let pos = origin + (p + self.offset(joint)) * scale;
            mesh.vertices.push(Vertex::new2(pos.extend(0.), uv, tint));
            if i >= 6 && i % 6 != 0 {
                let n = i as u16;
                mesh.indices.extend([n - 7, n - 6, n, n - 7, n, n - 1]);
            }
        }
        draw_mesh(&mesh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_motion_is_continuous_and_planted_across_wraps() {
        for rig in [FOOT, RIDER, SOLDIER, CAVALRY, DRIVER, CAMP] {
            let mut previous = Breath::new(0., 0);
            let mut max_lift = 0_f32;
            for i in 1..=540 {
                let breath = Breath::new(i as f32 / 60., 0);
                for &joint in rig {
                    let delta = breath.offset(joint);
                    assert!((delta - previous.offset(joint)).length() < 0.05);
                    assert!(delta.x.abs() <= 0.27 && delta.y <= 0.);
                    if joint[1] <= 17 || (rig == DRIVER && joint[0] >= 0) {
                        assert_eq!(delta, Vec2::ZERO);
                    }
                    max_lift = max_lift.max(-delta.y);
                }
                previous = breath;
            }
            assert!((1.9..2.2).contains(&max_lift));
        }
        for i in 1..=20 {
            assert_eq!(Breath::new(0., i).chest, 0.);
        }
        assert!((Breath::new(1.44, 0).chest - Breath::new(1.44, 1).chest).abs() > 0.005);
    }

    #[test]
    fn forged_blades_follow_their_rigid_weapon_regions() {
        for (rig, left, right, low) in [(FOOT, -116, -20, 41), (RIDER, 22, 140, 68)] {
            for t in [0., 0.7, 1.5, 2.9] {
                let breath = Breath::new(t, 2);
                for &p in rig {
                    if (left..=right).contains(&p[0]) && p[1] >= low {
                        assert_eq!(breath.offset(p), breath.blade(rig));
                    }
                }
            }
        }
    }
}
