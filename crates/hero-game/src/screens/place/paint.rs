use super::*;
use crate::performance::{breath, drill_beat, Act, Frame, Hero, Reaction, CONTACT, TRIO};
pub(super) const DRILL: Rect = Rect {
    x: 428.,
    y: 328.,
    w: 78.,
    h: 22.,
};

use crate::{
    gfx::{Align, FontId, TextStyle},
    ui::hd::*,
};
const FIELD: Rect = Rect {
    x: 12.,
    y: 8.,
    w: 496.,
    h: 310.,
};
const GOLDEN: Color = Color::new(1., 0.82, 0.47, 1.);
const PAPER: Color = Color::new(1., 0.95, 0.82, 1.);
fn label(ctx: &Ctx, text: &str, x: f32, y: f32, w: f32, c: Color) {
    let short = ctx.gfx.elide_middle(text, FontId::Small, 1, w);
    ctx.gfx.text_aligned(
        &short,
        x,
        y,
        w,
        Align::Center,
        TextStyle::small(c).shadow(BLACK),
    );
}
fn button(i: usize) -> Rect {
    Rect::new(
        524. + (i % 2) as f32 * 51.,
        251. + (i / 2) as f32 * 49.,
        47.,
        46.,
    )
}
pub(super) fn button_at(p: Vec2) -> Option<usize> {
    (0..4).find(|&i| button(i).contains(p))
}
fn menu(i: usize) -> Rect {
    Rect::new(198., 92. + i as f32 * 34., 124., 31.)
}
pub(super) fn menu_at(p: Vec2) -> Option<usize> {
    (0..5).find(|&i| menu(i).contains(p))
}
fn diamond(p: Vec2, r: f32, color: Color) {
    let v = vec2(0., r);
    let u = vec2(r * 0.76, 0.);
    draw_triangle(p - v, p - u, p + u, color);
    draw_triangle(p + v, p + u, p - u, color);
}
impl PlaceScreen {
    pub(super) fn hint(&self, ctx: &Ctx) -> String {
        let c = &ctx.session.as_ref().unwrap().campaign;
        if matches!(self.cp.state.map.as_str(), "room 10" | "room 11") {
            let (scale, cap) = hero_core::gear::scale(&self.city().name);
            return format!(
                "{}武器店　{scale}最高 +{cap}　与铁匠交谈可强化，找道具商买卖。",
                self.city().name
            );
        }
        if self.cp.state.map.starts_with("town ")
            && self.city().doors.iter().any(|d| matches!(d.room, 10 | 11))
        {
            let (_, cap) = hero_core::gear::scale(&self.city().name);
            return format!("武器店可强化至 +{cap}　{}", c.objective);
        }
        if c.node == "c0_s0_b4" {
            let pledged = |key| {
                if c.flag(key) > 0 {
                    "已应援"
                } else {
                    "未邀请"
                }
            };
            return format!(
                "交谈邀援　公孙瓒·{}　陶谦·{}　找关羽出战",
                pledged("orig_f0"),
                pledged("orig_f1")
            );
        }
        let mut h = c.objective.clone();
        if !self.stage().door.is_empty() {
            h.push_str("  可前往");
            for d in &self.stage().door {
                if let Some(a) = self.world.room.iter().find(|a| Some(a.id) == d.room) {
                    h.push_str(&a.label)
                }
            }
        }
        if !self.stage().arrive.is_empty() {
            for t in &self.stage().arrive {
                if let Some(city) = self.chapter().city.iter().find(|c| Some(c.index) == t.city) {
                    h.push_str(&format!("  前往{}", city.name))
                }
            }
        }
        if !self.stage().talk.is_empty() {
            let names=self.stage().talk.iter().filter(|t|ctx.pack.as_ref().and_then(|p|p.scene(&t.scene)).is_some_and(|s|s.cmds.iter().any(|v|matches!(v,hero_core::script::Cmd::Stage(t) if t.starts_with("place "))))).filter_map(|t|t.who.as_ref().map(|a|self.name_of(a))).collect::<Vec<_>>();
            if !names.is_empty() {
                h.push_str(&format!("  与{}交谈。", names.join("、")))
            }
        }
        if h.is_empty() {
            h = "点击人物交谈，点击地面移动。".into()
        }
        h
    }
    fn position(&self, a: &Actor) -> Vec2 {
        let at = vec2(a.at[0] as f32, a.at[1] as f32);
        if let Some(m) = self.cp.motion.as_ref().filter(|m| m.who == a.who) {
            let t = if m.script && self.cp.state.map != "campaign" {
                m.time * m.time * (3. - 2. * m.time)
            } else {
                m.time
            };
            return at.lerp(vec2(m.to[0] as f32, m.to[1] as f32), t);
        }
        at
    }
    // One tile is 64 pixels in the source art. The campaign maps scroll around
    // the current actor, and the same transform is inverted for pointer hit tests.
    fn offset(&self) -> Vec2 {
        let s = &self.cp.state;
        if s.map != "campaign" {
            return Vec2::ONE;
        }
        let focus = s
            .follow
            .as_ref()
            .and_then(|k| s.actors.get(k))
            .map(|a| self.position(a))
            .or_else(|| s.view.map(|p| vec2(p[0] as f32, p[1] as f32)))
            .or_else(|| {
                self.cp
                    .motion
                    .as_ref()
                    .and_then(|m| s.actors.get(&m.who))
                    .map(|a| self.position(a))
            })
            .or_else(|| s.actors.get("p0").map(|a| self.position(a)))
            .unwrap_or_else(|| vec2(self.city().map_at[0] as f32, self.city().map_at[1] as f32));
        vec2(0.5, 0.5)
            - (focus - vec2(15.5, 9.5)).clamp(
                Vec2::ZERO,
                vec2(
                    self.roads.walk[0].len() as f32 - 32.,
                    self.roads.walk.len() as f32 - 20.,
                ),
            )
    }
    fn screen(&self, v: Vec2) -> Vec2 {
        vec2(FIELD.x, FIELD.y) + (v + self.offset()) * 15.5
    }
    fn point(&self, p: Tile) -> Vec2 {
        self.screen(vec2(p[0] as f32, p[1] as f32))
    }
    pub(super) fn tile(&self, p: Vec2) -> Option<Tile> {
        if !FIELD.contains(p) {
            return None;
        }
        let q = ((p - vec2(FIELD.x, FIELD.y)) / 15.5 - self.offset()).round();
        Some([q.x as i32, q.y as i32])
    }
    pub(super) fn hit_door(&self, at: Tile, p: Vec2) -> bool {
        let q = self.point(at);
        Rect::new(q.x - 17., q.y - 25., 34., 32.).contains(p)
    }
    pub(super) fn hit_actor(&self, p: Vec2) -> Option<String> {
        if !FIELD.contains(p) {
            return None;
        }
        self.cp
            .state
            .actors
            .values()
            .filter(|a| a.who != "p0")
            .filter_map(|a| {
                let q = self.screen(self.position(a));
                let d = p - q;
                (d.x.abs() < 12. && (-35.0..=4.).contains(&d.y))
                    .then_some(((d + vec2(0., 15.)).length_squared() as i32, a.who.clone()))
            })
            .min()
            .map(|(_, k)| k)
    }
    // Temporary sparring positions only. No script or save coordinates are changed.
    fn rehearsal(&self, a: &Actor) -> Option<(Vec2, u8, Act, f32)> {
        let t = self.drill?;
        let i = match a.who.as_str() {
            "p0" => 0,
            "p1" => 1,
            "p2" => 2,
            _ => return None,
        };
        // Keep the blade in the plane of contact. The spectator and the
        // outgoing attacker change sides on opposite arcs between exchanges.
        let (left, right, watch) = (vec2(11.45, 15.2), vec2(14.65, 15.2), vec2(13., 12.55));
        let stations = [
            [left, right, watch],
            [watch, right, left],
            [right, watch, left],
        ];
        let start = self.position(a);
        let (turn, local) = drill_beat(t);
        let target = (turn + 1) % 3;
        let marks = stations[turn];
        let mut pos = marks[i];
        let ease = |x: f32| {
            let k = x.clamp(0., 1.);
            k * k * (3. - 2. * k)
        };
        let mut other = if i == turn {
            marks[target]
        } else {
            marks[turn]
        };
        let (act, elapsed) = if t < 0.8 {
            other = pos;
            pos = start.lerp(pos, ease(t / 0.8));
            (Act::Walk, t)
        } else if t > 4.9 {
            other = start;
            pos = pos.lerp(start, ease((t - 4.9) / 0.8));
            (Act::Walk, t)
        } else if turn < 2 && local > 0.78 && stations[turn + 1][i] != pos {
            other = stations[turn + 1][i];
            let phase = ease((local - 0.78) / 0.6);
            let arc = (other - pos).perp().normalize_or_zero()
                * (phase * std::f32::consts::PI).sin()
                * 0.96;
            pos = pos.lerp(other, phase) + arc;
            (Act::Walk, local)
        } else if i == turn && (0.0..0.9).contains(&local) {
            let weapon = TRIO[turn].weapon();
            let dir = (other - pos).normalize_or_zero();
            let reach = [3.75, 3.55, 2.35][turn];
            pos += weapon.step(dir, local) * reach;
            (Act::Attack, local)
        } else if i == target && (CONTACT..0.9).contains(&local) {
            let reaction = Reaction {
                weapon: TRIO[turn].weapon(),
                direction: (pos - other).normalize_or_zero(),
                force: [0.47, 0.76, 0.86][turn],
                special: false,
            };
            let (impact, lift) = reaction.stagger(local - CONTACT, false);
            pos += impact * 1.87 - Vec2::Y * lift;
            (Act::Hurt, local - CONTACT)
        } else {
            (Act::Rest, t)
        };
        let tile = |p: Vec2| [(p.x * 100.) as i32, (p.y * 100.) as i32];
        Some((pos, facing(tile(pos), tile(other), a.dir), act, elapsed))
    }
    fn draw_actor(&self, ctx: &Ctx, a: &Actor) {
        let spar = self.rehearsal(a);
        let mut p = self.screen(spar.map_or_else(|| self.position(a), |s| s.0));
        if !FIELD.contains(p) {
            return;
        }
        let key = ctx.models.figure(&a.who, a.figure);
        let motion = self.cp.motion.as_ref().filter(|m| m.who == a.who);
        let dir = motion.map_or(a.dir, |m| facing(m.from, m.to, a.dir));
        let (_, dir, act, time) = spar.unwrap_or((
            Vec2::ZERO,
            dir,
            if motion.is_some() {
                Act::Walk
            } else {
                Act::Rest
            },
            ctx.time as f32,
        ));
        let back = matches!(dir, 0 | 3);
        let hero = Hero::from_model(&key);
        let walking = act == Act::Walk;
        let stride = (time * 4.).fract();
        let step_pose = walking;
        let seat = matches!(
            (self.area().scene.as_str(), a.at),
            ("pmap_00" | "pmap_04", [25, 6])
                | ("pmap_01" | "pmap_05" | "pmap_14", [23, 7])
                | ("pmap_16", [21, 8])
        );
        let seated =
            motion.is_none() && seat && ctx.models.figures.contains(&format!("{key}_seated"));
        if seated {
            p.x += 11.;
        }
        let suffix = if seated {
            "seated"
        } else if step_pose {
            "walk"
        } else {
            "idle"
        };
        let requested = ctx.media.texture(&format!("figures/{key}_{suffix}"));
        let seated = seated && requested.is_some();
        let step_pose = step_pose && requested.is_some();
        let Some(t) = requested.or_else(|| ctx.media.texture(&format!("figures/{key}_idle")))
        else {
            return;
        };
        let cols = if seated {
            (t.width() / 256.).round() as usize
        } else if step_pose {
            4
        } else {
            2
        };
        let w = t.width() / cols as f32;
        let step = if step_pose {
            (stride * 2.) as usize % 2
        } else {
            0
        };
        let i = cols / 2 * back as usize + step;
        let size = if seated {
            vec2(26., 39.)
        } else if self.cp.state.map == "campaign" {
            vec2(20., 25.)
        } else {
            vec2(31., 39.)
        };
        draw_ellipse(
            p.x,
            p.y - 1.,
            size.x * 0.32,
            2.2,
            0.,
            Color::new(0.12, 0.05, 0.02, 0.29),
        );
        let src = Rect::new(w * i as f32, 0., w, t.height());
        let dest = Rect::new(p.x - size.x / 2., p.y - size.y + 2., size.x, size.y);
        let animated = hero
            .filter(|_| !seated && act != Act::Rest)
            .and_then(|h| ctx.media.texture(h.sheet(false)).map(|tex| (h, tex)));
        if act == Act::Rest && !seated {
            // 站立用本人的正背面常态。三英的行走首格已经迈步。
            let id = a
                .who
                .bytes()
                .fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize));
            breath::Breath::new(time, id).draw(breath::CAMP, &t, src, dest, dir < 2, WHITE);
        } else if let Some((hero, tex)) = animated {
            hero.draw(Frame {
                tex: &tex,
                feet: p,
                lean: if act == Act::Hurt {
                    (if dir < 2 { -1. } else { 1. })
                        * 0.13
                        * crate::performance::pulse(time, 0., 0.124, 0.44)
                } else {
                    0.
                },
                height: size.y * 0.96,
                flip: dir < 2,
                field: false,
                back,
                act,
                time,
                tint: WHITE,
            });
        } else {
            draw_texture_ex(
                &t,
                dest.x,
                dest.y,
                WHITE,
                DrawTextureParams {
                    source: Some(src),
                    dest_size: Some(size),
                    flip_x: dir < 2,
                    ..Default::default()
                },
            );
        }
        if self.drama.is_none() && self.drill.is_none() && a.who == "p0" {
            let marker = p - vec2(0., 43. + (ctx.time as f32 * 4.).sin() * 1.5);
            diamond(marker, 5., BLACK);
            diamond(marker, 4., GOLDEN)
        }
    }
    fn hud(&self, ctx: &Ctx) {
        let c = &ctx.session.as_ref().unwrap().campaign;
        let level = c
            .roster
            .iter()
            .find(|o| o.id == "liu_bei")
            .map_or(1, |o| o.level);
        panel(ctx, Rect::new(516., 6., 114., 348.), "window", 12.);
        let face = adjust::FACE;
        if let Some(t) = ctx.media.texture("portraits/liu_bei") {
            fit(&t, face)
        }
        border(ctx, face, "portrait", 9.);
        ctx.gfx.text_aligned(
            if self.unlocked(ctx) {
                "刘备 · 作弊"
            } else {
                "刘备"
            },
            518.,
            144.,
            110.,
            Align::Center,
            TextStyle::main(GOLDEN).shadow(BLACK),
        );
        for (i, (k, v)) in [
            ("金", c.gold.to_string()),
            ("等级", level.to_string()),
            ("地点", self.city().name.clone()),
        ]
        .iter()
        .enumerate()
        {
            let y = 169. + i as f32 * 24.;
            draw_rectangle(525., y, 96., 21., Color::new(0., 0., 0., 0.65));
            ctx.gfx.text(k, 532., y + 4., TextStyle::small(PAPER));
            ctx.gfx.text_aligned(
                v,
                555.,
                y + 4.,
                59.,
                Align::Right,
                TextStyle::small(if i == 0 { GOLDEN } else { PAPER }),
            );
        }
        for (i, (ico, name)) in [
            ("officers", "武将"),
            ("info", "装备"),
            ("map", "目标"),
            ("system", "功能"),
        ]
        .iter()
        .enumerate()
        {
            let r = button(i);
            let hover = ctx.input.pointer().is_some_and(|p| r.contains(p));
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0., 0., 0., 0.58));
            draw_rectangle_lines(
                r.x,
                r.y,
                r.w,
                r.h,
                1.,
                if hover {
                    GOLDEN
                } else {
                    Color::from_hex(0x48331b)
                },
            );
            if let Some(t) = ctx.media.texture(&format!("ui/side_icons/{ico}")) {
                fit(&t, Rect::new(r.x + 9., r.y + 1., 29., 29.))
            }
            label(
                ctx,
                name,
                r.x,
                r.y + 30.,
                r.w,
                if hover { GOLDEN } else { PAPER },
            )
        }
    }
    pub(super) fn paint(&self, ctx: &Ctx) {
        let s = &self.cp.state;
        draw_rectangle(0., 0., 640., 360., Color::from_hex(0x090604));
        if let Some(t) = ctx.media.texture(&format!("bg/{}", self.area().scene)) {
            if s.map == "campaign" {
                let step = vec2(
                    t.width() / self.roads.walk[0].len() as f32,
                    t.height() / self.roads.walk.len() as f32,
                );
                let q = (vec2(0.5, 0.5) - self.offset()) * step;
                draw_texture_ex(
                    &t,
                    FIELD.x,
                    FIELD.y,
                    WHITE,
                    DrawTextureParams {
                        source: Some(Rect::new(q.x, q.y, step.x * 32., step.y * 20.)),
                        dest_size: Some(FIELD.size()),
                        ..Default::default()
                    },
                )
            } else {
                fit(&t, FIELD)
            }
        }
        if self.drama.is_none() {
            for (at, _, name) in self.doors() {
                let p = self.point(at);
                if !FIELD.contains(p) {
                    continue;
                }
                let w = if name.starts_with("武器店") || name.contains(" +") {
                    64.
                } else {
                    42.
                };
                let x = (p.x - w * 0.5).clamp(12., 508. - w);
                let y = (p.y - 27.).max(9.);
                draw_rectangle(x, y, w, 15., Color::new(0., 0., 0., 0.69));
                label(ctx, &name, x, y + 1., w, GOLDEN);
                diamond(p, 4., GOLDEN)
            }
            for t in &self.cp.route {
                let p = self.point(*t);
                if FIELD.contains(p) {
                    draw_circle(p.x, p.y, 1.4, GOLDEN)
                }
            }
        }
        let mut sorted = s.actors.values().collect::<Vec<_>>();
        sorted.sort_by_key(|a| {
            (self
                .rehearsal(a)
                .map_or_else(|| self.position(a), |r| r.0)
                .y
                * 100.) as i32
        });
        for a in sorted {
            self.draw_actor(ctx, a);
            if self.drama.is_none()
                && matches!(a.who.as_str(), "smith" | "p374")
                && matches!(s.map.as_str(), "room 10" | "room 11")
            {
                let p = self.screen(self.position(a));
                draw_rectangle(
                    p.x - 24.,
                    p.y - 51.,
                    48.,
                    16.,
                    Color::new(0.04, 0.02, 0.01, 0.86),
                );
                label(
                    ctx,
                    if a.who == "smith" {
                        "铁匠"
                    } else {
                        "道具商"
                    },
                    p.x - 24.,
                    p.y - 50.,
                    48.,
                    GOLDEN,
                );
            }
        }
        if let Some(t) = self.drill {
            let (turn, local) = drill_beat(t);
            if (CONTACT..CONTACT + 0.56).contains(&local) {
                let target = ["p1", "p2", "p0"][turn];
                if let Some((pos, _, _, _)) =
                    s.actors.get(target).and_then(|actor| self.rehearsal(actor))
                {
                    let dir = if turn == 1 { -Vec2::X } else { Vec2::X };
                    let reaction = Reaction {
                        weapon: TRIO[turn].weapon(),
                        direction: dir,
                        force: 0.78,
                        special: false,
                    };
                    let foot = self.screen(pos);
                    reaction.sparks(foot - vec2(dir.x * 6.5, 14.5), 32., local - CONTACT);
                    crate::performance::dust(foot, 22., dir, local - CONTACT - 0.19, 0.72);
                }
            }
        }
        border(ctx, Rect::new(8., 4., 504., 318.), "window", 12.);
        self.hud(ctx);
        panel(ctx, Rect::new(8., 325., 504., 29.), "window", 10.);
        let hint = if self.drama.is_none() {
            if let Some(who) = self.hover.as_deref() {
                format!("与{}交谈", self.name_of(who))
            } else {
                self.hint(ctx)
            }
        } else {
            ctx.session.as_ref().unwrap().campaign.chapter.clone()
        };
        if self.can_drill() {
            let current = self.drill.map(|t| match t {
                t if t < 0.85 => "兄弟演武　列阵",
                t if t < 2.25 => "刘备　进步刺剑",
                t if t < 3.65 => "关羽　横扫",
                t if t < 4.9 => "张飞　长矛破阵",
                _ => "收招归位",
            });
            label(ctx, current.unwrap_or(&hint), 19., 333., 401., PAPER);
            panel(ctx, DRILL, "button", 6.);
            label(
                ctx,
                if self.drill.is_none() {
                    "演武  T"
                } else {
                    "收招"
                },
                DRILL.x,
                333.,
                DRILL.w,
                GOLDEN,
            );
        } else {
            label(ctx, &hint, 19., 333., 482., PAPER);
        }
        if self.menu {
            draw_rectangle(0., 0., 640., 360., Color::new(0., 0., 0., 0.5));
            panel(ctx, Rect::new(185., 78., 150., 195.), "window", 12.);
            for (i, v) in ["保存进度", "读取进度", "游戏设置", "返回标题", "继续行走"]
                .iter()
                .enumerate()
            {
                let r = menu(i);
                panel(ctx, r, "button", 8.);
                label(
                    ctx,
                    v,
                    r.x,
                    r.y + 9.,
                    r.w,
                    if ctx.input.pointer().is_some_and(|p| r.contains(p)) {
                        GOLDEN
                    } else {
                        PAPER
                    },
                )
            }
        }
    }
}
