//! Battle-specific drawing: top bar, unit and terrain panels, forecasts, range highlights, map
//! cursor, floating numbers, banners and popups. Everything draws in virtual coordinates, laid
//! out relative to the canvas size; map decorations take the tile size (`tile`, pixels) of the
//! battle's tileset.

use super::anim::{BannerView, FloatKind, FloatText, HudView, Popup, Tone, UnitView};
use super::{insignia, text};
use crate::app::Ctx;
use crate::gfx::{
    fill_gradient_h, fill_gradient_v, fill_rect, stroke_rect, Align, FontId, Gfx, TextStyle,
};
use crate::ui::bars::{draw_gauge, GaugeKind};
use crate::ui::theme;
use crate::ui::window::{draw_icon, draw_portrait, draw_window, draw_window_ex, WindowStyle};
use hero_core::battle::{BattleState, UnitId};
use hero_core::battledef::Side;
use hero_core::data::{StatusKind, TerrainDef};
use hero_core::pack::Pack;
use macroquad::prelude::*;

/// Height of the top bar; the map viewport starts below it.
pub const TOP_BAR_H: f32 = 16.0;

pub fn side_color(side: Side) -> Color {
    match side {
        Side::Player => Color::from_hex(0x88ef9c),
        Side::Ally => Color::from_hex(0x85c5ff),
        Side::Enemy => Color::from_hex(0xff8a7a),
    }
}

/// Text with a 1-pixel dark outline (readable on any terrain).
pub fn outlined(gfx: &Gfx, s: &str, x: f32, y: f32, style: TextStyle, outline: Color) {
    let plain = TextStyle {
        shadow: None,
        ..style
    };
    let o = TextStyle {
        color: outline,
        ..plain
    };
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (1.0, 1.0)] {
        gfx.text(s, x + dx, y + dy, o);
    }
    gfx.text(s, x, y, plain);
}

/// The same faction pennant marks the camera caption and the active side.
pub(super) fn pennant(at: Vec2, color: Color) {
    let (x, y) = (at.x, at.y);
    let gold = theme::BORDER_LIGHT.with_alpha(color.a);
    draw_line(x, y - 5., x, y + 6., 0.9, gold);
    draw_poly(x, y - 5., 4, 1.35, 0., gold);
    draw_triangle(
        vec2(x + 1., y - 4.),
        vec2(x + 10., y - 1.),
        vec2(x + 1., y + 3.),
        color,
    );
}

/// Split the turn and phase from the map name, leaving room for long names.
pub fn draw_top_bar(ctx: &Ctx, name: &str, hud: &HudView, turn_limit: u32, gold: i64) {
    let gfx = &ctx.gfx;
    let w = gfx.size().x;
    let mid = w * 0.5;
    let r = Rect::new(0., 0., w, TOP_BAR_H);
    fill_gradient_v(r, theme::WIN_TOP, theme::WIN_BOTTOM);
    fill_rect(
        Rect::new(0., TOP_BAR_H - 0.8, w, 0.8),
        theme::BORDER_LIGHT.with_alpha(0.65),
    );
    let small = TextStyle::small(theme::TEXT).shadow(theme::TEXT_SHADOW);
    let side = side_color(hud.phase);
    for sign in [-1., 1.] {
        let x = mid + sign * 44.;
        let tint = side.with_alpha(0.20);
        let clear = side.with_alpha(0.);
        let (a, b) = if sign < 0. {
            (clear, tint)
        } else {
            (tint, clear)
        };
        fill_gradient_h(Rect::new(mid.min(x), 0., 44., TOP_BAR_H - 1.), a, b);
        draw_poly(x, 8., 4, 1.75, 0., theme::BORDER_LIGHT);
    }
    draw_flag(ctx, vec2(mid - 29., 0.), hud.phase, ctx.time, 1.);
    gfx.text_aligned(
        &text::phase_title(hud.phase),
        mid - 15.,
        2.,
        44.,
        Align::Center,
        small.color(side),
    );

    let turn = format!("第 {} 回合", hud.turn);
    let limit = format!(" / {turn_limit}");
    let turn_w = gfx.text_width(&turn, FontId::Small, 1);
    let turn_x = mid - 66. - turn_w - gfx.text_width(&limit, FontId::Small, 1);
    gfx.text(&turn, turn_x, 2., small);
    gfx.text(&limit, turn_x + turn_w, 2., small.color(theme::TEXT_DIM));
    draw_icon(ctx, "morale", vec2(6., 0.));
    let name = gfx.elide(name, FontId::Small, 1, turn_x - 32.);
    gfx.text(&name, 25., 2., small.color(theme::TEXT_NAME));

    let weather_x = mid + 66.;
    draw_icon(ctx, text::weather_icon(hud.weather), vec2(weather_x, 0.));
    let weather_w = gfx.text(text::weather_name(hud.weather), weather_x + 19., 2., small);
    let amount = crate::ui::format::thousands(gold);
    let extra = if hud.gold_found > 0 {
        format!(" +{}", hud.gold_found)
    } else {
        String::new()
    };
    let gold_x = w
        - 10.
        - gfx.text_width(&amount, FontId::Small, 1)
        - gfx.text_width(&extra, FontId::Small, 1);
    // Leave the weather and the full gold amount intact on narrow layouts.
    let left = weather_x + 19. + weather_w;
    let room = gold_x - 19. - left;
    if room >= 132. {
        let badges = ctx.media.texture(insignia::ATLAS);
        let start = left + (room - 112.) * 0.5;
        for (i, side) in super::UNIT_TABS.into_iter().enumerate() {
            let x = start + i as f32 * 40.;
            insignia::badge(badges.as_ref(), side, vec2(x + 5., 8.), 13., 1.);
            gfx.text(
                text::side_name(side),
                x + 12.,
                2.,
                small.color(side_color(side)),
            );
        }
    }
    draw_icon(ctx, "gold", vec2(gold_x - 19., 0.));
    let gw = gfx.text(&amount, gold_x, 2., small.color(theme::TEXT_ACCENT));
    gfx.text(&extra, gold_x + gw, 2., small.color(theme::TEXT_GOOD));
}

