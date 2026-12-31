//! 将已发生的战场事件转换为光源。挥动、弹道和命中分开，未命中不会照亮目标。
use super::*;
use crate::performance::{
    ease,
    edge::{Edge, Stroke},
    lighting::{Field, Lamp},
    pulse, Reaction, Swing, CONTACT, SHOT_RELEASE,
};

impl BattleScreen {
    pub(super) fn edge(&self, ctx: &Ctx, i: usize, swing: Swing) -> Edge {
        let v = &self.scene.views[i];
        let art = self.field_art(i, &ctx.models);
        let stroke = match art.sprite {
            "long_infantry" => Stroke::Pike,
            "light_cavalry" | "heavy_cavalry" | "guard_cavalry" if art.officer.is_some() => {
                Stroke::Lance
            }
            "heavy_cavalry" | "chariot" => Stroke::MountedThrust,
            "light_cavalry" | "guard_cavalry" => Stroke::MountedCut,
            _ => Stroke::Cut,
        };
        Edge::new(
            swing,
            self.camera.map_to_screen(v.pos + vec2(0.5, 0.5)),
            self.camera.map_to_screen(swing.target),
            self.tile(),
            stroke,
        )
    }

    // 离弦后锁住发射位置。弓臂后坐时不再拉动箭尾、轨迹和照明。
    pub(super) fn swing_origin(&self, ctx: &Ctx, i: usize, swing: Swing) -> (Vec2, Option<Vec2>) {
        let v = &self.scene.views[i];
        let centre = v.pos + Vec2::splat(0.5);
        if !swing.weapon.projectile() {
            return (
                self.camera
                    .map_to_screen(centre + v.offset - Vec2::Y * 0.04),
                None,
            );
        }
        let dir = (swing.target - centre).normalize_or_zero();
        let origin = centre + swing.weapon.step(dir, SHOT_RELEASE);
        let art = self.field_art(i, &ctx.models);
        let launch = if art.troop() {
            troops::shot_offset(art.troop_sprite(), v, art.tier > 1, self.faces_left(v))
                .map(|at| self.camera.map_to_screen(origin + Vec2::Y * 0.5 + at) - Vec2::Y)
        } else if art.officer.is_some() && art.sprite == "archer" {
            let grip = vec2(if self.faces_left(v) { -0.395 } else { 0.395 }, -0.11);
            Some(self.camera.map_to_screen(origin + grip))
        } else {
            None
        };
        (self.camera.map_to_screen(origin - Vec2::Y * 0.04), launch)
    }

    pub(super) fn contact_point(&self, v: &anim::UnitView, hit: Reaction) -> Vec2 {
        // 火星从破甲处飞离，受击者退步后不能再把整片火星带走。
        let at = if hit.special {
            vec2(0.5, 0.465) + v.offset * 0.44
        } else {
            vec2(0.5, hit.weapon.contact_y())
        };
        self.camera.map_to_screen(v.pos + at)
    }

