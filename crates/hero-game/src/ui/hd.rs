//! 高清版九宫格边框，角花大小不跟随面板拉伸。
use crate::app::Ctx;
use macroquad::prelude::*;
pub fn panel(ctx: &Ctx, r: Rect, kind: &str, b: f32) {
    draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.061, 0.042, 0.029, 0.97));
    if let Some(t) = ctx.media.texture("ui/frames/a_panel_fill") {
        fit(&t, r)
    }
    border(ctx, r, kind, b)
}
pub fn border(ctx: &Ctx, r: Rect, kind: &str, b: f32) {
    if let Some(t) = ctx.media.texture(&format!("ui/frames/a_{kind}")) {
        frame(&t, r, b)
    } else {
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1., Color::from_hex(0xab8035))
    }
}
fn frame(tex: &Texture2D, r: Rect, b: f32) {
    let w = tex.width();
    let h = tex.height();
    let xs = [
        (0., r.x, w * 0.4, b),
        (w * 0.4, r.x + b, w * 0.2, r.w - b * 2.),
        (w * 0.6, r.x + r.w - b, w * 0.4, b),
    ];
    let ys = [
        (0., r.y, h * 0.4, b),
        (h * 0.4, r.y + b, h * 0.2, r.h - b * 2.),
        (h * 0.6, r.y + r.h - b, h * 0.4, b),
    ];
    for (u, x, uw, dw) in xs {
        for (v, y, vh, dh) in ys {
            if u > 0. && v > 0. && u < w * 0.5 && v < h * 0.5 {
                continue;
            }
            draw_texture_ex(
                tex,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(dw, dh)),
                    source: Some(Rect::new(u, v, uw, vh)),
                    ..Default::default()
                },
            );
        }
    }
}
pub fn fit(tex: &Texture2D, r: Rect) {
    draw_texture_ex(
        tex,
        r.x,
        r.y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(r.w, r.h)),
            ..Default::default()
        },
    );
}
