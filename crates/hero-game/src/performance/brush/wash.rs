//! 水墨笔刷。横向坐标沿刃口，纵向坐标沿笔锋。粗细和方向都以战场格为单位。
//! 另用一组材质，效果绘制结束后还原画笔。旧显卡仍可显示普通刃光和火星。
use super::*;

pub const GUAN_PORTRAIT: &str = "portraits/remaster_b/full/001";

pub(crate) struct Wash<'a>(&'a mut Brush);

impl Brush {
    pub(crate) fn paint_ink(&mut self, draw: impl FnOnce(&mut Wash<'_>)) {
        #[cfg(not(test))]
        if self.wash.is_none() {
            return;
        }
        self.flush();
        std::mem::swap(&mut self.material, &mut self.wash);
        self.mesh.texture = self.portrait.clone();
        draw(&mut Wash(self));
        self.flush();
        self.mesh.texture = None;
        std::mem::swap(&mut self.material, &mut self.wash);
    }
}

impl Wash<'_> {
    // 颜色通道携带归一化笔触参数，避免逐个粒子修改 uniform 打断批次。
    fn strip(&mut self, count: usize, tint: Color, point: impl Fn(f32) -> (Vec2, Vec2)) {
        if tint.a < 0.005 {
            return;
        }
        let b = &mut self.0;
        let mut j = b.start(6 * count);
        for i in 0..=count {
            let q = i as f32 / count as f32;
            let (p, v) = point(q);
            for y in [-1., 1.] {
                b.mesh
                    .vertices
                    .push(Vertex::new2((p + v * y).extend(0.), vec2(q, y), tint));
            }
            if i != 0 {
                b.mesh
                    .indices
                    .extend_from_slice(&[j, j + 1, j + 2, j + 2, j + 1, j + 3]);
                j += 2;
            }
        }
    }

    pub fn gaze(&mut self, center: Vec2, size: Vec2, open: f32, burn: f32, a: f32) {
        self.face(center, size, open, burn, a, 0.);
    }

    pub fn champion(
        &mut self,
        center: Vec2,
        size: Vec2,
        open: f32,
        burn: f32,
        a: f32,
        family: u8,
        second: bool,
    ) {
        let style = 1 + family * 2 + u8::from(second);
        self.face(center, size, open, burn, a, style as f32 / 32.);
    }

    fn face(&mut self, center: Vec2, size: Vec2, open: f32, burn: f32, a: f32, style: f32) {
        if self.0.portrait.is_none() {
            return;
        }
        self.strip(1, Color::new(open, burn, style, a), |q| {
            (
                center + Vec2::X * size.x * (q - 0.5),
                Vec2::Y * size.y * 0.5,
            )
        });
    }

    pub fn ribbon(&mut self, t: f32, heat: f32, a: f32, path: impl Fn(f32) -> (Vec2, Vec2)) {
        self.strip(48, Color::new(t.fract(), heat, 1., a.clamp(0., 1.)), path);
    }

    pub fn smoke(&mut self, p: Vec2, dir: Vec2, depth: f32, seed: f32, heat: f32, a: f32) {
        self.strip(
            1,
            Color::new(seed.fract(), heat, 0.5, a.clamp(0., 1.)),
            |q| (p + dir * (2. * q - 1.), dir.perp() * depth),
        );
    }
}