/// The pack's battle frame over everything outside the map area `map` (the map shows through
/// it). Without its picture (still loading, missing, or not the canvas size) those parts are
/// filled plainly.
pub fn draw_battle_frame(ctx: &Ctx, picture: Option<&Texture2D>, map: Rect) {
    let canvas = ctx.gfx.size();
    let picture = picture.filter(|t| vec2(t.width(), t.height()) == canvas);
    let parts = [
        Rect::new(0.0, 0.0, canvas.x, map.y),
        Rect::new(0.0, map.bottom(), canvas.x, canvas.y - map.bottom()),
        Rect::new(0.0, map.y, map.x, map.h),
        Rect::new(map.right(), map.y, canvas.x - map.right(), map.h),
    ];
    for part in parts.into_iter().filter(|p| p.w > 0.0 && p.h > 0.0) {
        match picture {
            Some(tex) => draw_texture_ex(
                tex,
                part.x,
                part.y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(part.size()),
                    source: Some(part),
                    ..Default::default()
                },
            ),
            None => fill_rect(part, theme::WIN_BOTTOM),
        }
    }
}

/// The top bar's content in a battle frame: the battle's name, the turn and the phase in
/// `title`, the weather and the gold in `status`, each line shortened to its area.
pub fn draw_frame_title(
    ctx: &Ctx,
    title: Rect,
    status: Rect,
    name: &str,
    hud: &HudView,
    turn_limit: u32,
    gold: i64,
) {
    let gfx = &ctx.gfx;
    let small = TextStyle::small(theme::TEXT).shadow(theme::TEXT_SHADOW);
    let fit = |text: &str, width: f32| -> String {
        let mut out = text.to_string();
        while !out.is_empty() && gfx.text_width(&out, FontId::Small, 1) > width {
            out.pop();
        }
        out
    };
    let phase = text::phase_title(hud.phase);
    let turn = format!("第 {} 回合 / {turn_limit}", hud.turn);
    let right = gfx.text_width(&turn, FontId::Small, 1) + gfx.text_width(&phase, FontId::Small, 1);
    let y = title.y + (title.h - 12.0).max(0.0) / 2.0;
    let shown = fit(name, title.w - right - 16.0);
    gfx.text(&shown, title.x + 3.0, y, small.color(theme::TEXT_ACCENT));
    let phase_w = gfx.text_width(&phase, FontId::Small, 1);
    let x = title.right() - phase_w - 3.0;
    gfx.text(&phase, x, y, small.color(side_color(hud.phase)));
    let turn_w = gfx.text_width(&turn, FontId::Small, 1);
    gfx.text(&turn, x - turn_w - 6.0, y, small);

    let line = |row: f32| status.y + 2.0 + row * 13.0;
    draw_icon(
        ctx,
        text::weather_icon(hud.weather),
        vec2(status.x + 2.0, line(0.0) - 2.0),
    );
    let weather = fit(text::weather_name(hud.weather), status.w - 22.0);
    gfx.text(&weather, status.x + 20.0, line(0.0), small);
    if status.h >= 26.0 {
        let g = crate::ui::format::thousands(gold);
        let shown = if hud.gold_found > 0 {
            format!("{g} +{}", hud.gold_found)
        } else {
            g
        };
        draw_icon(ctx, "gold", vec2(status.x + 2.0, line(1.0) - 2.0));
        let shown = fit(&shown, status.w - 22.0);
        gfx.text(
            &shown,
            status.x + 20.0,
            line(1.0),
            small.color(theme::TEXT_ACCENT),
        );
    }
}

/// Labelled thin gauge row: `label` (dim), bar, `value` right-aligned after the bar.
fn gauge_row(gfx: &Gfx, at: Vec2, label: &str, fill: (f32, f32), kind: GaugeKind, shown: &str) {
    let (x, y) = (at.x, at.y);
    let (value, max) = fill;
    let small = TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW);
    gfx.text(label, x, y - 3.0, small);
    let number_x = x + 128. - gfx.text_width(shown, FontId::Small, 1);
    let bar_w = (number_x - x - 28.).clamp(4., 50.);
    draw_gauge(Rect::new(x + 23., y + 1., bar_w, 5.), value, max, kind);
    gfx.text(shown, number_x, y - 3., small.color(theme::TEXT));
}

