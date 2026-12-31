//! 战场光照。每帧只收集一次灯光，地面、人物材质和投影使用同一份屏幕坐标。
//! 舞台和纹理不必另建全屏缓冲。菜单、军徽、兵力条在还原默认材质后绘制。
use hero_core::battle::Weather;
use macroquad::prelude::*;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Sky {
    pub time: f32,
    cover: f32,
}

impl Sky {
    fn cover(weather: Weather) -> f32 {
        match weather {
            Weather::Clear => 0.,
            Weather::Cloudy => 0.52,
            Weather::Rain => 1.,
        }
    }

    pub fn new(weather: Weather) -> Self {
        Self {
            time: 0.,
            cover: Self::cover(weather),
        }
    }

    pub fn advance(&mut self, weather: Weather, dt: f32) {
        self.time += dt;
        self.cover += (Self::cover(weather) - self.cover) * (1. - (-3.4 * dt).exp());
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Lamp {
    pub pos: Vec2,
    /// 光心距地面的投影高度，和半径一样用画布像素表示。
    pub height: f32,
    pub radius: f32,
    pub power: f32,
    pub rgb: u32,
}

impl Lamp {
    pub fn ground_point(self) -> Vec2 {
        self.pos + Vec2::Y * self.height
    }

    // 和 surface.frag 的人物受光保持一致。光心有宽度，边缘亮度和斜率都趋于零。
    pub(super) fn exposure(self, foot: Vec2, height: f32) -> f32 {
        // 与着色器相同，战场纵深与离地高度各占一轴。前排头顶和后排脚下可能重叠。
        let plane = (self.ground_point() - foot) * vec2(1., 1.42);
        let x = (plane.length_squared() + (self.height - height).powi(2)) / self.radius.powi(2);
        let edge = (1. - x * x).max(0.);
        self.power * edge * edge / (1. + 4. * x)
    }
}

// 四盏灯共用八个 vec4，给 WebGL 片元着色器留出足够的 uniform 空间。
const SLOTS: [(&str, &str); 4] = [("L0", "C0"), ("L1", "C1"), ("L2", "C2"), ("L3", "C3")];

struct Projection {
    axis: Vec2,
    density: f32,
    softness: f32,
}

pub(crate) struct Field {
    sky: Sky,
    origin: Vec2,
    tile: f32,
    view: Rect,
    lamps: [(f32, Lamp); SLOTS.len()],
}

impl Field {
    pub fn new(sky: Sky, origin: Vec2, tile: f32, view: Rect) -> Self {
        let dark = Lamp {
            pos: Vec2::ZERO,
            height: 0.,
            radius: 1.,
            power: 0.,
            rgb: 0,
        };
        Self {
            sky,
            origin,
            tile,
            view,
            lamps: [(0., dark); SLOTS.len()],
        }
    }

    pub fn add(&mut self, lamp: Lamp) {
        self.insert(lamp, lamp.power);
    }

    // 火光本身可以明灭，选灯顺序必须稳定，避免远处火堆每隔几帧争夺最后一个灯位。
    pub fn add_fire(&mut self, lamp: Lamp) {
        let delta = (lamp.pos - self.view.point()) / self.view.size() - 0.5;
        self.insert(lamp, 0.18 / (1. + delta.length_squared()));
    }

    fn insert(&mut self, lamp: Lamp, priority: f32) {
        if lamp.power <= 0.004 || lamp.radius <= 0. {
            return;
        }
        let lo = self.view.point();
        let hi = lo + self.view.size();
        let distance = |p: Vec2| p.distance_squared(p.clamp(lo, hi));
        let x = distance(lamp.pos).min(distance(lamp.ground_point())) / lamp.radius.powi(2);
        if x >= 1. {
            return;
        }
        let mut entry = (priority * (1. - x).powi(2), lamp);
        for slot in &mut self.lamps {
            if entry.0 > slot.0 {
                std::mem::swap(slot, &mut entry);
            }
        }
    }

    /// 相机原点换算为格坐标，云影跟随战场，移屏或震动时不粘在窗口上。
    pub fn prepare(&self, material: &Material) {
        material.set_uniform(
            "World",
            vec4(self.origin.x, self.origin.y, 1. / self.tile, self.sky.time),
        );
        material.set_uniform("Cover", self.sky.cover);
        material.set_uniform("Sprite", Vec3::ZERO);
        for ((point, rgb), (_, l)) in SLOTS.into_iter().zip(self.lamps) {
            let c = Color::from_hex(l.rgb);
            material.set_uniform(point, vec4(l.pos.x, l.pos.y, 1. / l.radius, l.power));
            material.set_uniform(rgb, vec4(c.r, c.g, c.b, l.height / l.radius));
        }
    }

    fn projections(&self, foot: Vec2, lift: f32) -> [Projection; 2] {
        let height = self.tile * (0.46 + lift);
        let mut energy = 0.;
        let mut away = Vec2::ZERO;
        for (_, lamp) in self.lamps {
            let e = lamp.exposure(foot, height);
            energy += e;
            let delta = (foot - lamp.ground_point()) / self.tile;
            let height = lamp.height / self.tile;
            away += e * delta / (0.065 + height * height + delta.length_squared()).sqrt();
        }
        // 和地表材质取同一片云的透光率，晴天经过云影时日影也变轻。
        let wind = (foot - self.origin) / self.tile - vec2(0.27, 0.087) * self.sky.time;
        let cloud = (wind.dot(vec2(0.42, -0.28)) + 0.72 * (wind.y * 0.71).sin()).sin()
            + 0.58 * wind.dot(vec2(0.91, 0.57)).sin();
        let sun = (1. - self.sky.cover * 0.85) * (1. - 0.60 * super::ease((cloud + 0.72) / 2.1));
        // 近乎正上方的点光只填亮日影。左右两束相抵时，第二道影子自然消退。
        let side = away.length().min(1.);
        // 有限宽的光源穿过脚底时，影子先收短再向另一边展开。
        let axis = away
            / (away.length_squared() + 0.075 * energy * energy)
                .sqrt()
                .max(0.001);
        [
            Projection {
                axis: vec2(0.61, 0.36) * (0.75 + 0.25 * sun),
                density: 0.36 * sun / (1. + energy),
                softness: 0.88 + 0.81 * (1. - sun),
            },
            Projection {
                axis: vec2(axis.x * 0.83, axis.y * 0.48 + 0.23 * axis.x.abs())
                    * (0.56 + 0.55 * side),
                density: 0.42 * side,
                softness: 1.46 - 0.52 * side,
            },
        ]
    }

    /// 从当前图集格的透明轮廓向地面投影，离地越高，半影越宽、颜色越淡。
    pub fn shadow(
        &self,
        material: &Material,
        tex: &Texture2D,
        src: Rect,
        feet: Vec2,
        scale: f32,
        flip: bool,
        lift: f32,
        alpha: f32,
        stance: super::stance::Stance,
    ) {
        set_bounds(material, tex, src);
        for Projection {
            axis,
            density,
            softness,
        } in self.projections(feet, lift)
        {
            let opacity = density * alpha * (1. - 1.7 * lift) * (axis.y.abs() * 6.).min(1.);
            if opacity < 0.012 {
                continue;
            }
            let unit = softness / tex.size();
            material.set_uniform(
                "Soft",
                vec4(unit.x, unit.y, lift * self.tile, 1. / self.tile),
            );
            material.set_uniform("Plane", vec4(feet.x, feet.y, axis.x, axis.y));
            stance.draw(
                tex,
                src,
                feet,
                scale,
                flip,
                Color::new(0.047, 0.063, 0.106, opacity),
            );
        }
    }
}

fn set_bounds(material: &Material, tex: &Texture2D, src: Rect) {
    let lo = (src.point() + 0.5) / tex.size();
    let hi = (src.point() + src.size() - 0.5) / tex.size();
    material.set_uniform("Bounds", vec4(lo.x, lo.y, hi.x, hi.y));
}

pub(crate) fn sprite(material: &Material, tex: &Texture2D, src: Rect, flip: bool, ground_y: f32) {
    set_bounds(material, tex, src);
    let step = vec2(if flip { -1. } else { 1. }, 1.) / tex.size();
    material.set_uniform("Sprite", step.extend(ground_y));
    gl_use_material(material);
}

fn compile(
    vertex: &'static str,
    fragment: &'static str,
    uniforms: Vec<UniformDesc>,
) -> Option<Material> {
    use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Equation};
    let blend = BlendState::new(
        Equation::Add,
        BlendFactor::One,
        BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
    );
    load_material(
        ShaderSource::Glsl { vertex, fragment },
        MaterialParams {
            pipeline_params: PipelineParams {
                color_blend: Some(blend),
                alpha_blend: Some(blend),
                ..Default::default()
            },
            uniforms,
            ..Default::default()
        },
    )
    .map_err(|e| {
        macroquad::logging::warn!("战场光影材质切换到兼容模式 {e:?}");
    })
    .ok()
}

pub(crate) fn surface() -> Option<Material> {
    let mut uniforms = vec![
        UniformDesc::new("World", UniformType::Float4),
        UniformDesc::new("Cover", UniformType::Float1),
        UniformDesc::new("Sprite", UniformType::Float3),
        UniformDesc::new("Bounds", UniformType::Float4),
    ];
    for (point, rgb) in SLOTS {
        uniforms.push(UniformDesc::new(point, UniformType::Float4));
        uniforms.push(UniformDesc::new(rgb, UniformType::Float4));
    }
    compile(
        include_str!("lighting/surface.vert"),
        include_str!("lighting/surface.frag"),
        uniforms,
    )
}

/// 接触暗部与扬尘共用一张静态衰减遮罩。即使自定义材质不可用也有脚底软影。
pub(crate) fn contact_mask() -> Texture2D {
    const N: u16 = 64;
    let mut image = Image::gen_image_color(N, N, WHITE);
    for y in 0..N {
        for x in 0..N {
            let d = (vec2(x as f32, y as f32) + 0.5) * (2. / N as f32) - 1.;
            let a = (1. - d.length_squared()).max(0.).powi(2);
            image.set_pixel(x as u32, y as u32, Color::new(1., 1., 1., a));
        }
    }
    let tex = Texture2D::from_image(&image);
    tex.set_filter(FilterMode::Linear);
    tex
}

pub(crate) fn shadow() -> Option<Material> {
    compile(
        include_str!("lighting/shadow.vert"),
        include_str!("lighting/shadow.frag"),
        ["Plane", "Soft", "Bounds"]
            .map(|key| UniformDesc::new(key, UniformType::Float4))
            .to_vec(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lamp_edges_fade_and_flames_keep_stable_slots() {
        let sky = Sky::new(Weather::Clear);
        let view = Rect::new(0., 0., 320., 180.);
        let lamp = Lamp {
            pos: vec2(160., 90.),
            height: 16.,
            radius: 64.,
            power: 1.,
            rgb: 0xffaa44,
        };
        let foot = lamp.ground_point();
        let at = |x| lamp.exposure(foot + Vec2::X * lamp.radius * x, lamp.height);
        assert_eq!(at(0.), 1.);
        assert!(at(0.25) > at(0.5) && at(0.5) > at(0.75));
        assert!(at(0.999) < 0.00001);
        assert_eq!(at(1.), 0.);
        assert_eq!(at(2.), 0.);
        let mut field = Field::new(sky, Vec2::ZERO, 32., view);
        field.add(Lamp {
            pos: vec2(450., 80.),
            power: 3.,
            ..lamp
        });
        field.add(lamp);
        for i in 0..5 {
            field.add_fire(Lamp {
                pos: lamp.pos - Vec2::X * (i as f32 * 30.),
                power: 0.34 + i as f32 * 0.028,
                ..lamp
            });
        }
        assert_eq!(field.lamps.map(|(_, l)| l.pos.x), [160., 160., 130., 100.]);
        // 相同屏幕像素上的后排地面，受光弱于光源正下方，也弱于前排的甲片。
        assert!(lamp.exposure(lamp.pos, 0.) < lamp.exposure(foot, 0.));
        assert!(lamp.exposure(foot, 0.) < at(0.));
        let mut shadow = Field::new(sky, Vec2::ZERO, 32., view);
        shadow.add(lamp);
        assert_eq!(shadow.projections(foot, 0.)[1].density, 0.);
        assert!(shadow.projections(foot - Vec2::X * 13., 0.)[1].axis.x < 0.);
    }

    #[test]
    fn light_budget_and_shadows_follow_the_battle_clock() {
        let mut sky = Sky::new(Weather::Clear);
        sky.advance(Weather::Rain, 0.);
        assert_eq!((sky.cover, sky.time), (0., 0.));
        sky.advance(Weather::Rain, 0.2);
        assert!(sky.cover > 0. && sky.cover < 1.);
        let foot = vec2(40., 64.);
        let tile = 32.;
        let mut field = Field::new(sky, Vec2::ZERO, tile, Rect::new(0., 0., 320., 180.));
        let sun = field.projections(foot, 0.);
        let light = Lamp {
            pos: foot - vec2(0.75, 0.46) * tile,
            height: 0.46 * tile,
            radius: 2. * tile,
            power: 1.,
            rgb: 0xffddaa,
        };
        field.add(light);
        let lit = field.projections(foot, 0.);
        assert!(lit[0].density < sun[0].density && lit[1].axis.x > 0. && lit[1].density > 0.);
        assert_eq!(
            field.projections(foot + Vec2::X * tile * 4., 0.)[1].density,
            0.
        );
        field.add(Lamp {
            pos: light.pos + Vec2::X * 1.5 * tile,
            ..light
        });
        assert!(field.projections(foot, 0.)[1].density < 0.001);
        for power in [0.22, 0.14, 0.56, 0.25] {
            field.add(Lamp { power, ..light });
        }
        assert_eq!(field.lamps.map(|(_, l)| l.power), [1., 1., 0.56, 0.25]);
    }
}
