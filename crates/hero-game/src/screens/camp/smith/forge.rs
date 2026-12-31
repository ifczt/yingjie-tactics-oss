//! 商店与开炉共用一套骨骼原画。画面中的火花与热光已随动作逐帧绘制。
use super::*;
use hero_core::data::ItemDef;
const FPS: f32 = 60.;
const HIT: [usize; 3] = [44, 84, 150];
const INSPECT: usize = 176;
pub(super) const DONE: f32 = clip::FRAMES as f32 / FPS;
pub(super) const OPEN: f32 = 0.2;
pub(super) const CLOSE: f32 = 0.18;
pub(super) const PREVIEW: Rect = Rect::new(157., 68., 218., 127.);
const STAGE: Rect = Rect::new(5., 6., 435., 348.);
fn smooth(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}
fn light(ctx: &Ctx, p: Vec2, w: f32, h: f32, color: Color, alpha: f32) {
    if alpha <= 0.001 {
        return;
    }
    if let Some(t) = ctx.media.texture("smith/light") {
        draw_texture_ex(
            &t,
            p.x - w * 0.5,
            p.y - h * 0.5,
            color.with_alpha(alpha.min(1.)),
            DrawTextureParams {
                dest_size: Some(vec2(w, h)),
                ..Default::default()
            },
        )
    }
}
fn diamond(p: Vec2, r: f32, color: Color) {
    let x = vec2(r, 0.);
    let y = vec2(0., r);
    draw_triangle(p - x, p - y, p + x, color);
    draw_triangle(p + x, p + y, p - x, color)
}
pub(super) fn rank(ctx: &Ctx, x: f32, y: f32, n: usize, cap: usize) {
    for i in 0..4 {
        let at = vec2(x + i as f32 * 30., y);
        let on = i < n;
        let color = if on {
            GOLD
        } else if i < cap {
            BORDER_LIGHT
        } else {
            BORDER_INNER
        };
        if i < 3 {
            draw_line(at.x + 6., at.y, at.x + 24., at.y, 0.75, BORDER_MID)
        }
        if on {
            light(ctx, at, 32., 32., ORANGE, 0.68)
        }
        diamond(at, 6.8, color);
        diamond(
            at,
            5.5,
            if on {
                Color::from_hex(0xdd660c)
            } else {
                WIN_BOTTOM
            },
        );
        if on {
            diamond(at, 3.8, TEXT_NAME)
        }
    }
}
pub(super) fn item(ctx: &Ctx, def: &ItemDef, p: Vec2, w: f32, alpha: f32) {
    light(
        ctx,
        p,
        w * 1.36,
        w * 1.12,
        Color::from_hex(0xe98820),
        0.35 * alpha,
    );
    let c = WHITE.with_alpha(alpha);
    if let Some((tex, source)) = ctx.media.icon(item_icon(def)) {
        let side = if source.w == source.h { w * 0.72 } else { w };
        let height = side * source.h / source.w;
        draw_texture_ex(
            &tex,
            p.x - side * 0.5,
            p.y - height * 0.5,
            c,
            DrawTextureParams {
                source: Some(source),
                dest_size: Some(vec2(side, height)),
                ..Default::default()
            },
        )
    }
}
pub(super) fn pose(t: f32) -> usize {
    ((t.max(0.) * FPS + 0.001) as usize).min(clip::FRAMES)
}
// 即使低帧率跨过了落点，也要至少显示一帧接触姿势，声音在这一帧触发。
fn requested(old: f32, dt: f32) -> f32 {
    let t = old + dt;
    for hit in HIT {
        if pose(old) < hit && pose(t) > hit {
            return hit as f32 / FPS;
        }
    }
    t
}
pub(super) fn advance(ctx: &mut Ctx, f: &mut ResultFx, skip: bool) {
    let old = f.clock;
    if skip {
        f.clock = DONE + 0.55;
    } else if old >= DONE {
        f.clock += ctx.dt;
    } else {
        let t = requested(old, ctx.dt);
        let want = pose(t);
        let shown = f.clip.advance(want);
        f.clock = if shown < want.min(clip::FRAMES - 1) {
            shown as f32 / FPS
        } else {
            t
        };
        for (i, hit) in HIT.into_iter().enumerate() {
            if pose(old) < hit && pose(f.clock) >= hit {
                ctx.sfx(if i == 1 { "armor_hit" } else { "clash" });
            }
        }
        if pose(old) < INSPECT && pose(f.clock) >= INSPECT {
            ctx.sfx("draw_steel");
        }
    }
    if f.clock >= 0. {
        f.opening = None;
    }
    if old < DONE && f.clock >= DONE {
        f.clip.finish();
        ctx.sfx(sfx::LEVELUP);
    }
}