pub const UNIT_PANEL: Vec2 = Vec2::new(186.0, 90.0);

/// Status panel of a unit (the hovered or selected one).
pub fn draw_unit_panel(
    ctx: &Ctx,
    at: Vec2,
    pack: &Pack,
    state: &BattleState,
    id: UnitId,
    view: &UnitView,
) {
    let gfx = &ctx.gfx;
    let u = &state.units[id];
    let r = Rect::new(at.x, at.y, UNIT_PANEL.x, UNIT_PANEL.y);
    draw_window_ex(r, WindowStyle::Normal, 0.94);
    draw_portrait(
        ctx,
        u.portrait.as_deref(),
        Rect::new(r.x + 7., r.y + 8., 37., 46.),
    );
    let tint = side_color(u.side);
    fill_gradient_v(
        Rect::new(r.x + 9., r.y + 54., 33., 12.),
        tint.with_alpha(0.24),
        tint.with_alpha(0.06),
    );
    insignia::badge(
        ctx.media.texture(insignia::ATLAS).as_ref(),
        u.side,
        vec2(r.x + 14.5, r.y + 60.),
        12.,
        1.,
    );
    gfx.text_aligned(
        text::side_name(u.side),
        r.x + 20.,
        r.y + 54.,
        22.,
        Align::Center,
        TextStyle::small(tint),
    );
    let x = r.x + 49.0;
    let main = TextStyle::main(theme::TEXT_NAME).shadow(theme::TEXT_SHADOW);
    let small = TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW);
    let level = format!("等级 {}", view.level);
    let tag_room = if u.lord || u.commander { 26. } else { 0. };
    let name = gfx.elide(
        &u.name,
        FontId::Main,
        1,
        123. - tag_room - gfx.text_width(&level, FontId::Small, 1),
    );
    let nw = gfx.text(&name, x, r.y + 5., main);
    let tag_x = x + nw + 4.0;
    if u.lord {
        gfx.text("主帅", tag_x, r.y + 7., small.color(theme::TEXT_ACCENT));
    } else if u.commander {
        gfx.text("主将", tag_x, r.y + 7., small.color(theme::TEXT_ACCENT));
    }
    if view.confused {
        let turns = u
            .statuses
            .iter()
            .find(|s| s.status == StatusKind::Confused)
            .map_or(0, |s| s.turns);
        // Without a length (the original strategy formulas) it ends on a roll: no count.
        let label = if turns == hero_core::battle::UNTIL_RECOVERED {
            "混乱".to_string()
        } else {
            format!("混乱 {turns}")
        };
        gfx.text_aligned(
            &label,
            x,
            r.y + 21.,
            128.,
            Align::Right,
            small.color(theme::TEXT_BAD),
        );
    }
    gfx.text_aligned(
        &level,
        x,
        r.y + 7.,
        128.,
        Align::Right,
        small.color(theme::TEXT),
    );
    let class = pack
        .class(&view.class)
        .map_or(view.class.clone(), |c| c.name.clone());
    gfx.text(&class, x, r.y + 21., small.color(tint));
    gauge_row(
        gfx,
        vec2(x, r.y + 36.),
        "兵力",
        (view.hp, view.max_hp as f32),
        GaugeKind::Hp,
        &format!("{}/{}", view.hp.round() as i32, view.max_hp),
    );
    gauge_row(
        gfx,
        vec2(x, r.y + 48.),
        "策略",
        (view.mp as f32, view.max_mp.max(1) as f32),
        GaugeKind::Mp,
        &format!("{}/{}", view.mp, view.max_mp),
    );
    gauge_row(
        gfx,
        vec2(x, r.y + 60.),
        "士气",
        (view.morale as f32, 100.0),
        GaugeKind::Morale,
        &view.morale.to_string(),
    );
    crate::ui::window::draw_divider(r.x + 9., r.y + 68., r.w - 18.);
    let stats = [
        ("攻击", state.attack_power(pack, id).to_string()),
        ("防御", state.defense_power(pack, id).to_string()),
        ("移动", state.move_points(pack, id).to_string()),
        ("经验", view.exp.to_string()),
    ];
    let cols = if u.side == Side::Player { 4 } else { 3 };
    let used: f32 = stats
        .iter()
        .take(cols)
        .map(|(label, value)| {
            gfx.text_width(label, FontId::Small, 1) + 2. + gfx.text_width(value, FontId::Small, 1)
        })
        .sum();
    let gap = (r.w - 19. - used) / (cols - 1) as f32;
    let mut x = r.x + 9.;
    for (i, (label, value)) in stats.iter().take(cols).enumerate() {
        let y = r.y + 72.;
        let color = if i == 3 { theme::EXP } else { theme::TEXT };
        let dx = gfx.text(label, x, y, small);
        x += dx + 2. + gfx.text(value, x + dx + 2., y, small.color(color)) + gap;
    }
}

pub const TERRAIN_PANEL: Vec2 = Vec2::new(112.0, 48.0);

