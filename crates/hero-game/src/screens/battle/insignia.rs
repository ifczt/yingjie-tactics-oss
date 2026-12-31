//! 战场军徽。与 dev/poses/insignia.cjs 共用一张图集，兵力只裁短填色，
//! 金属边、纹样与低兵力提示不随数值变形。
use super::anim::UnitView;
use crate::ui::bars::ratio;
use hero_core::battledef::Side;
use macroquad::prelude::*;

pub(super) const ATLAS: &str = "ui/frames/insignia";

// 原旗帜图集从上到下依次是蓝、绿、红，军徽图集则按我、友、敌排列。
pub(super) fn flag_row(side: Side) -> f32 {
    match side {
        Side::Player => 1.,
        Side::Ally => 0.,
        Side::Enemy => 2.,
    }
}

fn row(side: Side) -> f32 {
    match side {
        Side::Player => 0.,
        Side::Ally => 12.,
        Side::Enemy => 24.,
    }
}

fn draw(tex: &Texture2D, src: Rect, dest: Rect, alpha: f32) {
    let scale = tex.height() / 36.;
    draw_texture_ex(
        tex,
        dest.x,
        dest.y,
        WHITE.with_alpha(alpha),
        DrawTextureParams {
            source: Some(Rect::new(
                src.x * scale,
                src.y * scale,
                src.w * scale,
                src.h * scale,
            )),
            dest_size: Some(dest.size()),
            ..Default::default()
        },
    );
}

pub(super) fn badge(tex: Option<&Texture2D>, side: Side, at: Vec2, size: f32, alpha: f32) {
    if let Some(tex) = tex {
        draw(
            tex,
            Rect::new(0., row(side), 12., 12.),
            Rect::new(at.x - size * 0.5, at.y - size * 0.5, size, size),
            alpha,
        );
    } else {
        // 兼容没有高清图集的资源包。
        let (edges, angle) = match side {
            Side::Player => (5, 90.),
            Side::Ally => (16, 0.),
            Side::Enemy => (4, 0.),
        };
        draw_poly(
            at.x,
            at.y,
            edges,
            size * 0.42,
            angle,
            BLACK.with_alpha(alpha),
        );
        draw_poly(
            at.x,
            at.y,
            edges,
            size * 0.32,
            angle,
            super::hud::side_color(side).with_alpha(alpha),
        );
    }
}

/// 金角或朱角沿格子外沿呼吸，下两角留出兵力槽和徽记。
pub(super) fn cursor(tex: &Texture2D, at: Vec2, tile: f32, time: f64, target: bool) {
    let s = tile / 32.;
    let side = 10. * s;
    let gap = (3.05 + 0.48 * (time as f32 * 4.).sin()) * s;
    let unit = tex.height() / 36.;
    let frame = Rect::new(
        40. * unit,
        if target { 12. * unit } else { 0. },
        12. * unit,
        12. * unit,
    );
    for flip_x in [false, true] {
        for flip_y in [false, true] {
            draw_texture_ex(
                tex,
                at.x + if flip_x { tile + gap - side } else { -gap },
                at.y + if flip_y { tile + gap - side } else { -gap },
                WHITE,
                DrawTextureParams {
                    source: Some(frame),
                    dest_size: Some(Vec2::splat(side)),
                    flip_x,
                    flip_y,
                    ..Default::default()
                },
            );
        }
    }
}

fn warning(k: f32) -> usize {
    if k <= 0.25 {
        2
    } else if k <= 0.5 {
        1
    } else {
        0
    }
}

/// 前排进入本列时，横槽向上收至盾心。距离以格为单位。
pub(super) fn overlap(delta: Vec2) -> f32 {
    use crate::performance::ease;
    ease((0.8 - delta.x.abs()) / 0.42) * ease((0.25 - (delta.y - 1.).abs()) / 0.2)
}

pub(super) fn unit_bar(
    tex: Option<&Texture2D>,
    screen: Vec2,
    tile: f32,
    view: &UnitView,
    alpha: f32,
    crowd: f32,
) {
    let k = ratio(view.hp, view.max_hp as f32);
    let s = tile / 32.;
    let mid = screen.y + tile - (1.5 + 3. * crowd) * s;
    let h = s * (1. - 0.25 * crowd);
    let width = if k > 0. { (20. * k).max(0.75) } else { 0. };
    let fill = Rect::new(screen.x + 9. * s, mid - h, width * s, 2. * h);
    let side = view.side;
    if let Some(tex) = tex {
        let y = warning(k) as f32 * 12.;
        draw(
            tex,
            Rect::new(12., y, 28., 6.),
            Rect::new(screen.x + 4. * s, mid - 3. * h, 28. * s, 6. * h),
            alpha,
        );
        if width > 0. {
            draw(tex, Rect::new(12., row(side) + 8., width, 2.), fill, alpha);
        }
    } else {
        draw_rectangle(
            fill.x - s,
            mid - 2. * h,
            22. * s,
            4. * h,
            BLACK.with_alpha(0.85 * alpha),
        );
        let color = if k <= 0.5 {
            crate::ui::bars::GaugeKind::Hp.color(k)
        } else {
            super::hud::side_color(side)
        };
        crate::gfx::fill_rect(fill, color.with_alpha(alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn badge_bar_flag_and_caption_share_the_same_faction_colour() {
        let load = |name: &str| {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../资源/core/gfx");
            let data = std::fs::read(root.join(name)).unwrap();
            Image::from_file_with_format(&data, None).unwrap()
        };
        let sheet = load("ui/frames/insignia.png");
        let flags = load("remaster/ui/flags.png");
        assert_eq!((sheet.width, sheet.height), (260, 180));
        for (side, channel) in [(Side::Player, 1), (Side::Ally, 2), (Side::Enemy, 0)] {
            let y = row(side) as u32 * 5;
            // 取徽记釉面、槽芯和旗面，避开金边。
            for colour in [
                sheet.get_pixel(21, y + 32),
                sheet.get_pixel(100, y + 45),
                flags.get_pixel(110, flag_row(side) as u32 * 256 + 125),
                super::super::hud::side_color(side),
            ] {
                let rgb = [colour.r, colour.g, colour.b];
                assert!(
                    rgb[channel] > rgb[(channel + 1) % 3] && rgb[channel] > rgb[(channel + 2) % 3],
                    "{side:?} {colour:?}"
                );
            }
        }
    }

    #[test]
    fn only_the_rank_immediately_ahead_lifts_the_bar() {
        assert_eq!(overlap(Vec2::Y), 1.);
        for delta in [Vec2::X, Vec2::ONE, -Vec2::Y, Vec2::Y * 2.] {
            assert_eq!(overlap(delta), 0.);
        }
        assert!((0.01..0.99).contains(&overlap(vec2(0.6, 1.))));
    }

    #[test]
    fn health_warning_uses_the_same_boundaries_as_the_unit_panel() {
        assert_eq!(warning(0.501), 0);
        assert_eq!(warning(0.5), 1);
        assert_eq!(warning(0.251), 1);
        assert_eq!(warning(0.25), 2);
    }
}
