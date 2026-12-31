//! 开战时的卷首画与列阵。只改变视图，保留原始格位、伏兵、警戒线与事件。
use super::*;
use crate::gfx::{fill_gradient_h, fill_gradient_v};
use crate::performance::{
    brush::{Brush, GOLD},
    ease,
    particles::noise,
    pulse,
};
use hero_core::geom::Dir;

pub(super) const ART: &str = "heroes/battle_arrival";
const END: f32 = 4.65;
const BREAK: f32 = 1.29;
const HOLD: f32 = 1.0; // Keep the title fully opaque until the board is ready.
const GOLD_INK: Color = Color::new(1., 0.81, 0.47, 1.);
const INK: Color = Color::new(0.025, 0.037, 0.049, 1.);

struct March {
    id: usize,
    start: f32,
    length: f32,
}

pub(super) struct Arrival {
    marches: Vec<March>,
    pub(super) waiting: Vec<String>,
    elapsed: f32,
    axis: Vec2,
    focus: Pos,
    leader: Option<String>,
    region: Rect,
}

fn tile(p: Pos) -> Vec2 {
    vec2(p.x as f32, p.y as f32)
}

impl Arrival {
    pub(super) fn plan(state: &BattleState, pack: &Pack, cursor: Pos) -> Self {
        let mut army = state
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && u.is_active())
            .collect::<Vec<_>>();
        let leader = army
            .iter()
            .find(|u| u.commander)
            .copied()
            .or_else(|| army.iter().find(|u| u.officer.is_some()).copied());
        let center = army.iter().map(|u| tile(u.pos)).sum::<Vec2>() / army.len().max(1) as f32;
        let focus = leader
            .map(|u| u.pos)
            .or_else(|| {
                army.iter()
                    .min_by_key(|u| tile(u.pos).distance_squared(center) as u32)
                    .map(|u| u.pos)
            })
            .unwrap_or(cursor);
        let toward = tile(cursor) - center;
        let axis = if toward.x.abs() >= toward.y.abs() {
            Vec2::X * toward.x.signum()
        } else {
            Vec2::Y * toward.y.signum()
        };
        // 同一纵队共用行进方向，前后排不能互穿。只向身后可通行的地形借位。
        let depth = |p: Pos| tile(p).dot(axis);
        let lane = |p: Pos| tile(p).dot(axis.perp()) as i32;
        army.sort_by_key(|u| (lane(u.pos), depth(u.pos) as i32));
        let rear = army
            .iter()
            .map(|u| depth(u.pos))
            .reduce(f32::min)
            .unwrap_or(0.);
        let front = army
            .iter()
            .map(|u| depth(u.pos))
            .reduce(f32::max)
            .unwrap_or(0.);
        let mut marches = Vec::new();
        let mut previous: Option<(Pos, f32, f32)> = None;
        for u in army {
            let rank = (depth(u.pos) - rear) / (front - rear).max(1.);
            let file = lane(u.pos);
            let line = (file - lane(focus)).unsigned_abs();
            let mut start = 1.36
                + rank * 1.33
                + line.min(6) as f32 * 0.061
                + noise(file.unsigned_abs() + 19) * 0.10;
            let mut length = 0.0_f32;
            for step in 1..=3 {
                let back = u.pos.offset(-step * axis.x as i32, -step * axis.y as i32);
                if state
                    .terrain_at(pack, back)
                    .zip(pack.class(&u.class))
                    .and_then(|(t, c)| t.move_cost(&c.move_type))
                    .is_none()
                    || state
                        .unit_at(back)
                        .is_some_and(|i| state.units[i].side != Side::Enemy)
                {
                    break;
                }
                length = step as f32;
            }
            length = length.min(2.55 + noise(line + 101) * 0.4);
            if let Some((pos, delay, travel)) = previous.filter(|(pos, _, _)| lane(*pos) == file) {
                let gap = depth(u.pos) - depth(pos);
                if gap <= 3. {
                    // 密集的小队同时起步，最多压缩四分之一格的行间距。
                    start = start.min(delay + 0.17 * (gap - 1.));
                    length = length.min(travel + 0.24 + (gap - 1.) * 0.18);
                }
            }
            marches.push(March {
                id: u.id,
                start,
                length,
            });
            previous = Some((u.pos, start, length));
        }
        Self {
            marches,
            waiting: Vec::new(),
            elapsed: 0.,
            axis,
            focus,
            region: Rect::default(),
            leader: leader.map(|u| u.name.clone()),
        }
    }

    // Only cue time pauses. Embers, the cover push-in and the waiting
    // indicator run on elapsed time and never seek backwards on release.
    fn advance(&mut self, age: f32, dt: f32, ready: bool) -> f32 {
        self.elapsed += dt;
        if ready || age >= BREAK {
            age + dt
        } else {
            (age + dt).min(HOLD).max(age)
        }
    }

    fn pose(&self, scene: &mut Scene, state: &BattleState, t: f32) {
        for m in &self.marches {
            let u = &state.units[m.id];
            let v = &mut scene.views[m.id];
            let elapsed = t - m.start;
            let k = ease(elapsed / 1.02);
            let walked = m.length * k;
            v.offset = self.axis * (walked - m.length);
            if k < 1. && m.length > 0. {
                v.facing =
                    Dir::towards(u.pos, u.pos.offset(self.axis.x as i32, self.axis.y as i32));
                v.pose = sprites::Pose::Walk;
                v.pose_time = elapsed.max(0.);
                v.pose_frame = (walked * 1.6) as usize;
                (v.stride, v.pace) = troops::stride(walked, m.length, &v.class);
            } else if v.pose == sprites::Pose::Walk {
                v.sync(u, state.phase);
            }
            v.visible = elapsed > 0.;
            v.alpha = ease(elapsed / 0.28);
        }
    }

    // 从守将近景拉远。用同一镜头采样地图、尘土和部队，最后一帧与常规视口对齐。
    fn track(&mut self, camera: &mut Camera, screen: Vec2, cursor: Pos, t: f32) {
        camera.snap_to(cursor);
        let end = camera.pos() - camera.viewport.point();
        // 只裁切起止两个取景框。逐帧裁切镜头会在抵达地图边缘时突然刹停。
        let pan = ease((t - 1.76) / 2.64);
        let close = screen / 1.92;
        let focus = (tile(self.focus) + Vec2::splat(0.5) - self.axis * 0.87) * camera.tile;
        let start = vec2(
            camera::clamp_axis(focus.x - close.x * 0.5, close.x, camera.map_size.x),
            camera::clamp_axis(focus.y - close.y * 0.5, close.y, camera.map_size.y),
        );
        let size = close.lerp(screen, pan);
        let top_left = start.lerp(end, pan);
        // 相机负责剔除屏外对象，缩放视口补足像素取整的余量。
        camera.set_pos(top_left + camera.viewport.point());
        let local = camera.to_screen(top_left);
        self.region = Rect::new(local.x, local.y, size.x, size.y);
    }

    fn footprints(&self, screen: &BattleScreen, t: f32) {
        let size = screen.tile();
        for m in &self.marches {
            let v = &screen.scene.views[m.id];
            if !v.visible {
                continue;
            }
            let foot = screen.camera.map_to_screen(v.pos + vec2(0.5, 0.96));
            let local = t - m.start;
            for step in [0.36, 0.65, 0.96] {
                if m.length < 0.2 {
                    continue;
                }
                let at = foot - self.axis * size * m.length * (1. - ease(step / 1.02));
                crate::performance::dust(at, size, self.axis, local - step, 0.82);
            }
            let settle = pulse(local, 0.85, 1.03, 1.43);
            if settle > 0. {
                draw_ellipse_lines(
                    foot.x,
                    foot.y,
                    size * 0.41,
                    size * 0.14,
                    0.,
                    size * 0.026,
                    GOLD_INK.with_alpha(0.78 * settle),
                );
            }
        }
    }
}

