//! 整身图集的支撑脚、腰和肩。腰以上保持刚性，让手腕和武器共用同一个转轴。
//! 可见人物与地上的轮廓使用完全相同的几何，只有投影材质不同。
use macroquad::prelude::*;

#[derive(Clone, Copy)]
pub(crate) struct Stance {
    pub angle: f32,
    // 脚底到腰或鞍座的高度，0 表示整张画绕脚底转动。
    pub hip: f32,
    pub shift: Vec2,
}

impl Stance {
    pub fn rigid(angle: f32) -> Self {
        Self {
            angle,
            hip: 0.,
            shift: Vec2::ZERO,
        }
    }

    // rel 相对脚底，单位为原画像素。先镜像再变换，向左和向右的腿都固定在原处。
    pub fn upper(self, rel: Vec2) -> Vec2 {
        let pivot = -Vec2::Y * self.hip;
        pivot + self.shift + Vec2::from_angle(self.angle).rotate(rel - pivot)
    }

    pub fn draw(self, tex: &Texture2D, src: Rect, feet: Vec2, scale: f32, left: bool, tint: Color) {
        let anchor = vec2(if left { 140. } else { 116. }, 188.);
        if self.hip == 0. {
            let at = feet - anchor * scale;
            draw_texture_ex(
                tex,
                at.x,
                at.y,
                tint,
                DrawTextureParams {
                    source: Some(src),
                    dest_size: Some(src.size() * scale),
                    flip_x: left,
                    rotation: self.angle,
                    pivot: Some(feet),
                    ..Default::default()
                },
            );
            return;
        }
        let mut mesh = Mesh {
            vertices: Vec::with_capacity(8),
            indices: vec![0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4, 4, 5, 6, 5, 7, 6],
            texture: Some(tex.weak_clone()),
        };
        let size = tex.size();
        // 踝部以下保持原位。腰与踝之间由同一条接缝连接，避免分层时露出透明线。
        for y in [0., anchor.y - self.hip, anchor.y - 7., src.h] {
            for x in [0., src.w] {
                let rel = vec2(x, y) - anchor;
                let local = if y < anchor.y - 7. {
                    self.upper(rel)
                } else {
                    rel
                };
                let pos = feet + local * scale;
                let uv = (src.point() + vec2(if left { src.w - x } else { x }, y)) / size;
                mesh.vertices.push(Vertex::new2(pos.extend(0.), uv, tint));
            }
        }
        draw_mesh(&mesh);
    }
}
