//! Continuous geometry for the combat effects. All coordinates are screen pixels.
//! Flush before macroquad's index limit, never split a stroke in the middle.
use super::impact::ink;
use macroquad::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Palette(pub u32, pub u32, pub u32);
pub const JADE: Palette = Palette(0x003a38, 0x10edb7, 0xdbfff3);
pub const FLAME: Palette = Palette(0x751112, 0xff5e0c, 0xffeba0);
pub const BLOOD: Palette = Palette(0x4d031a, 0xf42b14, 0xffd068);
pub const GOLD: Palette = Palette(0x9a400b, 0xffb72e, 0xfff6bc);
pub const LEAF: Palette = Palette(0x175435, 0x69ed80, 0xf4ffd0);
pub const TIDE: Palette = Palette(0x102e70, 0x16bdec, 0xccfbff);
pub const EARTH: Palette = Palette(0x392336, 0xc77a37, 0xffda87);
pub const VIOLET: Palette = Palette(0x220f42, 0xa46dff, 0xffcfff);

// Keep framebuffer coverage intact when many translucent trails cross. Ordinary
// alpha blending also attenuates the render target's alpha on the second pass.
mod wash;
pub use wash::GUAN_PORTRAIT;

pub fn light_material() -> Option<Material> {
    let fragment = r#"#version 100
        varying lowp vec4 pigment;
        varying mediump vec2 uv;
        uniform sampler2D Texture;
        // 预乘透明度保持原有笔触。发光四边形分开计算光能和覆盖率，
        // 让高速细屑有明亮的内芯和柔和的衰减边缘，不会被彼此的透明外框盖住。
        void main(){
            if (uv.x < 1.0) {
                lowp vec4 c = pigment * texture2D(Texture,uv);
                gl_FragColor = vec4(c.rgb * c.a, c.a);
                return;
            }
            mediump float kind = floor(uv.x / 3.0 + 0.5);
            mediump vec2 q = vec2(uv.x-3.0*kind,uv.y);
            mediump float r = dot(q,q);
            mediump float edge = max(0.0,1.0-r);
            mediump float core = exp2(-24.0*r);
            mediump float haze = edge*edge*exp2(-3.8*r);
            mediump float light = core*0.97+haze*0.31;
            mediump float white = core*core*0.65;
            if (kind>1.5 && kind<2.5) {
                light = haze;
                white = 0.0;
            }
            if (kind>2.5 && kind<3.5) {
                mediump float fold = sin(11.0*q.x+5.0*sin(4.3*q.y)+1.9*cos(6.0*q.x-9.0*q.y));
                mediump float silk = sin(19.0*q.y+fold+sin(5.4*q.x));
                light = haze*(0.51+0.22*fold+0.14*silk+0.13*sin(24.0*q.x+4.0*silk));
                white = 0.0;
            }
            // 烟尘以有色覆盖率吸收背光，不能像发光粒子一样累加成白雾。
            if (kind>4.5) {
                mediump float clouds=sin(5.1*q.x+sin(8.2*q.y))+cos(6.2*q.y+sin(7.1*q.x));
                mediump float density=edge*edge*(0.7+0.14*clouds)*pigment.a;
                gl_FragColor=vec4(pigment.rgb*density,density);
                return;
            }
            if (kind>3.5) {
                mediump vec2 crosslight=exp2(-abs(q)*56.0);
                light = 0.31*haze+edge*edge*(crosslight.x+crosslight.y);
                white = core*0.91;
            }
            lowp vec3 emission = mix(pigment.rgb,vec3(1.0),white);
            gl_FragColor = vec4(emission*light*pigment.a,light*pigment.a*0.14);
        }"#;
    effect_material(fragment)
}

pub(crate) fn wash_material() -> Option<Material> {
    effect_material(include_str!("brush/wash.glsl"))
}

pub(crate) fn effect_material(fragment: &str) -> Option<Material> {
    let vertex = r#"#version 100
        attribute vec3 position;
        attribute vec2 texcoord;
        attribute vec4 color0;
        uniform mat4 Model;
        uniform mat4 Projection;
        varying lowp vec4 pigment;
        varying mediump vec2 uv;
        void main(){
            gl_Position = Projection * Model * vec4(position,1.0);
            pigment = color0 / 255.0;
            uv = texcoord;
        }"#;
    shader_pair(vertex, fragment)
}