impl BattleScreen {
    pub(super) fn update_arrival(&mut self, ctx: &mut Ctx) {
        let Stage::Arrival { age, plan, skip } = &mut self.stage else {
            return;
        };
        let old = *age;
        // 只等待本场画面，后续音轨或其他屏幕的预读不阻塞开战。
        plan.waiting
            .retain(|key| ctx.media.texture_state(key) == AssetState::Loading);
        let ready = self.map.is_built() && self.meta.units_loaded() && plan.waiting.is_empty();
        *age = plan.advance(old, ctx.dt, ready);
        if old > 0.3 && (ctx.input.confirm() || ctx.input.cancel()) {
            *skip = true;
            ctx.input.consume();
        }
        let t = *age;
        if ready && (*skip || t >= END) {
            self.finish_arrival();
            ctx.input.consume();
            ctx.sfx(sfx::CONFIRM);
            return;
        }
        for (beat, key) in [
            (0.17, "arrival_drum"),
            (1.25, "blade_wind"),
            (1.68, "arrival_drum"),
            (1.94, "step_cavalry"),
            (2.29, sfx::STEP),
            (2.57, "step_cavalry"),
            (2.90, sfx::STEP),
            (3.24, "boot_dust"),
            (3.56, "arrival_drum"),
        ] {
            if old < beat && beat <= t && (beat < BREAK || !plan.marches.is_empty()) {
                ctx.sfx(key);
            }
        }
        if t >= BREAK {
            plan.pose(&mut self.scene, &self.state, t);
            plan.track(&mut self.camera, ctx.gfx.size(), self.cursor, t);
        }
        if old < 0.26 && t >= 0.26 {
            self.warm_orders(&ctx.gfx);
        }
    }

