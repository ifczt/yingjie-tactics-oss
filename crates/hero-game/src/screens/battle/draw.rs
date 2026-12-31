//! Drawing of the battle screen: map, range highlights, units, effects, info panels,
//! forecasts, menus and the battle menu windows. `Screen::draw` in the parent module decides
//! what is shown when; the pieces live here.

use super::*;

impl BattleScreen {
    pub(super) fn faces_left(&self, v: &anim::UnitView) -> bool {
        use hero_core::geom::Dir;
        // 斜射时逻辑方向可能是上/下。车头与出石点以实际靶心为准。
        if let Some(swing) = v.swing.filter(|s| s.weapon.projectile()) {
            let dx = swing.target.x - (v.pos.x + 0.5);
            if dx.abs() > 0.01 {
                return dx < 0.;
            }
        }
        // The HD combat sheets are side views. For a north/south move
        // keep the unit facing the opposing line instead of mirroring by faction.
        match v.facing {
            Dir::Left => true,
            Dir::Right => false,
            _ => self
                .scene
                .views
                .iter()
                .filter(|a| {
                    a.visible
                        && (a.side == Side::Enemy) != (v.side == Side::Enemy)
                        && (a.pos.x - v.pos.x).abs() > 0.05
                })
                .min_by(|a, b| {
                    a.pos
                        .distance_squared(v.pos)
                        .total_cmp(&b.pos.distance_squared(v.pos))
                })
                .map_or(v.side != Side::Enemy, |a| a.pos.x < v.pos.x),
        }
    }
    pub(super) fn draw_map(&self, ctx: &Ctx) {
        let lights = self.prepare_lights(ctx);
        if let Some(material) = &ctx.gfx.unit_light {
            gl_use_material(material);
        }
        let tileset = self.meta.tileset.as_ref();
        let atlas = tileset.and_then(|ts| ctx.media.texture(&ts.texture));
        self.map.draw(
            self.camera.to_screen(Vec2::ZERO),
            &self.state.map,
            tileset,
            atlas.as_ref(),
            ctx.time,
        );
        // Tiles whose terrain an event changed, with their own picture.
        let tile = self.tile();
        for m in &self.shown_tiles {
            if m.image == "hazard_fire" {
                // The pack has no standalone hazard_fire tile. Cycle the supplied fire strip.
                if let Some(tex) = ctx.media.texture("fx/fire") {
                    let cell = ((ctx.time * 12.) as u32 % 8, 0);
                    hud::draw_frame(
                        &tex,
                        vec2(tile, tile),
                        cell,
                        self.camera.tile_screen(m.pos),
                        WHITE,
                        tex.height() / tile,
                    );
                }
            } else if let Some(texture) = ctx.media.texture(&format!("maps/{}", m.image)) {
                let at = self.camera.tile_screen(m.pos);
                draw_texture_ex(
                    &texture,
                    at.x.round(),
                    (at.y + tile - tile * texture.height() / texture.width()).round(),
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(tile, tile * texture.height() / texture.width())),
                        ..Default::default()
                    },
                );
            }
        }
        gl_use_default_material();
        self.draw_shadows(ctx, &lights);
        // Untaken treasures twinkle.
        for (i, t) in self.def().treasures.iter().enumerate() {
            if !self.state.treasures_taken.get(i).copied().unwrap_or(false) {
                hud::draw_twinkle(self.camera.tile_screen(t.pos), self.tile(), ctx.time);
            }
        }
    }

    /// Tiles an enemy could attack next phase (D25 X4), under the other highlights.
    pub(super) fn draw_danger(&self) {
        let Some((_, tiles)) = &self.danger else {
            return;
        };
        let tile = self.tile();
        let vp = self.camera.viewport;
        for p in tiles {
            let at = self.camera.tile_screen(*p);
            if at.x + tile < vp.x || at.y + tile < vp.y || at.x > vp.right() || at.y > vp.bottom() {
                continue;
            }
            hud::draw_danger_tile(at, tile);
        }
    }

    pub(super) fn draw_highlights(&self, ctx: &Ctx) {
        let t = ctx.time;
        let tile = self.tile();
        let hl =
            |p: Pos, c: Color| hud::draw_tile_highlight(self.camera.tile_screen(p), tile, c, t);
        let centre = vec2(tile, tile) / 2.0;
        let targets = [(true, theme::TEXT_GOOD), (false, theme::TEXT_ACCENT)]
            .into_iter()
            .filter_map(|(beacon, color)| {
                self.field_target(beacon).map(|(a, b, _, _)| (a, b, color))
            })
            .chain(
                self.maicheng_exits()
                    .map(|(pos, _, color)| (pos, pos, color)),
            );
        for (start, end, color) in targets {
            for y in start.y.min(end.y)..=start.y.max(end.y) {
                for x in start.x.min(end.x)..=start.x.max(end.x) {
                    let p = Pos::new(x, y);
                    hl(p, color.with_alpha(0.36));
                    let at = self.camera.tile_screen(p);
                    draw_rectangle_lines(at.x, at.y, tile, tile, 2., color);
                }
            }
        }
        match &self.ui.mode {
            Mode::Move { range, reach, unit } | Mode::Inspect { range, reach, unit } => {
                let own = matches!(self.ui.mode, Mode::Move { .. });
                let move_color = if own {
                    hud::MOVE_COLOR
                } else {
                    hud::MOVE_COLOR.with_alpha(0.26)
                };
                for p in range.tiles.keys() {
                    hl(*p, move_color);
                }
                for p in reach {
                    hl(*p, hud::REACH_COLOR);
                }
                // Path preview to the cursor.
                if own && self.cursor != self.state.units[*unit].pos {
                    if let Some(path) = range.path_to(self.cursor) {
                        for w in path.windows(2) {
                            let a = self.camera.tile_screen(w[0]) + centre;
                            let b = self.camera.tile_screen(w[1]) + centre;
                            draw_line(a.x, a.y, b.x, b.y, 3.0, Color::new(1.0, 0.9, 0.4, 0.85));
                        }
                        let end = self.camera.tile_screen(self.cursor) + centre;
                        draw_circle(end.x, end.y, 3.0, Color::new(1.0, 0.9, 0.4, 0.95));
                    }
                }
            }
            Mode::Attack { unit, targets, .. } => {
                let pos = self.state.units[*unit].pos;
                for p in self.state.attack_tiles(&self.pack, *unit, pos) {
                    hl(p, hud::REACH_COLOR);
                }
                for &u in targets {
                    hl(self.state.units[u].pos, hud::TARGET_COLOR);
                }
            }
            Mode::Aim {
                unit, list, index, ..
            } => {
                let e = &list[*index];
                if let Ok(aims) = &e.aims {
                    for p in aims {
                        hl(*p, hud::AIM_COLOR);
                    }
                    if aims.contains(&self.cursor) {
                        let caster = self.state.units[*unit].pos;
                        for p in player::area_tiles(&self.pack, &e.id, caster, self.cursor) {
                            if self.state.map.in_bounds(p) {
                                hl(p, hud::AREA_COLOR);
                            }
                        }
                    }
                }
            }
            Mode::ItemTarget { list, index, .. } => {
                if let Ok(targets) = &list[*index].targets {
                    for &u in targets {
                        hl(self.state.units[u].pos, hud::ITEM_COLOR);
                    }
                }
            }
            _ => {}
        }
    }

    pub(super) fn trio_art(
        &self,
        caster: UnitId,
        skill: crate::performance::Skill,
    ) -> Option<crate::performance::magic::trio::TrioArt> {
        let class = self.pack.class(&self.scene.views[caster].class)?;
        skill.trio_art(class)
    }

    pub(super) fn draw_units(&self, ctx: &Ctx) {
        self.draw_formation(ctx, true);
    }

    pub(super) fn draw_formation(&self, ctx: &Ctx, adornments: bool) {
        if !self.meta.units_loaded() {
            return;
        }
        let mut order: Vec<usize> = (0..self.scene.views.len())
            .filter(|&i| self.scene.views[i].visible)
            .collect();
        order.sort_by(|&a, &b| {
            let (va, vb) = (&self.scene.views[a], &self.scene.views[b]);
            (va.pos.y + va.offset.y)
                .total_cmp(&(vb.pos.y + vb.offset.y))
                .then(a.cmp(&b))
        });
        let default_sprite = sprites::SpriteDef::default();
        let insignia = ctx.media.texture(insignia::ATLAS);
        let trim = ranks::Items {
            banners: ctx.media.texture(ranks::BANNERS),
            cloaks: ctx.media.texture(ranks::CLOAKS),
        };
        let mut badges = Vec::with_capacity(order.len());
        let tile = self.tile();
        let canvas = ctx.gfx.size();
        // Units whose tile is this far outside the canvas cannot show (sprites overhang their
        // tile mostly upwards and sideways).
        let (before, after) = (2.5 * tile, 1.5 * tile);
        for (rank, &i) in order.iter().enumerate() {
            let v = &self.scene.views[i];
            let u = &self.state.units[i];
            let ground = self.camera.map_to_screen(v.pos + v.offset);
            let screen = ground + Vec2::Y * tile * (v.fall * 0.11 - v.lift);
            let footpoint = ground + vec2(tile * 0.5, tile - 1.);
            let mut contact = 0.;
            if let Some(r) = v.reaction {
                let t = v.pose_time;
                contact = (1. - crate::performance::ease(t / 0.13))
                    * if r.special { 1. } else { 0.44 + 0.31 * r.force };
                // 踏地时才起尘。尘点留在落脚处，不随后仰回弹一起滑回格心。
                let plant = r.plant(v.knocked.is_some());
                let shift = v.recoil(r, plant).0;
                let at = footpoint + (shift - v.offset) * tile;
                crate::performance::dust(at, tile, r.direction, t - plant, r.force);
                r.skid(&ctx.gfx.contact_mask, at, tile, t - plant);
                if v.fall > 0. {
                    crate::performance::dust(footpoint, tile, r.direction, v.fall * 0.39, 1.);
                }
            }
            if let Some(swing) = v.swing {
                let dir = (swing.target - v.pos - Vec2::splat(0.5)).normalize_or_zero();
                if !swing.weapon.projectile() {
                    let launch = 0.154;
                    let at = footpoint + (swing.step(dir, launch) - v.offset) * tile;
                    let weight = if swing.heavy { 0.84 } else { 0.52 };
                    crate::performance::dust(at, tile, dir, v.pose_time - launch, weight);
                }
            }
            if screen.x < -before
                || screen.x > canvas.x + after
                || screen.y < -before
                || screen.y > canvas.y + after
            {
                continue;
            }
            let art = self.field_art(i, &ctx.models);
            // 旧图标的武将通配符不能覆盖当前兵种（如曹操转职后的车组）。
            let sprite = self.unit_sprite(
                u.officer.as_deref().filter(|_| !art.troop()),
                &v.class,
                v.confused,
            );
            let left = self.faces_left(v);
            let mut lean = v.combat_lean(left);
            let troop = if art.named.is_none() {
                troops::sheet(art.troop_sprite(), v.side).and_then(|key| ctx.media.texture(&key))
            } else {
                None
            };
            if let Some(dir) = v.knocked.filter(|_| troop.is_none()) {
                let t = v.pose_time;
                let side = if dir.x.abs() > 0.12 {
                    dir.x
                } else {
                    dir.y * 0.64
                };
                lean += side
                    * (0.56 * crate::performance::ease((t - 0.09) / 0.18)
                        - 0.072 * crate::performance::pulse(t, 0.27, 0.32, 0.40)
                        + 0.36 * v.fall);
            }
            let def = self
                .meta
                .units
                .sprites
                .get(sprite)
                .unwrap_or(&default_sprite);
            let frame = vec2(def.frame[0] as f32, def.frame[1] as f32);
            let origin = sprites::frame_origin(screen, tile, def);
            // Marks above the unit sit relative to the top of its frame.
            let head = origin.y - screen.y;
            let foot = sprites::tile_foot(tile);
            // 接触时只改变颜色。受击姿势、盔甲和兵器轮廓始终可见。
            let flash = contact;
            let grey = if v.acted && v.resting() { 0.5 } else { 1.0 };
            let tint = Color::new(
                grey + (1. - grey) * flash,
                grey * (1. - flash * 0.38),
                (grey + if v.acted { 0.05 } else { 0. }) * (1. - flash * 0.58),
                v.alpha,
            );
            // 腹下遮蔽较宽且柔，贴地的脚跟、马蹄和轮缘各留一层窄影。
            let wide = troops::gait(&v.class) != troops::Gait::Foot;
            let footprint = (1. - v.lift * 2.45).clamp(0., 1.);
            let shade = |offset: f32, w: f32, h: f32, density: f32| {
                let r = vec2(w, h) * tile * footprint;
                draw_texture_ex(
                    &ctx.gfx.contact_mask,
                    footpoint.x + offset * tile - r.x,
                    footpoint.y - 1. - r.y,
                    Color::new(0.055, 0.059, 0.078, density * v.alpha * footprint),
                    DrawTextureParams {
                        dest_size: Some(r * 2.),
                        ..Default::default()
                    },
                );
            };
            // 触刃压前脚，后退压后脚。沿地面分配接触影，双脚离地时仍随高度变淡。
            let (load, side) =
                if let Some(s) = v.swing.filter(|s| s.heavy && !s.weapon.projectile()) {
                    let dir = (s.target - v.pos - Vec2::splat(0.5)).normalize_or_zero();
                    let t = crate::performance::CONTACT;
                    (
                        crate::performance::pulse(v.pose_time, t - 0.057, t, t + 0.155),
                        dir.x,
                    )
                } else if let Some(r) = v.reaction {
                    let plant = r.plant(v.knocked.is_some());
                    (
                        r.shock()
                            * crate::performance::pulse(
                                v.pose_time,
                                plant - 0.054,
                                plant + 0.017,
                                plant + 0.18,
                            ),
                        r.direction.x,
                    )
                } else {
                    (0., 0.)
                };
            shade(
                0.052 * side * load,
                if wide { 0.58 } else { 0.43 },
                0.15,
                0.34 + 0.07 * load,
            );
            let gap = if wide { 0.235 } else { 0.122 };
            for sign in [-1., 1.] {
                let density = 0.36 + load * (0.046 + 0.16 * side * sign);
                shade(
                    sign * gap,
                    if wide { 0.226 } else { 0.169 },
                    0.065,
                    density * footprint,
                );
            }
            if v.side == Side::Enemy && v.swing.is_some() {
                let glow = crate::performance::pulse(v.pose_time, 0., 0.14, 0.72);
                for (r, color) in [(0.458, 0x7e0809), (0.425, 0xffb647)] {
                    draw_ellipse_lines(
                        footpoint.x,
                        footpoint.y - 1.,
                        tile * r,
                        tile * r * 0.33,
                        0.,
                        tile * 0.041,
                        Color::from_hex(color).with_alpha(glow),
                    );
                }
            }
            if adornments {
                trim.draw(
                    &art,
                    v,
                    footpoint - Vec2::Y * tile * v.lift,
                    tile,
                    left,
                    lean,
                    tint,
                );
            }
            if art
                .officer
                .is_some_and(|h| self.draw_officer(ctx, i, h, art.tier, screen, tint, left, lean))
            {
                // 状态、阵营标记和血条在下方统一绘制。
            } else if let Some(member) = art.named {
                use crate::performance::{Act, Frame};
                let class = art.sprite;
                let walk = v.pose == sprites::Pose::Walk;
                let walking = walk
                    .then(|| ctx.models.walk(member, class))
                    .flatten()
                    .and_then(|k| ctx.media.texture(&k));
                let separate = walking.is_some();
                let texture =
                    walking.or_else(|| ctx.media.texture(&ctx.models.field(member, class)));
                if let Some(tex) = texture {
                    let hero = art.legacy_hero();
                    let time = if v.pose == sprites::Pose::Idle {
                        v.rest_time
                    } else {
                        v.pose_time
                    };
                    let act = match v.pose {
                        sprites::Pose::Idle => Act::Rest,
                        sprites::Pose::Walk => Act::Walk,
                        sprites::Pose::Hurt => Act::Hurt,
                        sprites::Pose::Attack if v.casting || v.special.is_some() => Act::Skill,
                        sprites::Pose::Attack => Act::Attack,
                    };
                    let beat = if walk {
                        (v.stride * 4.) as usize
                    } else {
                        v.pose_frame
                    };
                    let pose = if (act == Act::Attack && time > 0.68)
                        || (act == Act::Hurt && time > 0.43)
                    {
                        sprites::Pose::Idle
                    } else {
                        v.pose
                    };
                    let src = sprites::named_frame(tex.width(), tex.height(), separate, pose, beat);
                    let width = tile * 1.06;
                    let dest = Rect::new(
                        screen.x + (tile - width) / 2.,
                        screen.y + tile - width,
                        width,
                        width,
                    );
                    let animated =
                        hero.and_then(|h| ctx.media.texture(h.sheet(true)).map(|tex| (h, tex)));
                    if let Some((hero, tex)) = animated {
                        hero.draw(Frame {
                            tex: &tex,
                            feet: screen + vec2(tile * 0.5, tile - 0.6),
                            lean,
                            height: tile * 1.01,
                            flip: left,
                            field: true,
                            back: false,
                            act,
                            time,
                            tint,
                        });
                    } else {
                        draw_texture_ex(
                            &tex,
                            dest.x,
                            dest.y,
                            tint,
                            DrawTextureParams {
                                source: Some(src),
                                dest_size: Some(dest.size()),
                                flip_x: left,
                                rotation: lean,
                                pivot: Some(footpoint),
                                ..Default::default()
                            },
                        );
                    }
                }
            } else if !troop.as_ref().is_some_and(|tex| {
                troops::Soldier {
                    view: v,
                    feet: footpoint - Vec2::Y * tile * v.lift,
                    tile,
                    tint,
                    left,
                    lean,
                    id: i,
                    promoted: art.tier > 1,
                }
                .draw(art.troop_sprite(), tex, ctx.gfx.unit_light.as_ref())
            }) {
                let key = self.sheet(sprite, v.side);
                match key.map(|k| (k, ctx.media.texture_state(k))) {
                    Some((k, AssetState::Ready)) => {
                        if let Some(tex) = ctx.media.texture(k) {
                            let row = sprites::pose_row(v.pose, ctx.time + i as f64 * 0.37);
                            let cell = frame * (tex.width() / (4. * frame.x));
                            let src = Rect::new(
                                sprites::facing_column(v.facing) as f32 * cell.x,
                                row as f32 * cell.y,
                                cell.x,
                                cell.y,
                            );
                            draw_texture_ex(
                                &tex,
                                origin.x,
                                origin.y,
                                tint,
                                DrawTextureParams {
                                    source: Some(src),
                                    dest_size: Some(frame),
                                    rotation: lean,
                                    pivot: Some(footpoint),
                                    ..Default::default()
                                },
                            );
                        }
                    }
                    Some((_, AssetState::Loading)) => {}
                    _ => draw_placeholder(
                        Rect::new(screen.x + 2.0, screen.y + 1.0, tile - 4.0, tile - 2.0),
                        sprite,
                    ),
                }
            }
            // Bring the unit marks back as the cinematic bars retract.
            let marks = match &self.stage {
                Stage::Arrival { age, .. } => {
                    v.alpha * crate::performance::ease((*age - 4.29) / 0.34)
                }
                _ => v.alpha,
            };
            if adornments && marks > 0.05 {
                if u.commander {
                    hud::draw_flag(
                        ctx,
                        screen + vec2(foot.x - 1.0, head - 6.0),
                        v.side,
                        ctx.time + i as f64 * 0.2,
                        marks,
                    );
                }
                if u.lord {
                    hud::draw_crown(ctx, screen + vec2(0.0, head), marks);
                }
                // A confusion sprite of its own (the original mode's) shows it already.
                if v.confused
                    && (!art.troop()
                        || troop.is_some()
                        || !self.meta.units.statuses.contains_key("confused"))
                {
                    hud::draw_confusion(screen + vec2(tile / 2.0, head - 1.0), ctx.time, marks);
                }
                if v.knocked.is_none() {
                    // 队列已按脚底排序。只检查前面紧邻的一排，行军时平滑让开高冠与马背。
                    let mut crowd = 0_f32;
                    for &j in &order[rank + 1..] {
                        let front = &self.scene.views[j];
                        let delta = (front.pos + front.offset) - (v.pos + v.offset);
                        if delta.y > 1.25 {
                            break;
                        }
                        if self.state.units[j].officer.is_some() && front.knocked.is_none() {
                            crowd = crowd.max(insignia::overlap(delta) * front.alpha);
                        }
                    }
                    // 刺击时人物会跨过半个身位。军徽和兵力槽仍指向本格，避免双方叠在一起。
                    let base = if v.swing.is_some() || v.reaction.is_some() {
                        ground - v.offset * tile
                    } else {
                        ground
                    };
                    insignia::unit_bar(insignia.as_ref(), base, tile, v, marks, crowd);
                    // 武道家的低持剑和双爪落在左下角。徽记靠近槽头，避开刀尖。
                    let s = tile / 32.;
                    let (x, y, size) = if art.sprite == "martial" {
                        (3.5, 1.5 + 2.5 * crowd, 9.)
                    } else {
                        (5.5, 4., 11.)
                    };
                    badges.push((base + vec2(x * s, tile - y * s), v.side, size * s, marks));
                }
            }
        }
        // 兵力槽随队列前后遮挡，避免切掉下一排的冠盔。只将军徽置顶。
        for (at, side, size, alpha) in badges {
            insignia::badge(insignia.as_ref(), side, at, size, alpha);
        }
    }

    // 地面铺色，人物上层只画角标。十字边线、瞄准中心和结算共享战斗坐标。
    pub(super) fn draw_halberd_mark(&self, ctx: &Ctx, above: bool) {
        let Some(center) = self.state.halberd_mark else {
            return;
        };
        if self.state.is_over() || !matches!(self.stage, Stage::Battle) {
            return;
        }
        let tile = self.tile();
        let beat = 0.5 + 0.5 * (ctx.time as f32 * 4.8).sin();
        for pos in self.state.halberd_tiles() {
            let strong = pos == center;
            let at = self.camera.tile_screen(pos);
            let middle = at + Vec2::splat(tile * 0.5);
            if !above {
                let alpha = if strong { 0.62 } else { 0.33 };
                draw_rectangle(
                    at.x,
                    at.y,
                    tile,
                    tile,
                    Color::new(0.72, 0.025, 0.045, alpha + 0.12 * beat),
                );
                draw_rectangle_lines(at.x, at.y, tile, tile, 1.8, Color::from_hex(0xff5934));
                continue;
            }
            let color = if strong { 0xffe491 } else { 0xff9d56 };
            for dir in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                let corner = middle + (dir + dir.perp()) * (tile * 0.5 - 1.6);
                for axis in [dir, dir.perp()] {
                    let p = corner - axis * tile * if strong { 0.30 } else { 0.18 };
                    draw_line(corner.x, corner.y, p.x, p.y, 2.2, Color::from_hex(0x681023));
                    draw_line(corner.x, corner.y, p.x, p.y, 1.1, Color::from_hex(color));
                }
                if strong {
                    let p = middle + dir * tile * (0.44 - 0.055 * beat);
                    let w = dir.perp() * tile * 0.085;
                    draw_triangle(p - w, p + w, p - dir * tile * 0.115, Color::from_hex(color));
                }
            }
        }
    }

    // 借用真实受术者这一帧的造型。影子在底层交错，既不注册单位也不改变站位。
    fn disguise_echoes(&self, ctx: &Ctx, cast: &crate::performance::magic::Cast) {
        let dt = cast.age - cast.skill.contact();
        if !(-0.30..0.61).contains(&dt) {
            return;
        }
        for target in cast.targets.iter().filter(|h| h.landed) {
            let i = target.id as usize;
            let v = &self.scene.views[i];
            if !v.visible {
                continue;
            }
            let art = self.field_art(i, &ctx.models);
            let phase = dt - (target.pos.distance(cast.to) / cast.tile).min(1.5) * 0.034;
            let separate = crate::performance::ease((phase + 0.22) / 0.37);
            let retreat = crate::performance::ease((phase - 0.19) / 0.37);
            let fade = crate::performance::pulse(phase, -0.24, 0.095, 0.54);
            if fade <= 0.01 {
                continue;
            }
            for sign in [-1., 1.] {
                let dx = sign * (0.82 * separate - 0.67 * retreat);
                let dy = 0.108 * sign * (phase * 8.2).cos() - 0.2 * retreat;
                let origin = target.pos + vec2(dx - 0.5, dy - 0.5) * cast.tile;
                let tint = if sign < 0. {
                    Color::new(0.17, 0.89, 1., 0.63 * fade)
                } else {
                    Color::new(1., 0.32, 0.26, 0.62 * fade)
                };
                let left = sign > 0.;
                if let Some(hero) = art.officer {
                    if self.draw_officer(ctx, i, hero, art.tier, origin, tint, left, 0.) {
                        continue;
                    }
                }
                if let Some(tex) = troops::sheet(art.troop_sprite(), v.side)
                    .and_then(|key| ctx.media.texture(&key))
                {
                    let echo = troops::Soldier {
                        view: v,
                        feet: origin + vec2(0.5, 1.) * cast.tile,
                        tile: cast.tile,
                        tint,
                        id: i,
                        promoted: art.tier > 1,
                        lean: 0.,
                        left,
                    };
                    echo.draw(art.troop_sprite(), &tex, None);
                }
            }
        }
    }

    pub(super) fn draw_casts(&self, ctx: &Ctx, ground: bool) {
        self.draw_casts_for(ctx, ground, |i| {
            let art = self.field_art(i, &ctx.models);
            if let Some(h) = art.officer {
                return self.cast_tip(i, h);
            }
            let v = &self.scene.views[i];
            let offset =
                troops::shot_offset(art.troop_sprite(), v, art.tier > 1, self.faces_left(v))?;
            let tip = self
                .camera
                .map_to_screen(v.pos + v.offset + vec2(0.5, 1. - v.lift) + offset)
                - Vec2::Y;
            Some(crate::performance::magic::Trail([tip; 9], tip))
        })
    }

    // 正上方的友军会在凤冠处同时飘出兵力和士气。只让这两行暂时靠侧面，
    // 抬升时再渐渐回到所属格。战场和演武使用同一个位置。
    pub(super) fn float_screen(&self, f: &anim::FloatText) -> Vec2 {
        let p = self.camera.map_to_screen(f.at);
        // 上一排空着时，数字在刀锋上方再让出一点距离，避免压到受击者的头盔。
        if matches!(f.kind, anim::FloatKind::Damage | anim::FloatKind::Hit)
            && p.y > self.camera.viewport.y + self.tile()
            && !self
                .scene
                .views
                .iter()
                .any(|v| v.visible && (v.pos + Vec2::Y).distance_squared(f.at) < 0.65)
        {
            return p - Vec2::Y * self.tile() * 0.16;
        }
        if !matches!(f.kind, anim::FloatKind::Heal | anim::FloatKind::Morale) {
            return p;
        }
        for e in &self.scene.techniques {
            if e.skill == crate::performance::Skill::Rally
                && f.at + vec2(0.5, 1.5) == e.to
                && !matches!(
                    self.trio_art(e.caster, e.skill),
                    Some(crate::performance::magic::trio::TrioArt::Early(_))
                )
            {
                let a = 1. - crate::performance::ease((f.age - 0.32) / 0.36);
                let side = if p.x > self.tile() { -1. } else { 1. };
                return p + Vec2::X * (side * self.tile() * 0.55 * a);
            }
        }
        p
    }

    pub(super) fn draw_casts_for(
        &self,
        ctx: &Ctx,
        ground: bool,
        tip: impl Fn(UnitId) -> Option<crate::performance::magic::Trail>,
    ) {
        use crate::performance::{
            brush::Brush,
            magic::{Cast, Target},
        };
        if self.scene.techniques.is_empty() {
            return;
        }
        let mut b = Brush::new(ctx.gfx.skill_light.as_ref());

        b.seals = ctx.media.texture(crate::performance::brush::FIELD_SEALS);
        for e in &self.scene.techniques {
            let trio = self.trio_art(e.caster, e.skill);
            let custom = trio.is_some_and(|art| art.standalone());
            if custom {
                b.wash = ctx.gfx.skill_wash.clone();
            } else if e.skill.is_sundering() {
                b.wash = ctx.gfx.skill_wash.clone();
                if ground {
                    b.portrait = ctx.media.texture(crate::performance::brush::GUAN_PORTRAIT);
                }
            } else if e.skill.general().is_some_and(|g| g.officer == "li_su") {
                b.letter = ctx.media.texture(crate::performance::brush::LETTER);
            } else if e.skill.general().is_some() {
                b.emblems = ctx.media.texture(crate::performance::brush::EMBLEMS);
            }
            let targets = e
                .recipients
                .iter()
                .map(|&(id, landed)| {
                    let v = &self.scene.views[id];
                    // 波面与事件按原地格计时。击退中的人物位移不改变落点。
                    let offset = if e.skill.is_rockfall()
                        || e.skill.general().is_some()
                        || matches!(
                            e.skill,
                            crate::performance::Skill::Sweep | crate::performance::Skill::Spear
                        ) {
                        Vec2::ZERO
                    } else {
                        v.offset - Vec2::Y * v.lift
                    };
                    Target {
                        pos: self.camera.map_to_screen(v.pos + offset + Vec2::splat(0.5)),
                        landed,
                        id: id as u32,
                    }
                })
                .collect::<Vec<_>>();
            let cast = Cast {
                rank: self.state.mastery(&self.pack, e.caster),
                skill: e.skill,
                from: self.camera.map_to_screen(e.from),
                to: self.camera.map_to_screen(e.to),
                tile: self.tile(),
                age: e.age,
                targets: &targets,
            };
            let trail = if ground { None } else { tip(e.caster) };
            if let Some(art) = trio.filter(|a| a.standalone()) {
                art.bind(&mut b, &ctx.media, e.skill, ground);
                if !ground && cast.skill == crate::performance::Skill::Spear {
                    if let Some(fx) = &ctx.gfx.effekseer {
                        fx.spear_trail(&mut b, &cast, trail, art);
                    }
                }
                art.draw(&cast, &mut b, ground, trail);
                continue;
            }
            b.beast_sheet = e
                .skill
                .beast_sheet(ground)
                .and_then(|(key, cols)| ctx.media.texture(key).map(|tex| (tex, cols)));
            if ground {
                cast.ground(&mut b);
            }
            if let Some(fx) = &ctx.gfx.effekseer {
                fx.draw(&mut b, &cast, ground, trail);
            }
            if ground && cast.skill.is_disguise() {
                b.flush();
                self.disguise_echoes(ctx, &cast);
            }
            if !ground {
                cast.foreground(&mut b, trail);
            }
            if cast.skill == crate::performance::Skill::Sweep {
                cast.azure_dragon(&mut b, ctx.gfx.effekseer.as_ref(), ground);
            }
            if let Some(art) = trio {
                // 将三阶第二专精的纹样放在背景笔触和人物之间。
                art.draw(&cast, &mut b, ground, trail);
            }
        }
        b.flush();
    }

    pub(super) fn draw_fx(&self, ctx: &Ctx) {
        for f in &self.scene.fx {
            let (Some(def), Some(key)) =
                (self.meta.fx.get(&f.key), self.meta.fx_textures.get(&f.key))
            else {
                continue;
            };
            let Some(frame) = def.frame_at(f.age) else {
                continue;
            };
            let Some(tex) = ctx.media.texture(key) else {
                continue;
            };
            let size = vec2(def.frame[0] as f32, def.frame[1] as f32);
            let c = self.camera.map_to_screen(f.center);
            hud::draw_frame(
                &tex,
                size,
                (frame, 0),
                c - size / 2.0,
                WHITE,
                tex.height() / size.y,
            );
        }
        for (i, v) in self.scene.views.iter().enumerate() {
            if let Some(swing) = v.swing {
                if swing.weapon.steel() {
                    self.edge(ctx, i, swing)
                        .draw(v.pose_time, ctx.gfx.skill_light.as_ref());
                    continue;
                }
                let to = self.camera.map_to_screen(swing.target);
                if let Some(fx) = &ctx.gfx.effekseer {
                    if let Some(tips) = self.melee_tips(i, swing) {
                        let from = self.camera.map_to_screen(v.pos + Vec2::splat(0.5));
                        fx.melee(swing.weapon, from, to, self.tile(), v.pose_time, tips);
                        continue;
                    }
                }
                let (origin, launch) = self.swing_origin(ctx, i, swing);
                if let Some(fx) = &ctx.gfx.effekseer {
                    fx.swing(swing, origin, to, self.tile(), v.pose_time, launch);
                }
                swing.draw(origin, to, self.tile(), v.pose_time, launch);
            }
        }
        self.draw_casts(ctx, false);
        for v in &self.scene.views {
            if let Some(hit) = v.reaction {
                let point = self.contact_point(v, hit);
                if !hit.special && hit.weapon.steel() {
                    hit.metal_hit(
                        point,
                        self.tile(),
                        v.pose_time,
                        ctx.gfx.skill_light.as_ref(),
                    );
                    continue;
                }
                hit.glint(point, self.tile(), v.pose_time);
                if let Some(fx) = &ctx.gfx.effekseer {
                    if fx.reaction(hit, point, self.tile(), v.pose_time) {
                        continue;
                    }
                }
                hit.sparks(point, self.tile(), v.pose_time);
            }
        }
        if self.scene.impacts.is_empty() {
            return;
        }
        let mut b = crate::performance::brush::Brush::new(ctx.gfx.skill_light.as_ref());
        for hit in &self.scene.impacts {
            // 分阶突刺已按自身时序绘制命中层。
            if hit.art == crate::performance::impact::ImpactArt::Spear
                && self
                    .trio_art(hit.caster, crate::performance::Skill::Spear)
                    .is_some_and(|art| art.standalone())
            {
                continue;
            }
            let v = &self.scene.views[hit.defender];
            if v.visible {
                let centre = self
                    .camera
                    .map_to_screen(v.pos + v.offset + vec2(0.5, 0.48 - v.lift));
                hit.draw(&mut b, centre, self.tile(), self.scene.impacts.len());
            }
        }
        b.flush();
    }

    /// Unit shown in the info panel: the one under the cursor, else the selected / acting one.
    pub(super) fn panel_unit(&self) -> Option<UnitId> {
        if !self.events.is_idle() {
            return self.events.focus_unit().or(self.ai.map(|a| a.unit));
        }
        self.state.unit_at(self.cursor).or_else(|| self.ui.unit())
    }

    /// Whether the info panels go to the top (the cursor is in the lower half).
    pub(super) fn panels_on_top(&self) -> bool {
        let s = self.camera.tile_screen(self.cursor);
        let vp = self.camera.viewport;
        s.y > vp.y + vp.h * 0.55
    }

    /// Whether the cursor is on something the forecast window describes.
    pub(super) fn has_forecast(&self) -> bool {
        let at = self.cursor;
        match &self.ui.mode {
            Mode::Attack { targets, .. } => {
                self.state.unit_at(at).is_some_and(|t| targets.contains(&t))
            }
            Mode::Aim { list, index, .. } => {
                list[*index].aims.as_ref().is_ok_and(|a| a.contains(&at))
            }
            Mode::ItemTarget { list, index, .. } => {
                match (&list[*index].targets, self.state.unit_at(at)) {
                    (Ok(ts), Some(t)) => ts.contains(&t),
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Unit panel (left) and terrain panel (right) in the band away from the cursor. The
    /// terrain panel gives way to the forecast window when `terrain` is false.
    pub(super) fn draw_panels(&self, ctx: &Ctx, terrain: bool) {
        let top = self.panels_on_top();
        let canvas = ctx.gfx.size();
        let vp = self.camera.viewport;
        let y_unit = if top {
            vp.y + 4.0
        } else {
            canvas.y - hud::UNIT_PANEL.y - 4.0
        };
        let info = self.frame.as_ref().map(|f| super::frame_rect(f.info));
        let unit_at = match info {
            Some(i) => vec2(super::column_x(i, hud::UNIT_PANEL.x, vp, canvas), i.y + 4.0),
            None => vec2(4.0, y_unit),
        };
        if let Some(u) = self.panel_unit() {
            if self.state.units[u].is_active() || self.scene.views[u].visible {
                hud::draw_unit_panel(
                    ctx,
                    unit_at,
                    &self.pack,
                    &self.state,
                    u,
                    &self.scene.views[u],
                );
                let lu = self.state.units[u].is_hulao_boss();
                let signature = self.state.signature(&self.pack, u);
                if (lu || self.state.is_pass_boss(u) || signature.is_some())
                    && self.events.is_idle()
                {
                    let y = unit_at.y + if top { hud::UNIT_PANEL.y + 2. } else { -34. };
                    let r = Rect::new(unit_at.x, y, hud::UNIT_PANEL.x, 32.);
                    draw_window_ex(r, WindowStyle::Normal, 0.96);
                    let (title, hint) = if let Some(s) = signature {
                        let cooldown = self.state.signature_cooldown(u);
                        let tag = if self.state.is_pass_battle()
                            && !self.state.usable_strategies(&self.pack, u).contains(&s.id)
                            && cooldown == 0
                        {
                            "待命".into()
                        } else if cooldown > 0 {
                            format!("冷却 {cooldown} 回合")
                        } else {
                            format!("间隔{}回合", s.signature.as_ref().unwrap().interval)
                        };
                        (
                            format!("{}　{tag}", self.state.skill_title(&self.pack, u, s)),
                            s.desc.as_str(),
                        )
                    } else if lu {
                        let boss = &self.state.units[u];
                        let cd = self.state.signature_cooldown(u);
                        if boss.ai != hero_core::battledef::AiMode::Hold {
                            ("方天画戟".to_owned(), "已出击")
                        } else if self.state.halberd_mark.is_some() {
                            ("无双乱舞".to_owned(), "蓄势待发")
                        } else if cd > 0 {
                            (format!("无双乱舞 · 冷却{cd}"), "镇守桥头")
                        } else {
                            ("无双乱舞".to_owned(), "镇守桥头")
                        }
                    } else {
                        let cooldown = self.state.cleave_cooldown();
                        let tag = if cooldown > 0 {
                            format!("冷却 {cooldown} 回合")
                        } else {
                            "隔回合施放".into()
                        };
                        (
                            format!("裂关斩　直线五格　{tag}"),
                            "前排全伤，后排六成五，士气减十",
                        )
                    };
                    ctx.gfx.text(
                        &title,
                        r.x + 6.,
                        y + 3.,
                        TextStyle::small(theme::TEXT_ACCENT),
                    );
                    ctx.gfx
                        .text(hint, r.x + 6., y + 16., TextStyle::small(theme::TEXT));
                }
            }
        }
        if terrain && self.events.is_idle() && self.state.phase == Side::Player {
            if let Some(t) = self.state.terrain_at(&self.pack, self.cursor) {
                let treasure = self.def().treasures.iter().enumerate().any(|(i, tr)| {
                    tr.pos == self.cursor
                        && !self.state.treasures_taken.get(i).copied().unwrap_or(false)
                });
                let y = if top {
                    vp.y + 4.0
                } else {
                    canvas.y - hud::TERRAIN_PANEL.y - 4.0
                };
                let at = match info {
                    Some(i) => vec2(
                        super::column_x(i, hud::TERRAIN_PANEL.x, vp, canvas),
                        i.y + hud::UNIT_PANEL.y + 8.0,
                    ),
                    None => vec2(canvas.x - hud::TERRAIN_PANEL.x - 4.0, y),
                };
                hud::draw_terrain_panel(ctx, at, t, treasure, !t.cost.is_empty());
            }
        }
    }

    /// Forecast window for the target under the cursor (attack, strategy, item).
    pub(super) fn draw_forecast(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        let Some(unit) = self.ui.unit() else {
            return;
        };
        // Same band as the unit panel, on the right (where the terrain panel would be).
        let top = self.panels_on_top();
        let canvas = gfx.size();
        let vp = self.camera.viewport;
        let info = self.frame.as_ref().map(|f| super::frame_rect(f.info));
        let place = |h: f32, w: f32| match info {
            // Under the unit panel in the battle frame's panel column.
            Some(i) => Rect::new(
                super::column_x(i, w, vp, canvas),
                i.y + hud::UNIT_PANEL.y + 8.0,
                w,
                h,
            ),
            None => {
                let x = canvas.x - w - 4.0;
                let y = if top { vp.y + 4.0 } else { canvas.y - h - 4.0 };
                Rect::new(x, y, w, h)
            }
        };
        let main = TextStyle::main(theme::TEXT).shadow(theme::TEXT_SHADOW);
        let small = TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW);
        let me = &self.state.units[unit];
        match &self.ui.mode {
            Mode::Attack { targets, .. } => {
                let Some(t) = self
                    .state
                    .unit_at(self.cursor)
                    .filter(|t| targets.contains(t))
                else {
                    return;
                };
                let f = self.state.forecast_attack(&self.pack, unit, t);
                let target = &self.state.units[t];
                let lines = text::attack_lines(&f, target.hp);
                let crit = hero_core::career::critical(&me.class);
                let splash = hero_core::gear::splash(me.equip.weapon.as_deref());
                let count = self.state.sweep_targets(unit, t).len();
                let technique = match (crit, splash) {
                    (0, 0) => None,
                    (0, _) => Some(format!("横扫　波及 {count} 人 · 伤害 {splash}%")),
                    (_, 0) => Some(format!(
                        "破阵　{crit}% 暴击 · 伤害 {}",
                        f.damage.saturating_mul(2)
                    )),
                    _ => Some(format!("暴击{crit}%　溅射{count}人 {splash}%")),
                };
                let r = place(if technique.is_some() { 80. } else { 66. }, 188.0);
                draw_window_ex(r, WindowStyle::Normal, 0.96);
                gfx.text(
                    &format!("{} → {}", me.name, target.name),
                    r.x + 8.0,
                    r.y + 4.0,
                    main.color(theme::TEXT_NAME),
                );
                if let Some(label) = technique {
                    gfx.text(&label, r.x + 9., r.y + 62., small.color(theme::TEXT_NAME));
                }
                let dw = gfx.text(
                    &lines.damage,
                    r.x + 10.0,
                    r.y + 20.0,
                    main.color(theme::TEXT_ACCENT),
                );
                if let Some(up) = text::affinity_mark(f.affinity) {
                    hud::draw_affinity_arrow(vec2(r.x + 14.0 + dw, r.y + 25.0), up);
                    gfx.text(
                        if up { "兵种克制" } else { "兵种受克" },
                        r.x + 26.0 + dw,
                        r.y + 22.0,
                        small.color(if up {
                            theme::TEXT_GOOD
                        } else {
                            theme::TEXT_BAD
                        }),
                    );
                }
                // Extended rules: the joint attack bonus already in the damage (D25).
                let joint = self.state.joint_attack_pct(unit, t);
                if joint > 0 {
                    gfx.text_aligned(
                        &format!("夹击 +{joint}%"),
                        r.x,
                        r.y + 22.0,
                        r.w - 8.0,
                        Align::Right,
                        small.color(theme::TEXT_GOOD),
                    );
                }
                gfx.text(
                    &lines.result,
                    r.x + 10.0,
                    r.y + 36.0,
                    small.color(if lines.defeats {
                        theme::TEXT_GOOD
                    } else {
                        theme::TEXT
                    }),
                );
                gfx.text(
                    &lines.counter,
                    r.x + 10.0,
                    r.y + 49.0,
                    small.color(if f.counter.is_some() {
                        theme::TEXT_BAD
                    } else {
                        theme::TEXT_DIM
                    }),
                );
            }
            Mode::Aim { list, index, .. } => {
                let e = &list[*index];
                if !e.aims.as_ref().is_ok_and(|a| a.contains(&self.cursor)) {
                    return;
                }
                let fs = self
                    .state
                    .forecast_strategy(&self.pack, unit, &e.id, self.cursor);
                let shown = fs.len().min(5);
                let r = place(
                    24.0 + shown as f32 * 13.0 + if fs.len() > 5 { 12.0 } else { 0.0 },
                    210.0,
                );
                draw_window_ex(r, WindowStyle::Normal, 0.96);
                gfx.text(
                    &format!("{} · {} (策略 {})", me.name, e.name, e.mp),
                    r.x + 8.0,
                    r.y + 4.0,
                    main.color(theme::TEXT_NAME),
                );
                for (i, f) in fs.iter().take(5).enumerate() {
                    let y = r.y + 20.0 + i as f32 * 13.0;
                    let name = &self.state.units[f.unit].name;
                    gfx.text(
                        name,
                        r.x + 10.0,
                        y,
                        small.color(hud::side_color(self.state.units[f.unit].side)),
                    );
                    gfx.text(
                        &text::strategy_line(f),
                        r.x + 78.0,
                        y,
                        small.color(theme::TEXT),
                    );
                }
                if fs.len() > 5 {
                    gfx.text(
                        &format!("等 {} 支部队", fs.len() - 5),
                        r.x + 10.0,
                        r.y + 20.0 + 5.0 * 13.0,
                        small,
                    );
                }
            }
            Mode::ItemTarget { list, index, .. } => {
                let e = &list[*index];
                let Some(t) = self.state.unit_at(self.cursor) else {
                    return;
                };
                if !e.targets.as_ref().is_ok_and(|ts| ts.contains(&t)) {
                    return;
                }
                let target = &self.state.units[t];
                let r = place(38.0, 188.0);
                draw_window_ex(r, WindowStyle::Normal, 0.96);
                gfx.text(
                    &format!("{} → {}", e.name, target.name),
                    r.x + 8.0,
                    r.y + 4.0,
                    main.color(theme::TEXT_NAME),
                );
                let line = match &e.strategy {
                    Some(s) => {
                        let fs = self
                            .state
                            .forecast_strategy(&self.pack, unit, s, target.pos);
                        fs.iter()
                            .find(|f| f.unit == t)
                            .map_or_else(|| "无效".to_string(), text::strategy_line)
                    }
                    None => item_effect_line(&self.pack, &e.id, target),
                };
                gfx.text(&line, r.x + 10.0, r.y + 20.0, small.color(theme::TEXT));
            }
            _ => {}
        }
    }

    pub(super) fn draw_mode_menu(&self, ctx: &Ctx) {
        let Some((kind, menu)) = &self.mode_menu else {
            return;
        };
        menu.draw(ctx);
        if *kind == MenuKind::Command {
            return;
        }
        // Icons in the tag column and the description of the highlighted row.
        let cursor = menu.cursor();
        let (desc, blocked, icons): (String, Option<&'static str>, Vec<Option<String>>) =
            match &self.ui.mode {
                Mode::Strategies { list, .. } => (
                    list.get(cursor).map_or(String::new(), |e| {
                        let el = text::element_name(e.element.as_deref());
                        if el.is_empty() {
                            e.desc.clone()
                        } else {
                            format!("[{el}] {}", e.desc)
                        }
                    }),
                    list.get(cursor)
                        .and_then(|e| e.aims.as_ref().err().map(|b| b.text())),
                    list.iter()
                        .map(|e| {
                            self.pack
                                .strategy(&e.id)
                                .map(|s| strategy_icon(s).to_string())
                        })
                        .collect(),
                ),
                Mode::Items { list, .. } => (
                    list.get(cursor).map_or(String::new(), |e| e.desc.clone()),
                    list.get(cursor)
                        .and_then(|e| e.targets.as_ref().err().map(|b| b.text())),
                    list.iter()
                        .map(|e| Some(e.icon.clone()).filter(|i| !i.is_empty()))
                        .collect(),
                ),
                _ => return,
            };
        for (i, icon) in icons.iter().enumerate() {
            if let Some(icon) = icon {
                let row = menu.row_rect(i);
                if row.y >= menu.rect().y && row.bottom() <= menu.rect().bottom() {
                    draw_icon(ctx, icon, vec2(row.x + 11.0, row.y));
                }
            }
        }
        let list = menu.rect();
        let lines = ctx.gfx.wrap(&desc, FontId::Small, 1, list.w - 14.0);
        let rows = (lines.len() + usize::from(blocked.is_some())).clamp(1, 5);
        let r = Rect::new(
            list.x,
            list.bottom() + 4.0,
            list.w,
            8.0 + rows as f32 * 12.0,
        );
        draw_window_ex(r, WindowStyle::Panel, 0.96);
        let small = TextStyle::small(theme::TEXT).shadow(theme::TEXT_SHADOW);
        let mut y = r.y + 4.0;
        if let Some(b) = blocked {
            ctx.gfx.text(b, r.x + 7.0, y, small.color(theme::TEXT_BAD));
            y += 12.0;
        }
        let room = ((r.bottom() - 4.0 - y) / 12.0).floor().max(0.0) as usize;
        ctx.gfx
            .text_lines(&lines[..lines.len().min(room)], r.x + 7.0, y, small);
    }

    pub(super) fn draw_panel(&self, ctx: &Ctx) {
        match &self.panel {
            Panel::None => {}
            Panel::Menu(menu) => {
                fill_rect(ctx.gfx.screen(), Color::new(0.0, 0.0, 0.0, 0.25));
                menu.draw(ctx);
            }
            Panel::Units { side, menu, .. } => {
                fill_rect(ctx.gfx.screen(), Color::new(0.0, 0.0, 0.0, 0.3));
                let frame = unit_list_frame(menu.rect());
                draw_window(frame);
                let badges = ctx.media.texture(insignia::ATLAS);
                for (i, s) in UNIT_TABS.iter().enumerate() {
                    let tab = unit_tab_rect(self.camera.viewport, i);
                    let active = s == side;
                    draw_window_ex(
                        tab,
                        if active {
                            WindowStyle::Normal
                        } else {
                            WindowStyle::Panel
                        },
                        1.0,
                    );
                    insignia::badge(
                        badges.as_ref(),
                        *s,
                        vec2(tab.x + 15., tab.center().y),
                        13.,
                        if active { 1. } else { 0.72 },
                    );
                    ctx.gfx.text_aligned(
                        text::side_name(*s),
                        tab.x + 14.,
                        tab.y + 1.0,
                        tab.w - 14.,
                        Align::Center,
                        TextStyle::main(if active {
                            hud::side_color(*s)
                        } else {
                            theme::TEXT_DIM
                        })
                        .shadow(theme::TEXT_SHADOW),
                    );
                }
                menu.draw(ctx);
                ctx.gfx.text_aligned(
                    "←/→ 切换阵营 · Z 跳转 · X 关闭",
                    frame.x,
                    frame.bottom() + 2.0,
                    frame.w,
                    Align::Right,
                    TextStyle::small(theme::TEXT_DIM).shadow(theme::TEXT_SHADOW),
                );
            }
            Panel::Objective => {
                fill_rect(ctx.gfx.screen(), Color::new(0.0, 0.0, 0.0, 0.3));
                self.draw_objective(ctx);
            }
        }
    }
}

/// Icon of a strategy: its element, or its effect for element-less strategies.
fn strategy_icon(s: &hero_core::data::StrategyDef) -> &'static str {
    use hero_core::data::{Effect, StrategyKind};
    match s.element.as_deref() {
        Some("fire") => "fire",
        Some("water") => "water",
        Some("earth") => "earth",
        _ => match s.kind {
            StrategyKind::Heal => "heal",
            _ => {
                if s.effects.iter().any(|e| matches!(e, Effect::Status { .. })) {
                    "confuse"
                } else if s
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::Morale { amount } if *amount < 0))
                {
                    "morale_down"
                } else {
                    "morale_up"
                }
            }
        },
    }
}

/// Forecast of a healing / morale item on `target`.
fn item_effect_line(pack: &Pack, item: &str, target: &hero_core::battle::Unit) -> String {
    use hero_core::data::Effect;
    let Some(d) = pack.item(item) else {
        return String::new();
    };
    let mut parts = Vec::new();
    for e in &d.effects {
        match e {
            Effect::Heal { power } => {
                let h = (*power).min(target.max_hp - target.hp).max(0);
                parts.push(format!("恢复 {h}"));
            }
            Effect::Morale { amount } => {
                let m = (target.morale + amount).clamp(0, 100) - target.morale;
                parts.push(text::morale_text(m));
            }
            _ => {}
        }
    }
    if parts.is_empty() {
        "无效".into()
    } else {
        parts.join(" · ")
    }
}
