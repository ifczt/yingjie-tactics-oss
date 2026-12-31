//! Effekseer 1.80.8 draws into dev/effekseer/bake.cpp at build-art time.
//! Keep particle transforms, not screen pixels. The battle supplies the weapon path,
//! facing, tile size and local time. Replays and hit stops never advance a second clock.
mod attack;
mod battle;
mod steel;
pub(crate) use steel::melee_head;
use super::*;
use macroquad::prelude::{vec4, Material, Vec4, Vertex};

pub(crate) const MELEE_WINDUP: f32 = 0.12;

// Frame offsets index the same 20-byte sprite format for battles and camp ceremonies.
fn baked_frame(bytes: &[u8], i: i32) -> &[u8] {
    let word = |i: usize| u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]) as usize;
    let total = word(0);
    if i < 0 || i as usize >= total {
        return &[];
    }
    let base = 2 * (total + 2);
    let offset = |n| base + 20 * word(n);
    &bytes[offset(i as usize + 1)..offset(i as usize + 2)]
}

pub(crate) fn ceremony_frame(line: hero_core::career::Line, frame: i32) -> &'static [u8] {
    use hero_core::career::Line;
    let source: &[u8] = match line {
        Line::Liu => include_bytes!("effekseer/awaken_liu.bin"),
        Line::Guan => include_bytes!("effekseer/awaken_guan.bin"),
        Line::Zhang => include_bytes!("effekseer/awaken_zhang.bin"),
    };
    baked_frame(source, frame)
}

pub(crate) struct Sprite {
    pub layer: u8,
    pub brush: u8,
    pub seed: f32,
    pub age: f32,
    pub offset: Vec2,
    pub x: Vec2,
    pub y: Vec2,
    pub opacity: f32,
    life: f32,
    color: [u8; 4],
}

impl Sprite {
    pub fn decode(p: &[u8], scale: Vec2) -> Self {
        let xy = |i: usize| {
            let short = |j: usize| i16::from_le_bytes([p[j], p[j + 1]]) as f32;
            vec2(short(i), short(i + 2)) * scale
        };
        Self {
            layer: p[0] / 16,
            brush: p[0] % 16,
            seed: p[1] as f32 / 255.,
            life: p[2] as f32 / 255.,
            color: p[3..7].try_into().unwrap(),
            age: p[7] as f32 / 255.,
            offset: xy(8),
            x: xy(12),
            y: xy(16),
            opacity: 1.,
        }
    }
    // The editor uses three reserved swatches. Preserve literal accents and alpha.
    fn palette(&mut self, pal: Palette) {
        let [r, g, b, _] = self.color;
        let rgb = match u32::from_be_bytes([0, r, g, b]) {
            0xffa63d => pal.1,
            0xfff2aa => pal.2,
            0x482843 => pal.0,
            _ => return,
        };
        self.color[..3].copy_from_slice(&rgb.to_be_bytes()[1..]);
    }
    fn rotate(&mut self, axis: Vec2) {
        self.offset = axis.rotate(self.offset);
        self.x = axis.rotate(self.x);
        self.y = axis.rotate(self.y);
    }
    pub fn draw(&self, b: &mut Brush, anchor: Vec2) {
        quad(
            b,
            anchor + self.offset,
            self.x,
            self.y,
            self.color,
            vec4(self.brush as f32, self.seed, self.life, self.opacity),
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Mountain,
    Peerless,
    Scorch,
}

impl Effect {
    // Match by skill alone. Scorch is shared across all casters, including troop sprites.
    fn select(skill: Skill) -> Option<Self> {
        let Skill::Spell(spell) = skill else {
            return None;
        };
        match spell.form {
            Form::Sundering => Some(Self::Mountain),
            Form::Peerless => Some(Self::Peerless),
            Form::Flame if !spell.wide && spell.power == 1 => Some(Self::Scorch),
            _ => None,
        }
    }

    // Zero is the first effective contact. Negative time is the windup.
    fn frame(self, dt: f32) -> &'static [u8] {
        let (bytes, lead): (&[u8], i32) = match self {
            Self::Mountain => (include_bytes!("effekseer/crescent.bin"), 58),
            Self::Peerless => (include_bytes!("effekseer/peerless.bin"), 64),
            Self::Scorch => (include_bytes!("effekseer/scorch.bin"), 36),
        };
        baked_frame(bytes, (dt * 60.).floor() as i32 + lead)
    }

    fn path(self, c: &Cast, trail: Option<Trail>, layer: u8, birth: f32) -> Vec2 {
        let start = trail.map_or(c.from, |p| p.1);
        let release = c.skill.launch();
        let k = ((birth - release) / (c.skill.contact() - release)).clamp(0., 1.);
        match self {
            Self::Mountain => c.blade_point(birth, c.skill.general().unwrap()),
            Self::Peerless => c.moon_point(
                start,
                if layer == 4 { -1. } else { 1. },
                1. - (1. - k).powi(2),
            ),
            Self::Scorch => c.link_point(
                start,
                &Target {
                    id: 7,
                    landed: true,
                    pos: c.to,
                },
                k,
            ),
        }
    }

    fn sprites(self, b: &mut Brush, c: &Cast, ground: bool, trail: Option<Trail>) {
        let dt = c.age - c.skill.contact();
        let flip = if c.to.x < c.from.x { -1. } else { 1. };
        let scale = vec2(flip, 1.) * (c.tile / 4096.);
        let landed = c.targets.iter().any(|h| h.landed);
        // On a miss, the only remaining layer is the caster's windup. Fade it before contact.
        let fade = if landed {
            ease((c.skill.life() - c.age) / 0.12)
        } else {
            if dt >= 0. {
                return;
            }
            ease(-dt / 0.16)
        };
        for p in self.frame(dt).chunks_exact(20) {
            let layer = p[0] / 16;
            if (layer == 0 || layer == 2) != ground {
                continue;
            }
            let anchor = match layer {
                2 => c.from,
                3 => trail.map_or(c.from, |v| v.at(1.)),
                _ if !landed => continue,
                0 | 1 => c.to,
                // Locate the blade at particle birth, even when the weapon has already returned.
                4 | 5 => self.path(c, trail, layer, c.age - p[7] as f32 / 255.),
                _ => continue,
            };
            let mut sprite = Sprite::decode(p, scale);
            sprite.opacity = fade;
            // The sprite simulation has no terrain. Keep the rock's short bounce at ground level.
            if sprite.brush == 2 && sprite.offset.y > 0.43 * c.tile {
                let past = (sprite.offset.y / c.tile - 0.43) * 2.6;
                if past >= 1. {
                    continue;
                }
                sprite.offset.y = (0.43 - 0.06 * (past * PI).sin()) * c.tile;
                sprite.opacity *= 1. - ease(past);
            }
            sprite.draw(b, anchor);
        }
    }
}

fn quad(b: &mut Brush, center: Vec2, x: Vec2, y: Vec2, color: [u8; 4], normal: Vec4) {
    b.quad(
        [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)].map(|(u, v)| Vertex {
            position: (center + x * u + y * v).extend(0.),
            uv: vec2(u, v),
            color,
            normal,
        }),
    );
}

