//! 兵阶跟随回放时的职业。旗杆插在鞍座或车厢上，披风从肩膀向后展开。
use super::{anim::UnitView, officers::FieldArt, sprites::Pose};
use macroquad::prelude::*;

pub(super) const BANNERS: &str = "heroes/rank_banners";
pub(super) const CLOAKS: &str = "heroes/rank_cloaks";

struct Trim {
    src: Rect,
    pin: Vec2,
    size: f32,
}
fn banner(row: f32, tier: u8) -> Option<Trim> {
    let (x, w, pole, size) = match tier {
        2 => (4., 307., 282., 0.36),
        3 => (320., 335., 625., 0.43),
        4 => (660., 426., 1018., 0.50),
        _ => return None,
    };
    Some(Trim {
        src: Rect::new(x, row * 362., w, 352.),
        pin: vec2(pole - x, 344.),
        size,
    })
}

fn cloak(row: f32, tier: u8) -> Option<Trim> {
    let (x, w, pin, size) = match tier {
        2 => (17., 301., vec2(276., 45.), 0.37),
        3 => (338., 343., vec2(295., 40.), 0.42),
        4 => (685., 382., vec2(347., 31.), 0.48),
        _ => return None,
    };
    Some(Trim {
        src: Rect::new(x, 52. + 350. * row, w, 295.),
        pin,
        size,
    })
}

impl Trim {
    fn draw(&self, tex: &Texture2D, at: Vec2, tile: f32, left: bool, rotation: f32, tint: Color) {
        let scale = tile * self.size / self.src.h;
        let x = if left {
            self.src.w - self.pin.x
        } else {
            self.pin.x
        };
        let origin = at - vec2(x, self.pin.y) * scale;
        draw_texture_ex(
            tex,
            origin.x,
            origin.y,
            tint,
            DrawTextureParams {
                source: Some(self.src),
                dest_size: Some(self.src.size() * scale),
                flip_x: left,
                rotation,
                pivot: Some(at),
                ..Default::default()
            },
        );
    }
}

pub(super) struct Items {
    pub banners: Option<Texture2D>,
    pub cloaks: Option<Texture2D>,
}

impl Items {
    pub fn draw(
        &self,
        art: &FieldArt,
        v: &UnitView,
        feet: Vec2,
        tile: f32,
        left: bool,
        lean: f32,
        tint: Color,
    ) {
        // 成套铠甲原画已经画入鞍具和衣摆，不额外插旗或覆盖外袍。
        if art
            .officer
            .is_some_and(|h| h.field_sheet(art.tier) != h.sheet())
        {
            return;
        }
        if art.tier < 2 || v.knocked.is_some() || matches!(art.sprite, "catapult" | "civilian") {
            return;
        }
        let row = match art.sprite {
            "light_cavalry" | "heavy_cavalry" | "guard_cavalry" | "beast" => 1.,
            "archer" | "crossbow" => 2.,
            "supply" | "sorcerer" | "band" => 3.,
            _ => 0.,
        };
        let step = if v.pose == Pose::Walk {
            (v.stride * std::f32::consts::TAU).sin() * v.pace
        } else {
            0.
        };
        let sign = if left { -1. } else { 1. };
        let stance = v.stance(left, lean);
        let offset = |back: f32, up: f32| {
            let local = vec2(-sign * back, -up - 0.018 * step.abs());
            feet + stance.upper(local * 128.) * (tile / 128.)
        };
        let vehicle = matches!(art.sprite, "chariot" | "supply");
        let mounted = row == 1.;
        if !vehicle {
            if let (Some(tex), Some(c)) = (&self.cloaks, cloak(row, art.tier)) {
                let at = if mounted {
                    offset(0.19, 0.68)
                } else {
                    offset(0.08, 0.54)
                };
                c.draw(
                    tex,
                    at,
                    tile,
                    left,
                    stance.angle + sign * (0.15 + 0.09 * step),
                    tint,
                );
            }
        }
        if vehicle || mounted || art.tier == 4 {
            if let (Some(tex), Some(b)) = (&self.banners, banner(row, art.tier)) {
                let at = if vehicle {
                    offset(0.31, 0.54)
                } else if mounted {
                    offset(0.23, 0.66)
                } else {
                    offset(0.18, 0.54)
                };
                b.draw(
                    tex,
                    at,
                    tile,
                    left,
                    stance.angle - sign * (0.20 + 0.06 * step),
                    tint,
                );
            }
        }
    }
}