    fn finish_arrival(&mut self) {
        self.scene.sync(&self.state);
        self.camera.snap_to(self.cursor);
        self.camera.set_shake(Vec2::ZERO);
        self.stage = Stage::Objective;
    }

    pub(super) fn draw_arrival(&self, ctx: &Ctx, t: f32, plan: &Arrival) {
        let r = ctx.gfx.screen();
        let (w, h) = (r.w, r.h);
        let hint_y = h - h * 0.044;
        fill_rect(r, INK);
        if t >= BREAK {
            ctx.gfx.canvas.begin_region(plan.region);
            self.draw_map(ctx);
            plan.footprints(self, t);
            self.draw_units(ctx);
            ctx.gfx.canvas.begin();
            let veil = 1. - ease((t - 4.03) / 0.60);
            let shade = INK.with_alpha(0.88 * veil);
            fill_gradient_v(Rect::new(0., 0., w, h * 0.32), shade, INK.with_alpha(0.));
            fill_gradient_v(
                Rect::new(0., h * 0.64, w, h * 0.36),
                INK.with_alpha(0.),
                shade,
            );
            let bar = h * 0.088 * veil;
            draw_rectangle(0., 0., w, bar, INK);
            draw_rectangle(0., h - bar, w, bar, INK);
            fill_rect(
                r,
                Color::new(0., 0., 0.02, 0.45 * ease((t - 4.34) / (END - 4.34))),
            );
            if veil > 0. {
                let enemy = t < 3.58;
                let a = (pulse(t, 1.79, 2.14, 3.58) + pulse(t, 3.58, 3.85, 4.35)).min(veil);
                let x = 18. + (1. - a) * 9.;
                let side = if enemy { Side::Enemy } else { Side::Player };
                hud::pennant(vec2(x, hint_y), hud::side_color(side).with_alpha(a));
                let label = if enemy {
                    "敌军列阵"
                } else {
                    "我军就位"
                };
                let width = ctx.gfx.text(
                    label,
                    x + 15.,
                    hint_y - 8.,
                    TextStyle::main(GOLD_INK.with_alpha(a)),
                );
                if let Some(name) = plan.leader.as_ref().filter(|_| enemy) {
                    let left = x + width + 26.;
                    draw_poly(left, hint_y, 4, 1.6, 0., GOLD_INK.with_alpha(0.75 * a));
                    ctx.gfx.text(
                        &format!("主将  {name}"),
                        left + 10.,
                        hint_y - 6.,
                        TextStyle::small(theme::TEXT.with_alpha(a)),
                    );
                }
                let progress = (t - BREAK) / (END - BREAK);
                fill_gradient_h(
                    Rect::new(0., h - bar, w * progress, 0.8),
                    GOLD_INK.with_alpha(0.15 * veil),
                    GOLD_INK.with_alpha(veil),
                );
                draw_poly(w * progress, h - bar, 4, 1.8, 0., GOLD_INK.with_alpha(veil));
            }
        }
        if t < BREAK + 0.69 {
            cover(ctx, &self.def().name, t, plan.elapsed);
        }
        let a = ease((t - 0.30) / 0.22) * (1. - ease((t - 4.0) / 0.24));
        if a > 0. {
            let pending = t <= HOLD
                && (plan.elapsed > HOLD + 0.12
                    || matches!(self.stage, Stage::Arrival { skip: true, .. }));
            let label = if pending { "整军中" } else { "点击跳过" };
            ctx.gfx.text_aligned(
                label,
                0.,
                hint_y - 6.,
                w - 37.,
                Align::Right,
                TextStyle::small(theme::TEXT.with_alpha(0.86 * a))
                    .shadow(BLACK.with_alpha(0.62 * a)),
            );
            for i in 0..2 {
                let x = w - 31. + i as f32 * 5.;
                let alpha = a * (0.7 + 0.3 * (plan.elapsed * 6. - i as f32).sin());
                for dy in [-3., 3.] {
                    draw_line(
                        x,
                        hint_y + dy,
                        x + 3.,
                        hint_y,
                        1.1,
                        GOLD_INK.with_alpha(alpha),
                    );
                }
            }
        }
    }
}

