//! Lacquer interface artwork from the installed remaster pack. Window helpers are
//! called throughout the game without a context, so bind only the current frame's
//! handles on the render thread. Never retain a previous pack's art after reload.
use crate::app::Ctx;
use crate::gfx::fill_rect;
use macroquad::prelude::*;
use std::cell::RefCell;

struct Frame {
    edge: Texture2D,
    paper: Texture2D,
}
thread_local! {
    static SKIN: RefCell<Option<[Frame; 2]>> = const { RefCell::new(None) };
}

pub fn enabled(ctx: &Ctx) -> bool {
    ctx.pack_id() == Some("original")
        && ctx.options.data_dir.is_some()
        && ctx.gfx.size() == vec2(640., 360.)
}

pub fn bind(ctx: &Ctx) {
    fn frame(ctx: &Ctx, kind: &str) -> Option<Frame> {
        Some(Frame {
            edge: ctx.media.texture(&format!("ui/frames/a_{kind}"))?,
            paper: ctx.media.texture(&format!("ui/frames/a_{kind}_fill"))?,
        })
    }
    let frames = || Some([frame(ctx, "window")?, frame(ctx, "panel")?]);
    SKIN.with(|f| *f.borrow_mut() = if enabled(ctx) { frames() } else { None });
}

pub fn window(r: Rect, panel: bool, alpha: f32) -> bool {
    SKIN.with(|slot| {
        let cache = slot.borrow();
        let Some(frames) = cache.as_ref() else {
            return false;
        };
        let frame = &frames[usize::from(panel)];
        let color = WHITE.with_alpha(alpha);
        let cut = (if panel { 7. } else { 12. } as f32)
            .min(r.w * 0.48)
            .min(r.h * 0.48);
        let paper = super::window::inset(r, 1.1);
        fill_rect(paper, BLACK.with_alpha(0.64 * alpha));
        draw_texture_ex(
            &frame.paper,
            paper.x,
            paper.y,
            color,
            DrawTextureParams {
                dest_size: Some(paper.size()),
                ..Default::default()
            },
        );
        // Stretch the plain gold rule between corners, never the cloud motifs.
        let end = frame.edge.width();
        let corner = (end * 0.46).floor();
        let src = [0., corner, end - corner, end];
        let dx = [r.x, r.x + cut, r.right() - cut, r.right()];
        let dy = [r.y, r.y + cut, r.bottom() - cut, r.bottom()];
        for i in 0..3 {
            for j in 0..3 {
                if i == 1 && j == 1 {
                    continue;
                }
                draw_texture_ex(
                    &frame.edge,
                    dx[i],
                    dy[j],
                    color,
                    DrawTextureParams {
                        source: Some(Rect::new(
                            src[i],
                            src[j],
                            src[i + 1] - src[i],
                            src[j + 1] - src[j],
                        )),
                        dest_size: Some(vec2(dx[i + 1] - dx[i], dy[j + 1] - dy[j])),
                        ..Default::default()
                    },
                );
            }
        }
        true
    })
}