/// Terrain panel: name, defence, healing, treasure.
pub fn draw_terrain_panel(ctx: &Ctx, at: Vec2, t: &TerrainDef, treasure: bool, passable: bool) {
    let gfx = &ctx.gfx;
    let r = Rect::new(at.x, at.y, TERRAIN_PANEL.x, TERRAIN_PANEL.y);
    draw_window_ex(r, WindowStyle::Normal, 0.94);
    let main = TextStyle::main(theme::TEXT_ACCENT).shadow(theme::TEXT_SHADOW);
    let small = TextStyle::small(theme::TEXT).shadow(theme::TEXT_SHADOW);
    let has_heal = t.heal_hp != 0 || t.heal_morale != 0;
    let x = r.x + 9.;
    let y = r.y + if has_heal { 4. } else { 8. };
    gfx.text(&t.name, x, y, main);
    if treasure {
        gfx.text_aligned(
            "宝物",
            r.x,
            y + 2.,
            r.w - 9.,
            Align::Right,
            small.color(theme::TEXT_GOOD),
        );
    }
    if passable {
        let stat = format!("防御 {}%", t.defense);
        let tint = if t.defense > 0 {
            theme::TEXT_GOOD
        } else {
            theme::TEXT
        };
        gfx.text(&stat, x, y + 15., small.color(tint));
        if !has_heal && !treasure {
            draw_icon(ctx, "def", vec2(r.right() - 26., r.center().y - 8.));
        }
    } else {
        gfx.text("无法进入", x, y + 15., small.color(theme::TEXT_DIM));
    }
    let heal = match (t.heal_hp, t.heal_morale) {
        (0, 0) => None,
        (h, 0) => Some(format!("恢复 {h}%")),
        (0, m) => Some(format!("士气 +{m}")),
        (h, m) => Some(format!("恢复 {h}%  士气 +{m}")),
    };
    if let Some(h) = heal {
        gfx.text(&h, x, r.y + 31., small.color(theme::TEXT_GOOD));
    }
}

/// Filled highlight of the `tile` pixel tile at `screen`, with a lighter border, pulsing
/// slightly.
pub fn draw_tile_highlight(screen: Vec2, tile: f32, color: Color, time: f64) {
    let pulse = 0.82 + 0.18 * ((time * 3.2).sin() as f32 * 0.5 + 0.5);
    let r = Rect::new(screen.x, screen.y, tile, tile);
    fill_rect(r, color.with_alpha(color.a * pulse));
    let edge = Color::new(
        (color.r + 0.35).min(1.0),
        (color.g + 0.35).min(1.0),
        (color.b + 0.35).min(1.0),
        0.55 * pulse,
    );
    stroke_rect(
        Rect::new(r.x + 1.0, r.y + 1.0, tile - 2.0, tile - 2.0),
        edge,
    );
}

pub const MOVE_COLOR: Color = Color::new(0.18, 0.45, 1.0, 0.46);
pub const REACH_COLOR: Color = Color::new(0.95, 0.06, 0.08, 0.50);
pub const TARGET_COLOR: Color = Color::new(1.0, 0.22, 0.18, 0.55);
pub const AIM_COLOR: Color = Color::new(0.72, 0.35, 1.0, 0.42);
pub const AREA_COLOR: Color = Color::new(0.9, 0.55, 1.0, 0.6);
pub const ITEM_COLOR: Color = Color::new(0.3, 0.9, 0.45, 0.45);
/// Tiles an enemy could attack next phase (the "위험 범위" view option, D25 X4): a steady
/// orange wash with a darker rim, so it reads apart from the pulsing selection highlights.
pub const DANGER_COLOR: Color = Color::new(1.0, 0.42, 0.08, 0.26);

/// One tile of the danger range at `screen` (top-left of its `tile` pixel tile).
pub fn draw_danger_tile(screen: Vec2, tile: f32) {
    let r = Rect::new(screen.x.round(), screen.y.round(), tile, tile);
    fill_rect(r, DANGER_COLOR);
    stroke_rect(r, Color::new(0.75, 0.22, 0.02, 0.35));
}

/// Map cursor around the `tile` pixel tile at `screen`: four gold corner brackets that breathe
/// in and out.
pub fn draw_cursor(ctx: &Ctx, screen: Vec2, tile: f32, target: bool) {
    let time = ctx.time;
    if let Some(tex) = ctx.media.texture(insignia::ATLAS) {
        return insignia::cursor(&tex, screen, tile, time, target);
    }
    let color = if target {
        Color::from_hex(0xff6a5a)
    } else {
        theme::CURSOR_ARROW
    };
    let inset = 0.5 + 0.75 * (time as f32 * 4.).sin();
    let (x0, y0) = (screen.x - 1.0 + inset, screen.y - 1.0 + inset);
    let (x1, y1) = (screen.x + tile + 1.0 - inset, screen.y + tile + 1.0 - inset);
    let l = (tile * 0.22).clamp(4., 7.);
    let dark = Color::new(0.0, 0.0, 0.0, 0.6);
    for (c, d) in [(dark, 1.0), (color, 0.0)] {
        // top-left
        fill_rect(Rect::new(x0 + d, y0 + d, l, 2.0), c);
        fill_rect(Rect::new(x0 + d, y0 + d, 2.0, l), c);
        // top-right
        fill_rect(Rect::new(x1 - l + d, y0 + d, l, 2.0), c);
        fill_rect(Rect::new(x1 - 2.0 + d, y0 + d, 2.0, l), c);
        // bottom-left
        fill_rect(Rect::new(x0 + d, y1 - 2.0 + d, l, 2.0), c);
        fill_rect(Rect::new(x0 + d, y1 - l + d, 2.0, l), c);
        // bottom-right
        fill_rect(Rect::new(x1 - l + d, y1 - 2.0 + d, l, 2.0), c);
        fill_rect(Rect::new(x1 - 2.0 + d, y1 - l + d, 2.0, l), c);
    }
}

