//! 转职演出复用战场整身动作、兵阶甲胄和专武刃饰的逐帧装配点。
use super::*;
use hero_core::career::Line;

fn hero(line: Line) -> Officer {
    match line {
        Line::Guan => Officer::Guan,
        Line::Zhang => Officer::Zhang,
        Line::Liu => Officer::Liu,
    }
}

pub(crate) fn sheets(line: Line) -> [&'static str; 5] {
    let (scene, bust) = match line {
        Line::Liu => (
            "remaster/opening/garden_plate",
            "remaster/ending/liu_bei_bust",
        ),
        Line::Guan => (
            "remaster/opening/ridge_plate",
            "remaster/ending/guan_yu_bust",
        ),
        Line::Zhang => (
            "remaster/opening/redcliffs_plate",
            "remaster/ending/zhang_fei_bust",
        ),
    };
    [
        hero(line).sheet(),
        hero(line).field_sheet(2),
        "smith/trim",
        scene,
        bust,
    ]
}

/// 取粒子出生那一帧的真实刃尖，包括各兵阶专属兵器偏移。
pub(crate) fn tip(line: Line, tier: u8, age: f32) -> Vec2 {
    let hero = hero(line);
    let i = frame(age, 1.72, 60);
    let [x, y] = hero.ranked_tip(tier, hero.sheet(), i, false, hero.native().1);
    vec2(x as f32, y as f32)
}

/// 在同一动作格和脚底坐标上按光锋高度揭开新甲，武器刃饰只绘制一次。
pub(crate) fn draw(
    ctx: &Ctx,
    line: Line,
    feet: Vec2,
    tiers: [u8; 2],
    edge: f32,
    scale: f32,
    age: f32,
    figure: Option<&Material>,
) -> Option<[Vec2; 6]> {
    let hero = hero(line);
    let key = hero.sheet();
    let i = frame(age, 1.72, 60);
    let cell = if age < 0. || age >= 1.72 { 0 } else { 120 + i };
    let pos = feet - FEET * scale;
    let base = Rect::new(
        (cell % 12) as f32 * SIZE.x,
        (cell / 12) as f32 * SIZE.y,
        SIZE.x,
        SIZE.y,
    );
    let split = ((edge - pos.y) / scale).clamp(0., SIZE.y);
    for (rank, y, h) in [(tiers[0], 0., split), (tiers[1], split, SIZE.y - split)] {
        if h < 0.01 {
            continue;
        }
        let tex = ctx.media.texture(hero.field_sheet(rank))?;
        let mut src = hero.field_pose(rank, key, cell).map_or(base, |p| p.source);
        src.y += y;
        src.h = h;
        // 换甲上下两段可能来自不同图集，分别传入完整图集的列数和行数。
        let tint = if let Some(mat) = figure {
            let grid = tex.size() / SIZE;
            gl_use_material(mat);
            Color::from_rgba(grid.x as u8, grid.y as u8, 0, 255)
        } else {
            WHITE
        };
        draw_texture_ex(
            &tex,
            pos.x,
            pos.y + y * scale,
            tint,
            DrawTextureParams {
                source: Some(src),
                dest_size: Some(vec2(SIZE.x, h) * scale),
                ..Default::default()
            },
        );
        if figure.is_some() {
            gl_use_default_material();
        }
    }
    let tier = tiers[usize::from(edge < feet.y - 100. * scale)];
    let gear = hero.field_pose(tier, key, cell);
    let weapon = ctx
        .session
        .as_ref()
        .and_then(|s| s.campaign.officer(line.officer()))?
        .equip
        .weapon
        .as_deref();
    if let Some((src, local, angle, size)) = hero.ranked_trim(weapon, key, cell, gear) {
        if let Some(trim) = ctx.media.texture("smith/trim") {
            let extent = src.size() * (size * scale);
            let at = feet + local * scale - extent * 0.5;
            draw_texture_ex(
                &trim,
                at.x,
                at.y,
                WHITE,
                DrawTextureParams {
                    source: Some(src),
                    dest_size: Some(extent),
                    rotation: angle,
                    ..Default::default()
                },
            );
        }
    }

    let track = hero.native().1;
    Some(std::array::from_fn(|j| {
        let [x, y] = hero.ranked_tip(tier, key, i.saturating_sub(j), false, track);
        feet + vec2(x as f32, y as f32) * scale
    }))
}