pub(crate) struct Renderer {
    sprites: Material,
    warp: Option<Material>,
}

impl Renderer {
    pub fn new() -> Option<Self> {
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("SHIN_DEV_OLD_FX").is_some() {
            return None;
        }
        let vert = include_str!("effekseer/vertex.glsl");
        Some(Self {
            sprites: shader_pair(vert, include_str!("effekseer/sprites.glsl"))?,
            warp: shader_pair(vert, include_str!("effekseer/warp.glsl")),
        })
    }

    pub(crate) fn batch(&self, b: &mut Brush, draw: impl FnOnce(&mut Brush)) {
        b.with_material(&self.sprites, draw);
    }

    pub fn draw(&self, b: &mut Brush, c: &Cast, ground: bool, trail: Option<Trail>) {
        if c.age <= 0. || c.age >= c.skill.life() {
            return;
        }
        let Some(effect) = Effect::select(c.skill) else {
            self.batch(b, |b| battle::sprites(b, c, ground, trail));
            return;
        };
        let dt = c.age - c.skill.contact();
        // Snapshot once, before the hot foreground and floating combat text.
        if !ground && dt >= 0. && c.targets.iter().any(|h| h.landed) {
            if let Some(warp) = &self.warp {
                let (r, duration, heat) = match effect {
                    Effect::Mountain => (1.86, 0.30, 0.),
                    Effect::Peerless => (2.14, 0.38, 0.),
                    Effect::Scorch => (1.42, 0.66, 1.),
                };
                if dt < duration {
                    let center = c.to - Vec2::Y * (0.32 * heat * c.tile);
                    let span = r * c.tile;
                    b.with_material(warp, |b| {
                        quad(
                            b,
                            center,
                            Vec2::X * span,
                            Vec2::Y * span,
                            [255; 4],
                            vec4(dt / duration, heat, span, -1.),
                        )
                    });
                }
            }
        }
        self.batch(b, |b| effect.sprites(b, c, ground, trail));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effekseer_binding_and_baked_frames() {
        for id in ["crescent", "peerless_dance", "scorch"] {
            let skill = Skill::strategy(id).unwrap();
            let effect = Effect::select(skill).unwrap();
            assert!(effect.frame(-skill.contact()).is_empty());
            assert!(effect
                .frame(skill.life() - skill.contact() + 0.02)
                .is_empty());
            for n in -65..65 {
                let frame = effect.frame((n as f32 + 0.5) / 60.);
                assert_eq!(frame.len() % 20, 0);
                assert!(frame.len() / 20 < 256);
                for p in frame.chunks_exact(20) {
                    assert!(p[0] / 16 <= 5 && p[0] % 16 <= 10 && p[6] > 0);
                    if p[0] / 16 == 1 && matches!(effect, Effect::Mountain) {
                        assert!(n >= 0);
                    }
                }
            }
            let to = vec2(240., 180.);
            let draw = |age, landed: bool, sign: f32| {
                let cast = Cast {
                    age,
                    skill,
                    tile: 64.,
                    rank: 0,
                    from: to - Vec2::X * sign * 128.,
                    to,
                    targets: &[Target {
                        pos: to,
                        id: 3,
                        landed,
                    }],
                };
                let mut b = Brush::new(None);
                for ground in [true, false] {
                    effect.sprites(&mut b, &cast, ground, None);
                    b.flush();
                }
                b.signature
            };
            let at = skill.contact() + 0.23;
            let hit = draw(at, true, 1.);
            assert_ne!(hit, 0);
            assert_ne!(draw(at, true, -1.), hit);
            assert_eq!(draw(at, false, 1.), 0);
            assert_eq!(draw(skill.life(), true, 1.), 0);
            assert_eq!(draw(at, true, 1.), hit);
        }
        for id in ["great_scorch", "hellfire", "fire_dragon"] {
            assert!(Effect::select(Skill::strategy(id).unwrap()).is_none());
        }
    }
}
