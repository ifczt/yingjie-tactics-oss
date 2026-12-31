//! 单挑骑将图集横排 15 格。位置、朝向、动作和刀光都从剧本动作的进度取样。
use super::{Act, DuelView, CONTACT};
use crate::{app::Ctx, assets::AssetState, performance::brush::Brush};
use macroquad::prelude::*;

const SIZE: f32 = 156.;
const FALLBACK: [&str; 2] = ["duel/left", "duel/right"];

struct Pose {
    foot: Vec2,
    frame: usize,
    left: bool,
}

fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

impl DuelView {
    fn sheet(&self, ctx: &Ctx, i: usize) -> &str {
        if ctx.media.texture_state(&self.sheets[i]) == AssetState::Missing {
            FALLBACK[i]
        } else {
            &self.sheets[i]
        }
    }

    /// 等待异步解码完成。没有个人图集的武将用阵营骑将，缺图时仍能继续剧情。
    pub(in crate::screens) fn loading(&self, ctx: &Ctx) -> bool {
        ctx.media.texture_state(&self.art()) == AssetState::Loading
            || (0..2).any(|i| ctx.media.texture_state(self.sheet(ctx, i)) == AssetState::Loading)
    }

    fn pose(&self, i: usize, t: f32) -> Pose {
        use Act::*;
        let other = 1 - i;
        let dir = (self.from[other] - self.from[i]).signum();
        let mut facing = dir;
        let moving = self.from[i] != self.to[i];
        let mut x = self.from[i] + (self.to[i] - self.from[i]) * ease(t);
        let mut y = if i == 0 { 286. } else { 278. };
        let mut frame = if moving && t < 0.96 {
            1 + (self.clock * 12.) as usize % 3
        } else {
            0
        };

        if self.fallen[i] {
            frame = if self.act == Fall && self.attack == i && t < 0.65 {
                if t < 0.32 {
                    12
                } else {
                    13
                }
            } else {
                14
            };
        } else if self.clashes() {
            let both = matches!(self.act, Exchange | Pass | Through);
            let passing = matches!(self.act, Pass | Through);
            let wind = t < CONTACT;
            let recover = ((t - CONTACT) / (1. - CONTACT)).max(0.);
            if both || self.attack == i {
                // 交锋时两骑各抢半步，单方出刀时只由攻方逼近。穿阵后在对侧回身。
                let gap = if passing { 1.8 } else { 2.45 };
                let meet = if both {
                    (self.from[i] + self.from[other] - dir * gap) * 0.5
                } else {
                    self.from[other] - dir * gap
                };
                x = if wind {
                    self.from[i] + (meet - self.from[i]) * ease(t / CONTACT)
                } else {
                    meet + (self.to[i] - meet) * ease(recover)
                };
                if passing {
                    y += if self.attack == i { 13. } else { -13. }
                        * (t * std::f32::consts::PI).sin();
                    if t >= 0.92 {
                        facing = -dir;
                    }
                }
                let start = match self.act {
                    Strike(n) | Finish(n) if matches!(n, 4 | 6 | 8 | 10) => usize::from(n),
                    _ if self.attack == i => 4,
                    _ => 6,
                };
                if (0.24..0.78).contains(&t) {
                    // 第 6 格刀尖向前，交刀瞬间接上各招不同的挥刀和收势。
                    frame = if (CONTACT - 0.05..CONTACT + 0.10).contains(&t) {
                        6
                    } else {
                        start + usize::from(!wind)
                    };
                }
            } else if !wind {
                let recoil = (recover * 5.).min(1.) * (1. - ease(recover));
                x -= dir * 0.34 * recoil;
                y -= 4. * recoil;
                if recover < 0.5 {
                    frame = 10;
                }
            }
        } else if self.act == Charge && self.attack == i && !moving {
            x -= dir * 0.35 * (t * std::f32::consts::PI).sin();
            frame = if t < 0.9 { 2 } else { 0 };
        } else if self.act == Flee && self.attack == i {
            facing = -dir;
        }
        Pose {
            foot: vec2(320. + x * 52., y),
            frame,
            left: facing < 0.,
        }
    }

    pub(super) fn draw_riders(&self, ctx: &Ctx) {
        let poses = [self.pose(0, self.t), self.pose(1, self.t)];
        let mut brush = Brush::new(ctx.gfx.skill_light.as_ref());
        for p in &poses {
            let ground = p.foot - vec2(0., 7.);
            brush.glow(ground, 95., 12., 0x281408, 0.56);
            brush.glow(ground, 60., 5., 0x170c06, 0.48);
        }
        brush.flush();
        for i in [1 - self.attack, self.attack] {
            let p = &poses[i];
            let Some(tex) = ctx.media.texture(self.sheet(ctx, i)) else {
                continue;
            };
            let w = tex.width() / 15.;
            draw_texture_ex(
                &tex,
                p.foot.x - SIZE * 0.5,
                p.foot.y - SIZE,
                Color::from_hex(0x1b120e),
                DrawTextureParams {
                    source: Some(Rect::new(
                        w * p.frame as f32 + 0.5,
                        0.,
                        w - 1.,
                        tex.height(),
                    )),
                    dest_size: Some(Vec2::splat(SIZE)),
                    flip_x: p.left,
                    ..Default::default()
                },
            );
        }
        let age = (self.t - CONTACT) * self.duration;
        if self.clashes() && (0.0..0.28).contains(&age) && !self.fallen.contains(&true) {
            // 火星停留在交刀点，不随穿阵后的马匹漂移。
            let center = (self.pose(0, CONTACT).foot + self.pose(1, CONTACT).foot) * 0.5;
            let hit = center - vec2(0., SIZE * 0.7);
            let fade = 1. - age / 0.28;
            brush.bloom(hit, 58., 44., 0xffa528, fade);
            brush.glint(hit, vec2(76., -22.), 0xfff4c7, fade * fade);
            for n in 0..18 {
                let angle = n as f32 * 2.4;
                let velocity = vec2(angle.cos(), angle.sin()) * (95. + (n * 37 % 194) as f32);
                let at = hit + velocity * age + vec2(0., 360. * age * age);
                brush.spark(at, velocity * 0.05, 1.2, 0xffd475, fade);
            }
            brush.flush();
        }
    }
}