/// The lord's crown sits inside the cursor's top-left corner.
pub fn draw_crown(ctx: &Ctx, at: Vec2, alpha: f32) {
    if let Some((tex, source)) = ctx.media.icon("lord") {
        draw_texture_ex(
            &tex,
            at.x + 0.6,
            at.y - 0.5,
            WHITE.with_alpha(alpha),
            DrawTextureParams {
                dest_size: Some(Vec2::splat(9.5)),
                source: Some(source),
                ..Default::default()
            },
        );
        return;
    }
    let gold = Color::from_hex(0xffd23f).with_alpha(alpha);
    let dark = Color::new(0.2, 0.1, 0.0, 0.9 * alpha);
    fill_rect(Rect::new(at.x - 1.0, at.y - 1.0, 9.0, 7.0), dark);
    fill_rect(Rect::new(at.x, at.y + 2.0, 7.0, 3.0), gold);
    for dx in [0.0, 3.0, 6.0] {
        fill_rect(Rect::new(at.x + dx, at.y, 1.0, 2.0), gold);
    }
    fill_rect(
        Rect::new(at.x + 3.0, at.y + 3.0, 1.0, 1.0),
        Color::from_hex(0xd8342c).with_alpha(alpha),
    );
}

/// Stars circling above a confused unit.
pub fn draw_confusion(center: Vec2, time: f64, alpha: f32) {
    let dark = Color::new(0.1, 0.05, 0.0, 0.8 * alpha);
    let star = Color::from_hex(0xffe066).with_alpha(alpha);
    for i in 0..3 {
        let a = time as f32 * 4.0 + i as f32 * std::f32::consts::TAU / 3.0;
        let p = (center + vec2(a.cos() * 6.0, a.sin() * 2.5)).round();
        // A small plus sign with a dark rim, readable on any terrain.
        fill_rect(Rect::new(p.x - 2.0, p.y - 1.0, 5.0, 3.0), dark);
        fill_rect(Rect::new(p.x - 1.0, p.y - 2.0, 3.0, 5.0), dark);
        fill_rect(Rect::new(p.x - 1.0, p.y, 3.0, 1.0), star);
        fill_rect(Rect::new(p.x, p.y - 1.0, 1.0, 3.0), star);
    }
}

pub fn float_color(kind: FloatKind) -> Color {
    match kind {
        FloatKind::Damage => Color::from_hex(0xffffff),
        FloatKind::Hit => Color::from_hex(0xff6b5c),
        FloatKind::Heal => Color::from_hex(0x7cf08c),
        FloatKind::Mp => Color::from_hex(0x7cc4ff),
        FloatKind::Morale => Color::from_hex(0xe7a6ff),
        FloatKind::Exp => Color::from_hex(0xffd35a),
        FloatKind::Info => Color::from_hex(0xfff2c0),
        FloatKind::Miss => Color::from_hex(0xb8bcd0),
    }
}

/// A rising number/text centred above `tile_screen` (top-left of its `tile` pixel tile).
pub fn draw_float(gfx: &Gfx, tile_screen: Vec2, tile: f32, f: &FloatText) {
    let k = f.age / f.life;
    let damage = matches!(f.kind, FloatKind::Damage | FloatKind::Hit);
    // Damage stays near the gap between ranks, clear of the next soldier's face.
    let rise = (f.age * 3.5).min(1.0) * if damage { 3.0 } else { 10.0 } + f.row as f32 * 11.0;
    let alpha = if k > 0.75 {
        1.0 - (k - 0.75) / 0.25
    } else {
        1.0
    };
    let (font, size) = if damage {
        (FontId::Main, 1)
    } else {
        (FontId::Small, 1)
    };
    let w = gfx.text_width(&f.text, font, size);
    // Damage numbers pop in with a small bounce.
    let bounce = if damage && f.age < 0.15 {
        -3.0 * (f.age / 0.15 * std::f32::consts::PI).sin()
    } else {
        0.0
    };
    let x = (tile_screen.x + tile / 2.0 - w / 2.0).round();
    let y = (tile_screen.y - 8.0 - rise + bounce).round();
    let color = float_color(f.kind).with_alpha(alpha);
    let outline = if f.kind == FloatKind::Hit {
        Color::from_hex(0x3a0404).with_alpha(alpha)
    } else if damage {
        Color::from_hex(0x9a1010).with_alpha(alpha)
    } else {
        Color::new(0.0, 0.0, 0.0, 0.85 * alpha)
    };
    outlined(
        gfx,
        &f.text,
        x,
        y,
        TextStyle {
            font,
            size,
            color,
            shadow: None,
        },
        outline,
    );
}