pub(super) fn shader_pair(vertex: &str, fragment: &str) -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
    let blend = BlendState::new(
        Equation::Add,
        BlendFactor::One,
        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
    );
    let alpha = BlendState::new(
        Equation::Add,
        BlendFactor::One,
        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
    );
    load_material(
        ShaderSource::Glsl { vertex, fragment },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(blend),
                alpha_blend: Some(alpha),
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .map_err(|e| {
        macroquad::logging::warn!("技能光效切换到兼容模式 {e:?}");
    })
    .ok()
}
pub const EMBLEMS: &str = "heroes/general_emblems";
pub const LETTER: &str = "heroes/persuasion";
pub const FIELD_SEALS: &str = "heroes/field_seals";
pub struct Brush {
    pub beast_sheet: Option<(Texture2D, usize)>,
    pub seals: Option<Texture2D>,
    pub letter: Option<Texture2D>,
    pub emblems: Option<Texture2D>,
    pub wash: Option<Material>,
    pub portrait: Option<Texture2D>,
    material: Option<Material>,
    #[cfg(test)]
    pub signature: u64,
    mesh: Mesh,
}
impl Brush {
    pub fn new(light: Option<&Material>) -> Self {
        Self {
            beast_sheet: None,
            material: light.cloned(),
            emblems: None,
            wash: None,
            portrait: None,
            letter: None,
            seals: None,
            #[cfg(test)]
            signature: 0,
            mesh: Mesh {
                vertices: Vec::with_capacity(1860),
                indices: Vec::with_capacity(4992),
                texture: None,
            },
        }
    }
    /// 直接采样招式时钟，暂停、快进和回放不积累帧差。各格带透明边。
    pub fn beast(
        &mut self,
        center: Vec2,
        size: Vec2,
        phase: f32,
        angle: f32,
        flip_x: bool,
        alpha: f32,
    ) {
        if self.beast_sheet.is_none() || alpha < 0.004 {
            return;
        }
        self.flush();
        let (texture, cols) = self.beast_sheet.as_ref().unwrap();
        let cols = *cols;
        let i = (phase.clamp(0., 1.) * (cols * cols - 1) as f32).round() as usize;
        let w = texture.width() / cols as f32;
        let h = texture.height() / cols as f32;
        let pos = center - size * 0.5;
        draw_texture_ex(
            texture,
            pos.x,
            pos.y,
            Color::new(1., 1., 1., alpha.min(1.)),
            DrawTextureParams {
                source: Some(Rect::new(
                    (i % cols) as f32 * w,
                    (i / cols) as f32 * h,
                    w,
                    h,
                )),
                dest_size: Some(size),
                rotation: angle,
                flip_x,
                pivot: Some(center),
                ..Default::default()
            },
        );
    }
    /// 切换到纹样图集前先提交背景粒子。缺少高清资源时保留矢量造型。
    pub fn emblem(
        &mut self,
        cell: usize,
        at: Vec2,
        extent: f32,
        angle: f32,
        flip_y: bool,
        alpha: f32,
    ) -> bool {
        if self.emblems.is_none() {
            return false;
        }
        if alpha < 0.005 {
            return true;
        }
        self.flush();
        let tex = self.emblems.as_ref().unwrap();
        let w = tex.width() / 3.;
        let guard = if cell == 1 { 6. } else { 2. };
        let pos = at - Vec2::splat(extent * 0.5);
        draw_texture_ex(
            tex,
            pos.x,
            pos.y,
            Color::new(1., 1., 1., alpha.clamp(0., 1.)),
            DrawTextureParams {
                source: Some(Rect::new(
                    cell as f32 * w + guard,
                    0.,
                    w - 2. * guard,
                    tex.height(),
                )),
                dest_size: Some(Vec2::splat(extent)),
                rotation: angle,
                flip_y,
                pivot: Some(at),
                ..Default::default()
            },
        );
        true
    }
    // 8 × 8，前两组为名将主纹，后两组为五行、军需和计谋。留出透明采样边。
    pub fn seal(&mut self, index: usize, at: Vec2, size: f32, angle: f32, alpha: f32) {
        self.directed_seal(index, at, size, angle, false, alpha);
    }
    pub fn directed_seal(
        &mut self,
        index: usize,
        at: Vec2,
        size: f32,
        angle: f32,
        flip_x: bool,
        alpha: f32,
    ) {
        if alpha < 0.006 || size <= 0. || self.seals.is_none() {
            return;
        }
        self.flush();
        let tex = self.seals.as_ref().unwrap();
        let w = tex.width() / 8.;
        let crop = Rect::new(
            (index % 8) as f32 * w + 1.,
            (index / 8) as f32 * w + 1.,
            w - 2.,
            w - 2.,
        );
        draw_texture_ex(
            tex,
            at.x - size / 2.,
            at.y - size / 2.,
            Color::new(1., 1., 1., alpha.clamp(0., 1.)),
            DrawTextureParams {
                source: Some(crop),
                dest_size: Some(Vec2::splat(size)),
                rotation: angle,
                flip_x,
                pivot: Some(at),
                ..Default::default()
            },
        );
    }
    pub fn flush(&mut self) {
        if !self.mesh.indices.is_empty() {
            #[cfg(not(test))]
            {
                if let Some(m) = &self.material {
                    gl_use_material(m);
                }
                draw_mesh(&self.mesh);
                if self.material.is_some() {
                    gl_use_default_material();
                }
            }
            #[cfg(test)]
            {
                assert!(self.material.is_none());
                assert!(self.mesh.indices.len() < 5000);
                assert!(self
                    .mesh
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < self.mesh.vertices.len()));
                for v in &self.mesh.vertices {
                    assert!(v.position.is_finite() && v.uv.is_finite());
                    self.signature = self.signature.rotate_left(7)
                        ^ (v.position.x.to_bits() as u64) << 32
                        ^ (v.position.y.to_bits() as u64)
                        ^ (u32::from_be_bytes(v.color) as u64);
                }
            }
            self.mesh.indices.clear();
            self.mesh.vertices.clear();
        }
    }
    pub(super) fn with_material(&mut self, material: &Material, paint: impl FnOnce(&mut Self)) {
        self.flush();
        let previous = self.material.replace(material.clone());
        paint(self);
        self.flush();
        self.material = previous;
    }

    pub(super) fn quad(&mut self, vertices: [Vertex; 4]) {
        let i = self.start(6);
        self.mesh.vertices.extend(vertices);
        self.mesh
            .indices
            .extend_from_slice(&[i, i + 1, i + 2, i + 2, i + 1, i + 3]);
    }

    fn start(&mut self, indices: usize) -> u16 {
        debug_assert!(indices < 4992);
        if self.mesh.indices.len() + indices >= 4992 {
            self.flush();
        }
        self.mesh.vertices.len() as u16
    }
    fn vertex(&mut self, p: Vec2, color: u32, opacity: f32) {
        self.mesh
            .vertices
            .push(Vertex::new2(p.extend(0.), Vec2::ZERO, ink(color, opacity)));
    }
    // 着色粒子共用当前画笔批次。纹理坐标编码形状，方向和长短由速度决定。
    fn luminous(&mut self, kind: f32, p: Vec2, x: Vec2, y: Vec2, col: u32, alpha: f32) {
        if alpha < 0.005 {
            return;
        }
        #[cfg(not(test))]
        if self.material.is_none() {
            if kind == 1. {
                self.ray(p - x * 0.5, p + x * 0.5, y.length() * 0.35, col, alpha);
            } else {
                self.glow(p, x.length(), y.length(), col, alpha * 0.55);
            }
            return;
        }
        let i = self.start(6);
        for (s, t) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let pos = p + x * s + y * t;
            self.mesh.vertices.push(Vertex::new2(
                pos.extend(0.),
                vec2(kind * 3. + s, t),
                ink(col, alpha),
            ));
        }
        self.mesh
            .indices
            .extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    pub fn spark(&mut self, at: Vec2, trail: Vec2, r: f32, col: u32, a: f32) {
        let d = trail.try_normalize().unwrap_or(Vec2::X);
        let width = (3.6 * r).max(0.88);
        self.luminous(
            1.,
            at - trail * 0.22,
            d * (width + trail.length()),
            d.perp() * width,
            col,
            a,
        );
    }
    pub fn bloom(&mut self, at: Vec2, w: f32, h: f32, col: u32, a: f32) {
        self.luminous(2., at, Vec2::X * w, Vec2::Y * h, col, a);
    }
    pub fn mist(&mut self, at: Vec2, axis: Vec2, aspect: f32, col: u32, a: f32) {
        self.luminous(3., at, axis, axis.perp() * aspect, col, a);
    }
    pub fn vapour(&mut self, at: Vec2, axis: Vec2, aspect: f32, col: u32, a: f32) {
        self.luminous(5., at, axis, axis.perp() * aspect, col, a);
    }
    pub fn glint(&mut self, at: Vec2, axis: Vec2, col: u32, a: f32) {
        self.luminous(4., at, axis, axis.perp() * 0.73, col, a);
    }
    // Transparent edge / coloured heart. The width tapers at both ends.
    pub fn stroke(&mut self, n: usize, path: impl Fn(f32) -> Vec2, w: f32, col: u32, a: f32) {
        if a < 0.005 || w < 0.02 {
            return;
        }
        let mut at = self.start(n * 12);
        let mut p = path(0.);
        let mut prev = p;
        for i in 0..=n {
            let u = i as f32 / n as f32;
            let next = if i < n {
                path((i + 1) as f32 / n as f32)
            } else {
                p
            };
            let normal =
                (next - prev).normalize_or_zero().perp() * w * (PI * u).sin().max(0.).sqrt();
            self.vertex(p - normal, col, 0.);
            self.vertex(p, col, a);
            self.vertex(p + normal, col, 0.);
            if i > 0 {
                self.mesh.indices.extend_from_slice(&[
                    at,
                    at + 1,
                    at + 3,
                    at + 3,
                    at + 1,
                    at + 4,
                    at + 1,
                    at + 2,
                    at + 4,
                    at + 4,
                    at + 2,
                    at + 5,
                ]);
                at += 3;
            }
            prev = p;
            p = next;
        }
    }
    pub fn ray(&mut self, p: Vec2, q: Vec2, w: f32, c: u32, a: f32) {
        self.stroke(2, |s| p.lerp(q, s), w, c, a);
    }
    pub fn fire(&mut self, n: usize, path: impl Fn(f32) -> Vec2, w: f32, c: Palette, a: f32) {
        self.stroke(n, &path, w * 1.64, c.0, a * 0.53);
        self.stroke(n, &path, w * 1.21, c.1, a);
        self.stroke(n, &path, w * 0.56, c.2, a);
        self.stroke(n, path, w * 0.105, 0xfffff2, a);
    }
    pub fn glow(&mut self, p: Vec2, w: f32, h: f32, color: u32, a: f32) {
        if a < 0.005 || w < 0.01 || h < 0.01 {
            return;
        }
        let count = if w.max(h) < 7. { 9 } else { 26 };
        let start = self.start(3 * count);
        self.vertex(p, color, a);
        for i in 0..=count {
            self.vertex(
                p + Vec2::from_angle(TAU * i as f32 / count as f32) * vec2(w, h),
                color,
                0.,
            );
            let j = start + i as u16;
            if i > 0 {
                self.mesh.indices.extend_from_slice(&[start, j, j + 1]);
            }
        }
    }
    pub fn star(&mut self, p: Vec2, r: f32, c: Palette, a: f32, angle: f32) {
        if a < 0.005 {
            return;
        }
        self.glow(p, r, r, c.1, a * 0.72);
        let axis = Vec2::from_angle(angle) * r;
        for d in [axis, axis.perp() * 0.69] {
            self.ray(p - d, p + d, r * 0.13, c.2, a);
            self.ray(p - d * 0.7, p + d * 0.7, r * 0.044, 0xffffff, a);
        }
        self.glow(p, r * 0.21, r * 0.21, 0xfffff0, a);
    }
    pub fn gem(&mut self, points: [Vec2; 4], c: Palette, a: f32) {
        self.facet(points, [c.2, c.1, c.0, c.1], [a; 4]);
    }
    pub fn facet(&mut self, points: [Vec2; 4], colors: [u32; 4], opacity: [f32; 4]) {
        let i = self.start(6);
        for j in 0..4 {
            self.vertex(points[j], colors[j], opacity[j]);
        }
        self.mesh
            .indices
            .extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    pub fn ring(&mut self, p: Vec2, r: f32, aspect: f32, c: Palette, a: f32, angle: f32) {
        if a < 0.005 || r < 0.1 {
            return;
        }
        let ellipse = |t: f32| p + Vec2::from_angle(t) * r * vec2(1., aspect);
        for i in 0..3 {
            let base = angle + i as f32 * TAU / 3.;
            let arc = |s: f32| ellipse(base + 2.26 * s);
            self.stroke(18, arc, 0.088 * r, c.1, 0.72 * a);
            self.stroke(18, arc, 0.028 * r, c.2, a);
            self.stroke(15, |u| p + (arc(u) - p) * 1.08, 0.015 * r, c.2, a * 0.7);
        }
    }
}