    pub(super) fn prepare_lights(&self, ctx: &Ctx) -> Field {
        let tile = self.tile();
        let mut lights = Field::new(
            self.scene.sky,
            self.camera.to_screen(Vec2::ZERO),
            tile,
            self.camera.viewport,
        );
        for e in &self.scene.techniques {
            if let Some(lamp) = e.skill.lamp(
                self.camera.map_to_screen(e.from),
                self.camera.map_to_screen(e.to),
                tile,
                e.age,
                e.recipients.iter().any(|&(_, ok)| ok),
            ) {
                lights.add(match self.trio_art(e.caster, e.skill) {
                    Some(art) => art.light(lamp),
                    None => lamp,
                });
            }
        }
        if let Some(fx) = self.scene.cleave {
            let end = cleave::arrival(fx.from.distance(fx.end));
            let travel =
                ((fx.age - cleave::RELEASE) / (end - cleave::RELEASE).max(0.001)).clamp(0., 1.);
            lights.add(Lamp {
                pos: self.camera.map_to_screen(fx.from.lerp(fx.end, travel)),
                height: tile * 0.48,
                radius: 1.8 * tile,
                power: 0.86 * pulse(fx.age, cleave::RELEASE - 0.14, cleave::RELEASE, end + 0.29),
                rgb: 0xff652b,
            });
        }
        // 范围攻击的副目标只在波前真正抵达后补光，不重复触发主光和顿帧。
        for h in self
            .scene
            .impacts
            .iter()
            .filter(|h| !h.primary && h.age < 0.24)
        {
            use crate::performance::impact::ImpactArt;
            let rgb = match h.art {
                ImpactArt::Sweep => 0x38fcca,
                ImpactArt::Cleave | ImpactArt::Spear => 0xff7e30,
            };
            lights.add(Lamp {
                pos: self
                    .camera
                    .map_to_screen(self.scene.views[h.defender].pos + Vec2::splat(0.5)),
                height: tile * 0.46,
                radius: 1.26 * tile,
                power: 0.56 * (1. - ease(h.age / 0.24)),
                rgb,
            });
        }
        for (i, v) in self
            .scene
            .views
            .iter()
            .enumerate()
            .filter(|(_, v)| v.visible)
        {
            let t = v.pose_time;
            if let Some(s) = v.swing.filter(|_| t < CONTACT) {
                let release = if s.weapon.projectile() {
                    SHOT_RELEASE
                } else {
                    0.135
                };
                if t >= release {
                    let (origin, launch) = self.swing_origin(ctx, i, s);
                    let to = self.camera.map_to_screen(s.target);
                    let tips = ctx
                        .gfx
                        .effekseer
                        .as_ref()
                        .and_then(|_| self.melee_tips(i, s));
                    let pos = if s.weapon.steel() {
                        self.edge(ctx, i, s).tip(t)
                    } else if let Some([_, wind]) = tips {
                        let from = self.camera.map_to_screen(v.pos + Vec2::splat(0.5));
                        crate::performance::magic::effekseer::melee_head(
                            s.weapon, from, to, tile, t, wind,
                        )
                    } else {
                        s.tip(origin, to, tile, launch, t, 1.)
                    };
                    // 光心跟随刃尖或弧形弹道，落在地上的光斑沿两格之间的直线移动。
                    let q = (t - release) / (CONTACT - release);
                    let ground = origin.lerp(to, q).y + tile * 0.5;
                    let reflected = s.weapon.steel() || s.weapon.projectile();
                    lights.add(Lamp {
                        pos,
                        height: (ground - pos.y).clamp(tile * 0.12, tile * 1.85),
                        radius: tile * if s.heavy { 1.43 } else { 1.14 },
                        power: (if s.heavy { 0.51 } else { 0.38 })
                            * (if reflected { 0.52 } else { 1. })
                            * pulse(t, release, CONTACT - 0.03, CONTACT),
                        rgb: s.weapon.light_color(),
                    });
                }
            }
            if let Some(hit) = v.reaction.filter(|r| !r.special && t < 0.31) {
                let force = hit.force;
                let shock = hit.shock();
                let at = self.contact_point(v, hit);
                // 白热刃口先熄灭，余光沿受力方向落向地面。落点不随受击者回弹。
                let travel = ease(t / 0.24) * shock;
                let drop = travel * (0.87 - hit.weapon.contact_y()) * tile;
                let metal = hit.weapon.steel() || hit.weapon.projectile();
                let flash = shock * (1. - ease(t / 0.079));
                let power = if metal {
                    // 凿击先亮在甲面，地面只接住少量余光。
                    (0.33 + 0.46 * force) * (1. - ease(t / 0.18)).powi(2)
                        + 0.19 * flash
                        + 0.145 * shock * pulse(t, 0., 0.123, 0.258)
                } else {
                    (0.51 + 0.72 * force) * (1. - ease(t / 0.31)).powi(2)
                        + 0.21 * shock * pulse(t, 0.073, 0.174, 0.31)
                };
                // 接触点短暂接近白热，再显出兵器本色。残光随碎屑下落并逐渐收拢。
                let rgb = hit.weapon.light_color();
                let hot = if metal { 0.51 } else { 0.24 } * flash;
                let [_, r, g, b] = rgb.to_be_bytes();
                let channel = |c: u8| c + ((255 - c) as f32 * hot).round() as u8;
                lights.add(Lamp {
                    pos: at + hit.direction * tile * 0.35 * travel + Vec2::Y * drop,
                    height: tile * (0.98 - hit.weapon.contact_y()) - drop,
                    radius: tile
                        * (1.32 + 0.95 * force + 0.29 * ease(t / 0.09) - 0.61 * travel)
                        * if metal { 0.74 } else { 1. },
                    power,
                    rgb: u32::from_be_bytes([0, channel(r), channel(g), channel(b)]),
                });
            }
        }
        for m in self.shown_tiles.iter().filter(|m| m.image == "hazard_fire") {
            let at = self.camera.tile_screen(m.pos) + Vec2::splat(tile * 0.5);
            let phase = self.scene.sky.time * 8. + m.pos.x as f32 * 1.47 + m.pos.y as f32;
            lights.add_fire(Lamp {
                pos: at,
                height: tile * 0.39,
                radius: tile * 2.,
                power: 0.40 + 0.056 * phase.sin(),
                rgb: 0xff7224,
            });
        }
        if let Some(material) = &ctx.gfx.unit_light {
            lights.prepare(material);
        }
        lights
    }

    pub(super) fn draw_shadows(&self, ctx: &Ctx, lights: &Field) {
        let Some(material) = &ctx.gfx.cast_shadow else {
            return;
        };
        if !self.meta.units_loaded() {
            return;
        }
        let tile = self.tile();
        let size = ctx.gfx.size();
        gl_use_material(material);
        for (i, v) in self.scene.views.iter().enumerate() {
            if !v.visible || v.alpha <= 0. {
                continue;
            }
            let feet = self.camera.map_to_screen(v.pos + v.offset + vec2(0.5, 1.)) - Vec2::Y;
            if feet.distance_squared(feet.clamp(Vec2::ZERO, size)) > (2.5 * tile).powi(2) {
                continue;
            }
            let art = self.field_art(i, &ctx.models);
            let left = self.faces_left(v);
            let alpha = v.alpha * (1. - v.fall * 0.8);
            let stance = v.stance(left, v.combat_lean(left));
            if let Some(h) = art.officer {
                if let Some(body) = h.body(ctx, v, art.tier, self.scene.cleave.is_some()) {
                    lights.shadow(
                        material,
                        &body.tex,
                        body.source,
                        feet,
                        h.scale(tile),
                        left,
                        v.lift,
                        alpha,
                        stance,
                    );
                }
            } else if art.troop() {
                let name = art.troop_sprite();
                let Some(tex) = troops::sheet(name, v.side).and_then(|key| ctx.media.texture(&key))
                else {
                    continue;
                };
                if tex.size() == vec2(1536., 832.) {
                    if let Some(src) = troops::whole_source(name, v, art.tier > 1) {
                        lights.shadow(
                            material,
                            &tex,
                            src,
                            feet,
                            tile / 128.,
                            left,
                            v.lift,
                            alpha,
                            stance,
                        );
                    }
                }
            }
        }
        gl_use_default_material();
    }
}