fn tone_colors(tone: Tone) -> (Color, Color) {
    match tone {
        Tone::Player => (Color::from_hex(0x072e19), Color::from_hex(0x18743f)),
        Tone::Ally => (Color::from_hex(0x091e46), Color::from_hex(0x205caf)),
        Tone::Enemy => (Color::from_hex(0x3a0a0a), Color::from_hex(0xb02a24)),
        Tone::Neutral => (Color::from_hex(0x10142c), Color::from_hex(0x3a4476)),
        Tone::Good => (Color::from_hex(0x2c2208), Color::from_hex(0x9c7a1c)),
    }
}

/// A banner across the middle of the map viewport.
pub fn draw_banner(ctx: &Ctx, b: &BannerView, viewport: Rect) {
    let gfx = &ctx.gfx;
    let a = b.alpha();
    if a <= 0.0 {
        return;
    }
    let h = if b.subtitle.is_some() { 50.0 } else { 36.0 };
    let y = (viewport.y + (viewport.h - h) / 2.0 - 20.0).round();
    let (dark, mid) = tone_colors(b.tone);
    let dark = dark.with_alpha(0.0);
    let mid = mid.with_alpha(0.88 * a);
    let canvas_w = gfx.size().x;
    let half = canvas_w / 2.0;
    // Band opens from the centre.
    let open = (b.age / 0.2).min(1.0);
    let bw = half * open;
    fill_gradient_h(Rect::new(half - bw, y, bw, h), dark, mid);
    fill_gradient_h(Rect::new(half, y, bw, h), mid, dark);
    let gold = theme::TEXT_ACCENT.with_alpha(a);
    fill_gradient_h(Rect::new(half - bw, y, bw, 1.0), gold.with_alpha(0.0), gold);
    fill_gradient_h(Rect::new(half, y, bw, 1.0), gold, gold.with_alpha(0.0));
    fill_gradient_h(
        Rect::new(half - bw, y + h - 1.0, bw, 1.0),
        gold.with_alpha(0.0),
        gold,
    );
    fill_gradient_h(
        Rect::new(half, y + h - 1.0, bw, 1.0),
        gold,
        gold.with_alpha(0.0),
    );
    let title = TextStyle::main(theme::TEXT.with_alpha(a))
        .size(2)
        .shadow(Color::new(0.0, 0.0, 0.0, 0.8 * a));
    let tw = gfx.text_width(&b.title, FontId::Main, 2);
    let side = match b.tone {
        Tone::Player => Some(Side::Player),
        Tone::Ally => Some(Side::Ally),
        Tone::Enemy => Some(Side::Enemy),
        Tone::Neutral | Tone::Good => None,
    };
    let icon_w = if b.icon.is_some() {
        20.
    } else if side.is_some() {
        30.
    } else {
        0.
    };
    let x = ((canvas_w - tw - icon_w) / 2.0).round();
    if let Some(icon) = b.icon {
        draw_icon(ctx, icon, vec2(x, y + 9.0));
    } else if let Some(side) = side {
        insignia::badge(
            ctx.media.texture(insignia::ATLAS).as_ref(),
            side,
            vec2(x + 12., y + 18.),
            28.,
            a,
        );
    }
    gfx.text(&b.title, x + icon_w, y + 2.0, title);
    if let Some(sub) = &b.subtitle {
        gfx.text_aligned(
            sub,
            0.0,
            y + 34.0,
            canvas_w,
            Align::Center,
            TextStyle::small(theme::TEXT_ACCENT.with_alpha(a)).shadow(Color::new(
                0.0,
                0.0,
                0.0,
                0.8 * a,
            )),
        );
    }
}

/// Level up / promotion / new strategy window.
/// `below` puts the window in the lower part of the viewport (the unit it is about stands in
/// the upper part).
pub fn draw_popup(ctx: &Ctx, p: &Popup, state: &BattleState, viewport: Rect, below: bool) {
    let gfx = &ctx.gfx;
    let w = 200.0;
    let h = 26.0 + p.lines.len() as f32 * 14.0 + 6.0;
    let h = h.max(58.0);
    let pop = (p.age / 0.15).min(1.0);
    let y = if below {
        viewport.bottom() - h - 24.0
    } else {
        viewport.y + 24.0
    };
    let r = Rect::new(
        ((gfx.size().x - w) / 2.0).round(),
        (y + (1.0 - pop) * 6.0).round(),
        w,
        h,
    );
    draw_window(r);
    let portrait = p
        .unit
        .and_then(|u| state.units.get(u))
        .and_then(|u| u.portrait.as_deref());
    let tx = if p.unit.is_some() {
        draw_portrait(ctx, portrait, Rect::new(r.x + 6.0, r.y + 6.0, 36.0, 45.0));
        r.x + 48.0
    } else {
        r.x + 10.0
    };
    gfx.text(
        &p.title,
        tx,
        r.y + 5.0,
        TextStyle::main(theme::TEXT_ACCENT).shadow(theme::TEXT_SHADOW),
    );
    for (i, line) in p.lines.iter().enumerate() {
        gfx.text(
            line,
            tx + 2.0,
            r.y + 24.0 + i as f32 * 14.0,
            TextStyle::main(theme::TEXT).shadow(theme::TEXT_SHADOW),
        );
    }
}