fn picture(tex: &Texture2D, mut src: Rect, area: Rect) {
    // 从店内近景平滑展开到完整的 5:4 构图。始终等比，无纵向拉伸。
    let height = src.w * area.h / area.w;
    src.y += (src.h - height) * 0.48;
    src.h = height;
    draw_texture_ex(
        tex,
        area.x,
        area.y,
        WHITE,
        DrawTextureParams {
            source: Some(src),
            dest_size: Some(area.size()),
            ..Default::default()
        },
    );
}
pub(super) fn shop(ctx: &Ctx, room: &str, area: Rect) {
    if let Some(tex) = ctx.media.texture("smith/idle") {
        let i = (ctx.time * 36. / DONE as f64) as usize % 36;
        picture(
            &tex,
            Rect::new((i % 6) as f32 * 440., (i / 6) as f32 * 352., 440., 352.),
            area,
        );
    } else if let Some(tex) = ctx
        .media
        .texture(clip::FIRST)
        .or_else(|| ctx.media.texture(room))
    {
        picture(&tex, Rect::new(0., 0., tex.width(), tex.height()), area);
    }
}
fn window(q: f32) -> Rect {
    let pos = PREVIEW.point().lerp(STAGE.point(), q);
    let size = PREVIEW.size().lerp(STAGE.size(), q);
    Rect::new(pos.x, pos.y, size.x, size.y)
}
fn phase(n: usize) -> usize {
    match n {
        0..=33 => 0,
        34..=108 => 1,
        109..=168 => 2,
        _ => 3,
    }
}
pub(super) fn animation(ctx: &Ctx, room: &str, f: &ResultFx, p: &Pack, smith: &Smithy) {
    let t = f.clock;
    let q = smooth(
        f.closing
            .map_or(1. + t / OPEN, |elapsed| 1. - elapsed / CLOSE),
    );
    let area = window(q);
    fill_rect(ctx.gfx.screen(), Color::from_hex(0x130d0b).with_alpha(q));
    let tex = f
        .clip
        .texture
        .clone()
        .or_else(|| ctx.media.texture(clip::FIRST));
    if let Some(tex) = tex {
        picture(&tex, Rect::new(0., 0., tex.width(), tex.height()), area);
    } else {
        shop(ctx, room, area)
    }
    hd::border(ctx, area, "window", 5. + q * 3.);
    if q < 0.6 {
        return;
    }
    let Some(def) = p.item(&f.key) else { return };
    let x = 445. + (1. - q) * 75.;
    let panel = Rect::new(x, 6., 190., 348.);
    hd::panel(ctx, panel, "window", 7.);
    let label = |text: &str, y: f32, color: Color| {
        center(ctx, text, x + 6., y, 178., color);
    };
    let rule = |y: f32| {
        draw_line(x + 18., y, x + 172., y, 0.75, BORDER_MID);
        diamond(vec2(x + 95., y), 2.7, GOLD);
    };
    let done = t >= DONE;
    let reveal = smooth((t - DONE + 0.18) / 0.4);
    // 刃尖和穗带都要留在分隔线与名称之间，验刃放大时也保留边距。
    let hub = vec2(x + 95., 97.);
    let icon_width = 98. + 10. * reveal;
    let title = if done {
        "锻 造 完 成".to_owned()
    } else {
        format!("{}铁匠铺", smith.name)
    };
    ctx.gfx.text_aligned(
        &title,
        x,
        21.,
        190.,
        Align::Center,
        TextStyle::main(GOLD).shadow(BLACK),
    );
    rule(45.);
    let flash = HIT
        .iter()
        .map(|&n| t - n as f32 / FPS)
        .filter(|&a| a >= 0.)
        .map(|a| (-14. * a).exp())
        .sum::<f32>();
    light(
        ctx,
        hub,
        189.,
        127.,
        ORANGE,
        0.14 + 0.6 * flash + 0.26 * reveal,
    );
    let prev = f.previous.as_deref().and_then(|k| p.item(k));
    if let Some(old) = prev.filter(|_| reveal < 1.) {
        item(ctx, old, hub, 98., 1. - reveal);
    }
    if prev.is_none() || reveal > 0. {
        item(
            ctx,
            def,
            hub,
            icon_width,
            if prev.is_some() { reveal } else { 1. },
        );
    }
    if done {
        let glint = ((t - DONE) / 0.59).clamp(0., 1.);
        let a = (std::f32::consts::PI * glint).sin().max(0.);
        let at = hub + vec2(-42. + glint * 84., 32. - glint * 64.);
        light(ctx, at, 72., 6., WHITE, a);
        light(ctx, at, 8., 39., TEXT_NAME, a);
    }
    let shown = if done { def } else { prev.unwrap_or(def) };
    label(&format!("{} · {}", f.owner, shown.name), 150., TEXT_NAME);
    rank(ctx, x + 50., 174., gear::quality(&shown.id).1, smith.cap);
    rule(187.);
    if done {
        label(
            &ctx.gfx.elide(&f.change, FontId::Small, 1, 166.),
            191.,
            TEXT_GOOD,
        );
        for (i, line) in f.description.iter().enumerate() {
            label(
                &ctx.gfx.elide(line, FontId::Small, 1, 170.),
                206.5 + 15.5 * i as f32,
                TEXT,
            );
        }
    } else {
        label(&format!("锻造目标　{}", def.name), 207., TEXT);
        let step = phase(pose(t));
        for (i, name) in ["起锤", "锻打", "重锤", "验刃"].iter().enumerate() {
            let px = x + 32. + i as f32 * 42.;
            if i > 0 {
                draw_line(
                    px - 36.,
                    253.,
                    px - 6.,
                    253.,
                    1.,
                    if i <= step { GOLD } else { BORDER_MID },
                );
            }
            let col = if i <= step { GOLD } else { BORDER_MID };
            if i == step {
                light(ctx, vec2(px, 253.), 31., 31., ORANGE, 0.8);
            }
            diamond(vec2(px, 253.), if i == step { 5. } else { 3. }, col);
            center(
                ctx,
                name,
                px - 21.,
                266.,
                42.,
                if i == step { TEXT_NAME } else { TEXT_DIM },
            );
        }
    }
    hd::border(ctx, Rect::new(x + 29., 304., 132., 32.), "button", 6.);
    label(if done { "继　续" } else { "跳过演出" }, 312., GOLD);
    if q < 1. {
        fill_rect(
            panel,
            Color::from_hex(0x130d0b).with_alpha(1. - smooth((q - 0.6) / 0.4)),
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approved_rig_uses_all_poses_and_never_skips_an_impact() {
        let mut clock = 0.;
        for n in 0..=228 {
            assert_eq!(pose(clock), n);
            clock = requested(clock, 1. / 60.);
        }
        for n in [44, 84, 150] {
            assert_eq!(pose(requested((n - 1) as f32 / FPS, 0.095)), n);
        }
        assert_eq!(pose(DONE), 228);
        assert_eq!(phase(190), 3);
    }
}