fn cover(ctx: &Ctx, name: &str, t: f32, elapsed: f32) {
    let screen = ctx.gfx.screen();
    let (w, h) = (screen.w, screen.h);
    let cut = ease((t - BREAK) / 0.67);
    let center = vec2(w * 0.5, h * 0.37);
    let mut brush = Brush::new(ctx.gfx.skill_light.as_ref());
    if let Some(tex) = ctx.media.texture(ART) {
        let zoom = 1. + 0.055 * ease(elapsed / 2.);
        let scale = (w / tex.width()).max(h / tex.height()) * zoom;
        let offset = (vec2(tex.width(), tex.height()) - screen.size() / scale) * 0.5;
        // 一笔斜扫切开整幅画。纹理的采样坐标始终固定在同一幅构图上。
        let strips = if cut == 0. { 1 } else { 180 };
        for i in 0..strips {
            let f = i as f32 / strips as f32;
            let y = h * f;
            let dy = h / strips as f32;
            let edge = w * (cut * 1.36 - 0.18 + (0.5 - f) * 0.25) + noise(i + 7) * w * 0.034;
            let x = edge.clamp(0., w);
            if x < w {
                draw_texture_ex(
                    &tex,
                    x,
                    y,
                    WHITE,
                    DrawTextureParams {
                        source: Some(Rect::new(
                            offset.x + x / scale,
                            offset.y + y / scale,
                            (w - x) / scale,
                            dy / scale,
                        )),
                        dest_size: Some(vec2(w - x, dy)),
                        ..Default::default()
                    },
                );
            }
            if x > 0. && x < w {
                let at = vec2(x, y);
                let streak = vec2(6. + noise(i + 181) * 49., -1.);
                brush.spark(at, streak, dy * 0.44, 0xed9228, 0.58);
                if i % 3 == 0 {
                    brush.bloom(at, 29., 14., 0xffb346, 0.32);
                }
            }
        }
    } else {
        fill_rect(screen, INK.with_alpha(1. - cut));
    }
    let visible = 1. - ease((t - 1.10) / 0.34);
    let n = name.chars().count().max(1);
    let size = if n > 9 { 2 } else { 3 };
    let gap = (w * 0.8 / n as f32).min(15. * size as f32);
    let span = gap * n as f32;
    let line = center.y + size as f32 * 10.;
    let half = (span * 0.5 + 39.) * ease(t / 0.63);
    for side in [-1., 1.] {
        let mark = vec2(center.x + side * half, line);
        brush.ray(vec2(center.x, line), mark, 0.67, GOLD.1, visible * 0.86);
        brush.glint(
            mark,
            Vec2::X * 19.,
            GOLD.2,
            visible * pulse(t, 0., 0.5, 1.33),
        );
    }
    for j in 0..96 {
        let k = (elapsed * (0.26 + 0.32 * noise(j + 110)) + noise(j + 75)).fract();
        let pos = vec2(w * noise(j + 121) + k * 51. - 27., h * (1.1 - k * 0.91));
        let a = visible * (k * std::f32::consts::PI).sin();
        brush.spark(
            pos,
            vec2(1., -1.7) * noise(j + 5),
            0.23 + noise(j + 30) * 0.74,
            GOLD.2,
            a,
        );
        if j % 6 == 0 {
            brush.bloom(pos, 8., 8., GOLD.1, a * 0.44);
        }
    }
    brush.flush();
    if visible <= 0. {
        return;
    }
    // Rasterize the whole title before the first draw, so the font atlas
    // is uploaded once rather than once per new Chinese glyph.
    ctx.gfx.text_width(name, FontId::Main, size);
    for (i, c) in name.chars().enumerate() {
        let k = ease((t - 0.06 - i as f32 * 0.27 / n as f32) / 0.28);
        let a = k * visible;
        let x = center.x - span / 2. + gap * i as f32;
        let y = center.y - size as f32 * 8. + (1. - k) * 13.;
        let mut buf = [0; 4];
        let glyph = c.encode_utf8(&mut buf);
        let style = TextStyle::main(Color::from_hex(0xffe7af).with_alpha(a)).size(size);
        ctx.gfx.text_aligned(
            glyph,
            x + 0.7,
            y + 1.3,
            gap,
            Align::Center,
            style.color(INK.with_alpha(0.78 * a)),
        );
        ctx.gfx.text_aligned(glyph, x, y, gap, Align::Center, style);
    }
    let a = ease((t - 0.39) / 0.30) * visible;
    // 朱印落在题字右侧，随题字一起退场。
    let stamp = Rect::new(center.x + span * 0.5 + 6., center.y - 14., 16., 29.);
    fill_gradient_v(
        stamp,
        Color::from_hex(0xba3825).with_alpha(a),
        Color::from_hex(0x782018).with_alpha(a),
    );
    let ivory = Color::from_hex(0xffdfae).with_alpha(a);
    crate::gfx::stroke_rect(
        crate::ui::window::inset(stamp, 1.),
        ivory.with_alpha(0.65 * a),
    );
    for (i, c) in ["出", "阵"].iter().enumerate() {
        ctx.gfx.text_aligned(
            c,
            stamp.x,
            stamp.y + 2. + 12. * i as f32,
            stamp.w,
            Align::Center,
            TextStyle::small(ivory),
        );
    }
    draw_poly(center.x, line, 4, 4.4, 0., INK.with_alpha(a));
    draw_poly(center.x, line, 4, 2.7, 0., GOLD_INK.with_alpha(a));
}