/// Small caption naming the action being carried out.
pub fn draw_caption(ctx: &Ctx, s: &str, age: f32, viewport: Rect, bottom: bool) {
    let gfx = &ctx.gfx;
    let a = (age / 0.12).min(1.0);
    let w = gfx.text_width(s, FontId::Main, 1) + 24.0;
    let r = Rect::new(
        ((gfx.size().x - w) / 2.0).round(),
        if bottom {
            viewport.bottom() - 28.0
        } else {
            viewport.y + 6.0
        },
        w.round(),
        22.0,
    );
    draw_window_ex(r, WindowStyle::Normal, 0.95 * a);
    gfx.text_aligned(
        s,
        r.x,
        r.y + 3.0,
        r.w,
        Align::Center,
        TextStyle::main(theme::TEXT.with_alpha(a)).shadow(theme::TEXT_SHADOW),
    );
}

/// Big 승리 / 패배 caption, a little above the middle of the canvas.
pub fn draw_outcome(ctx: &Ctx, victory: bool, age: f32) {
    let gfx = &ctx.gfx;
    let (canvas_w, canvas_h) = (gfx.size().x, gfx.size().y);
    let a = (age / 0.4).min(1.0);
    fill_rect(gfx.screen(), Color::new(0.0, 0.0, 0.0, 0.35 * a));
    let (title, sub, tone) = if victory {
        ("胜 利", "敌军已被击退！", Tone::Good)
    } else {
        ("战 败", "我军败退……", Tone::Enemy)
    };
    let h = 70.0;
    let y = ((canvas_h - h) / 2.0).round() - 10.0;
    let (dark, mid) = tone_colors(tone);
    let half = canvas_w / 2.0;
    let open = (age / 0.3).min(1.0);
    let bw = half * open;
    fill_gradient_h(
        Rect::new(half - bw, y, bw, h),
        dark.with_alpha(0.0),
        mid.with_alpha(0.92),
    );
    fill_gradient_h(
        Rect::new(half, y, bw, h),
        mid.with_alpha(0.92),
        dark.with_alpha(0.0),
    );
    let gold = theme::TEXT_ACCENT;
    fill_gradient_h(Rect::new(half - bw, y, bw, 2.0), gold.with_alpha(0.0), gold);
    fill_gradient_h(Rect::new(half, y, bw, 2.0), gold, gold.with_alpha(0.0));
    fill_gradient_h(
        Rect::new(half - bw, y + h - 2.0, bw, 2.0),
        gold.with_alpha(0.0),
        gold,
    );
    fill_gradient_h(
        Rect::new(half, y + h - 2.0, bw, 2.0),
        gold,
        gold.with_alpha(0.0),
    );
    let title_color = if victory {
        Color::from_hex(0xffe27a)
    } else {
        Color::from_hex(0xffb0a0)
    };
    gfx.text_aligned(
        title,
        0.0,
        y + 4.0,
        canvas_w,
        Align::Center,
        TextStyle::main(title_color.with_alpha(a))
            .size(3)
            .shadow(Color::new(0.0, 0.0, 0.0, 0.85 * a)),
    );
    gfx.text_aligned(
        sub,
        0.0,
        y + 52.0,
        canvas_w,
        Align::Center,
        TextStyle::main(theme::TEXT.with_alpha(a)).shadow(theme::TEXT_SHADOW),
    );
}

/// Commander banner from `gfx/ui/flags.png` (4 frames per side row).
pub fn draw_flag(ctx: &Ctx, at: Vec2, side: Side, time: f64, alpha: f32) {
    let Some(tex) = ctx.media.texture("ui/flags") else {
        return pennant(at + vec2(3., 8.), side_color(side).with_alpha(alpha));
    };
    let row = insignia::flag_row(side);
    let frame = ((time * 6.0).floor() as i64).rem_euclid(4) as f32;
    draw_texture_ex(
        &tex,
        at.x.round(),
        at.y.round(),
        Color::new(1.0, 1.0, 1.0, alpha),
        DrawTextureParams {
            dest_size: Some(vec2(16.0, 16.0)),
            source: Some(Rect::new(
                frame * tex.width() / 4.0,
                row * tex.height() / 3.0,
                tex.width() / 4.0,
                tex.height() / 3.0,
            )),
            ..Default::default()
        },
    );
}

/// Frame of a sprite sheet with a tint (for greyed and fading units).
pub fn draw_frame(
    tex: &Texture2D,
    frame: Vec2,
    cell: (u32, u32),
    pos: Vec2,
    tint: Color,
    scale: f32,
) {
    let src = frame * scale;
    draw_texture_ex(
        tex,
        pos.x.round(),
        pos.y.round(),
        tint,
        DrawTextureParams {
            dest_size: Some(frame),
            source: Some(Rect::new(
                cell.0 as f32 * src.x,
                cell.1 as f32 * src.y,
                src.x,
                src.y,
            )),
            ..Default::default()
        },
    );
}

/// Title card shown when the battle opens: name, location, a thin line, around the middle of
/// the canvas.
pub fn draw_title_card(ctx: &Ctx, name: &str, location: &str, age: f32) {
    let gfx = &ctx.gfx;
    let (canvas_w, canvas_h) = (gfx.size().x, gfx.size().y);
    let a = (age / 0.5).min(1.0) * ((2.6 - age) / 0.4).clamp(0.0, 1.0);
    fill_rect(gfx.screen(), Color::new(0.0, 0.0, 0.02, 0.55 + 0.25 * a));
    let y = (canvas_h / 2.0).round() - 35.0;
    let line_w = 220.0 * (age / 0.6).min(1.0);
    fill_gradient_h(
        Rect::new(canvas_w / 2.0 - line_w, y + 36.0, line_w, 1.0),
        theme::TEXT_ACCENT.with_alpha(0.0),
        theme::TEXT_ACCENT.with_alpha(a),
    );
    fill_gradient_h(
        Rect::new(canvas_w / 2.0, y + 36.0, line_w, 1.0),
        theme::TEXT_ACCENT.with_alpha(a),
        theme::TEXT_ACCENT.with_alpha(0.0),
    );
    gfx.text_aligned(
        name,
        0.0,
        y,
        canvas_w,
        Align::Center,
        TextStyle::main(theme::TEXT.with_alpha(a))
            .size(2)
            .shadow(Color::new(0.0, 0.0, 0.0, 0.8 * a)),
    );
    if !location.is_empty() {
        gfx.text_aligned(
            location,
            0.0,
            y + 42.0,
            canvas_w,
            Align::Center,
            TextStyle::main(theme::TEXT_ACCENT.with_alpha(a)).shadow(theme::TEXT_SHADOW),
        );
    }
}

/// Result window with a heading and sections of lines. Returns its rectangle.
pub fn draw_text_window(
    ctx: &Ctx,
    title: &str,
    sections: &[(String, Vec<(String, Color)>)],
    footer: &str,
) -> Rect {
    let gfx = &ctx.gfx;
    let lines: usize = sections.iter().map(|(_, l)| l.len() + 1).sum();
    let w = 300.0;
    let h = 30.0 + lines as f32 * 15.0 + 22.0;
    let r = Rect::new(
        ((gfx.size().x - w) / 2.0).round(),
        ((gfx.size().y - h) / 2.0).round(),
        w,
        h,
    );
    draw_window(r);
    gfx.text_aligned(
        title,
        r.x,
        r.y + 6.0,
        r.w,
        Align::Center,
        TextStyle::main(theme::TEXT_ACCENT).shadow(theme::TEXT_SHADOW),
    );
    crate::ui::window::draw_divider(r.x + 8.0, r.y + 24.0, r.w - 16.0);
    let mut y = r.y + 30.0;
    for (heading, lines) in sections {
        gfx.text(
            heading,
            r.x + 12.0,
            y,
            TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW),
        );
        y += 15.0;
        for (line, color) in lines {
            gfx.text(
                line,
                r.x + 22.0,
                y - 2.0,
                TextStyle::main(*color).shadow(theme::TEXT_SHADOW),
            );
            y += 15.0;
        }
    }
    gfx.text_aligned(
        footer,
        r.x,
        r.bottom() - 17.0,
        r.w - 10.0,
        Align::Right,
        TextStyle::small(theme::TEXT_DISABLED),
    );
    r
}

/// Small triangle: pointing up (advantage) or down (disadvantage).
pub fn draw_affinity_arrow(at: Vec2, up: bool) {
    let (c, pts) = if up {
        (
            Color::from_hex(0x7cf08c),
            [
                vec2(at.x, at.y + 7.0),
                vec2(at.x + 8.0, at.y + 7.0),
                vec2(at.x + 4.0, at.y),
            ],
        )
    } else {
        (
            Color::from_hex(0xff7a6a),
            [
                vec2(at.x, at.y),
                vec2(at.x + 8.0, at.y),
                vec2(at.x + 4.0, at.y + 7.0),
            ],
        )
    };
    draw_triangle(pts[0], pts[1], pts[2], c);
}

/// Twinkle in the top-right corner of an untaken treasure's `tile` pixel tile.
pub fn draw_twinkle(tile_screen: Vec2, tile: f32, time: f64) {
    let k = ((time * 2.0).sin() as f32 * 0.5 + 0.5) * 0.8 + 0.2;
    let c = Color::from_hex(0xfff3b0).with_alpha(k);
    let x = tile_screen.x + tile - 4.0;
    let y = tile_screen.y + 2.0;
    fill_rect(Rect::new(x, y - 2.0, 1.0, 5.0), c);
    fill_rect(Rect::new(x - 2.0, y, 5.0, 1.0), c);
}