#[cfg(test)]
mod tests {
    use super::*;
    use hero_core::{battle::UnitState, campaign::CampaignState, pack::DirSource};

    #[test]
    fn a_slow_load_keeps_the_cover_alive_without_skipping_the_wipe() {
        let (pack, state) = super::super::testutil::sishui();
        let mut plan = Arrival::plan(&state, &pack, Pos::new(0, 0));
        let mut t = 0.;
        for _ in 0..180 {
            t = plan.advance(t, 1. / 60., false);
        }
        assert_eq!(t, HOLD);
        assert!((plan.elapsed - 3.).abs() < 0.001);
        assert!(plan.advance(t, 1. / 60., true) < BREAK);
        assert!(plan.advance(BREAK, 1. / 60., false) > BREAK);
    }

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn entry_and_skip_preserve_the_board_and_hidden_units() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let pack = Rc::new(Pack::load(&DirSource { root }).unwrap());
        let canvas = vec2(640., 360.);
        for (id, axis) in [("c0_s0_b5", Vec2::X), ("c0_s0_b7", Vec2::Y)] {
            let mut state =
                BattleState::new(&pack, id, &CampaignState::new_game(&pack), 7).unwrap();
            let hidden = state
                .units
                .iter()
                .find(|u| u.side == Side::Enemy && !u.commander)
                .unwrap()
                .id;
            state.units[hidden].state = UnitState::Hidden;
            for frame in [55, 140] {
                let mut screen = BattleScreen::new(pack.clone(), state.clone(), true, canvas);
                let initial = screen.camera.clone();
                let Stage::Arrival { plan, .. } = &mut screen.stage else {
                    panic!()
                };
                assert_eq!(plan.axis, axis);
                let mut walking = false;
                for i in 0..=frame {
                    let t = i as f32 / 30.;
                    plan.pose(&mut screen.scene, &screen.state, t);
                    plan.track(&mut screen.camera, canvas, screen.cursor, t);
                    assert!(!screen.scene.views[hidden].visible);
                    let mut occupied = Vec::<Vec2>::new();
                    for v in screen.scene.views.iter().filter(|v| v.visible) {
                        let at = v.pos + v.offset;
                        assert!(
                            occupied.iter().all(|p| p.distance(at) >= 0.70),
                            "{id} frame {i} {at}"
                        );
                        occupied.push(at);
                        walking |= v.offset != Vec2::ZERO;
                    }
                }
                assert!(walking);
                if frame == 140 {
                    assert_eq!(plan.region, Rect::new(0., 0., canvas.x, canvas.y));
                    assert!(screen.scene.views.iter().all(|v| v.offset == Vec2::ZERO));
                }
                screen.finish_arrival();
                assert!(matches!(screen.stage, Stage::Objective));
                assert_eq!(screen.camera, initial);
                for (v, u) in screen.scene.views.iter().zip(&state.units) {
                    assert_eq!(v.visible, u.is_active());
                    assert_eq!(v.pos, tile(u.pos));
                    assert_eq!(v.offset, Vec2::ZERO);
                    assert_eq!(v.facing, u.facing);
                    assert_eq!(v.alpha, 1.);
                }
            }
        }
    }
}
