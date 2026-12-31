//! 军帐转职。演出只读已结算的武将，跳过、停留与回放都不会再改变存档。
use super::*;
mod emit;
mod particles;
use crate::{
    assets::AssetState,
    gfx::fill_gradient_v,
    performance::{
        brush::{effect_material, Brush, Palette, GOLD},
        ease,
        impact::ink,
        pulse,
    },
    screens::battle::ceremony,
};
use std::f32::consts::{PI, TAU};

const ENTER: f32 = 0.39;
const CAST: f32 = 0.76;
const IMPACT: f32 = 1.51;
const DONE: f32 = 3.16;
const EXIT: f32 = 0.30;
const PAPER: u32 = 0xffedbd;
// 只缩放右侧武将和随身特效，远景、立绘与全屏转场保持原构图。
const FIGURE_SCALE: f32 = 0.70;

fn style(line: Line) -> (f32, Palette) {
    match line {
        Line::Liu => (0., Palette(0x902441, 0xffb441, 0xfff8d5)),
        Line::Guan => (0.5, Palette(0x004049, 0x31e6c1, 0xe7fff4)),
        Line::Zhang => (1., Palette(0x89150c, 0xff6222, 0xffedac)),
    }
}

pub(super) struct Awakening {
    line: Line,
    old_tier: u8,
    tier: u8,
    name: String,
    opening: String,
    pub(super) before: Option<Box<CampaignState>>,
    title: String,
    page: Option<Material>,
    figure: Option<Material>,
    exit: Option<f32>,
    change: String,
    bonus: String,
    age: f32,
}

impl Awakening {
    pub(super) fn new(p: &Pack, line: Line, u: &OfficerState, v: &OfficerState) -> Self {
        let old = p.class(&u.class).unwrap();
        let new = p.class(&v.class).unwrap();
        let verb = if old.tier == new.tier {
            "专精切换"
        } else {
            "试炼达成"
        };
        let title = format!("{}　·　{verb}　·　{}阶", old.name, new.tier);
        let opening = if old.tier == new.tier {
            "切换专精"
        } else {
            line.trial(old.tier).map_or("转职试炼", |r| r.name)
        };
        let change = new.name.clone();
        let bonus =
            officer_stats(p, u)
                .zip(officer_stats(p, v))
                .map_or_else(String::new, |(a, b)| {
                    let changes = [
                        ("兵力", b.hp - a.hp),
                        ("攻击", b.atk - a.atk),
                        ("防御", b.def - a.def),
                        ("移动", b.mov - a.mov),
                    ];
                    let stats = changes
                        .into_iter()
                        .filter(|(_, n)| *n != 0)
                        .map(|(k, n)| format!("{k} {n:+}"))
                        .collect::<Vec<_>>();
                    if stats.is_empty() {
                        training(p, u, v)
                    } else {
                        stats.join("　　 ")
                    }
                });
        Self {
            line,
            old_tier: old.tier,
            tier: new.tier,
            name: p.speaker_name(line.officer()).to_string(),
            opening: opening.to_owned(),
            before: None,
            page: effect_material(include_str!("awakening/page.glsl")),
            figure: effect_material(include_str!("awakening/figure.glsl")),
            exit: None,
            title,
            change,
            bonus,
            age: 0.,
        }
    }
    fn sounds(&self) -> [&'static str; 5] {
        match self.line {
            Line::Guan => [
                "seal_focus",
                "guan_yu_ready",
                "guan_yu_wind",
                "dragon_strike",
                "guan_yu_return",
            ],
            Line::Zhang => [
                "arrival_drum",
                "draw_steel",
                "lance_wind",
                "lance_bite",
                "fire_burst",
            ],
            Line::Liu => [
                "spell_focus",
                "array_open",
                "blade_wind",
                "blessing",
                "array_heal",
            ],
        }
    }
    pub(super) fn prepare(&self, ctx: &Ctx) {
        ctx.media.preload_textures(&ceremony::sheets(self.line));
        for s in self.sounds().into_iter().chain(["seal_close"]) {
            ctx.media.sound_state(&format!("sfx/{s}"));
        }
    }
    pub(super) fn over_camp(&self) -> bool {
        self.age < ENTER || self.exit.is_some_and(|v| v >= EXIT)
    }
    pub(super) fn update(&mut self, ctx: &mut Ctx) -> bool {
        let tap = ctx.input.confirm() || ctx.input.cancel() || ctx.input.right_click();
        if tap {
            ctx.input.consume();
        }
        if let Some(v) = &mut self.exit {
            *v += ctx.dt;
            return *v >= EXIT * 2.;
        }
        if tap {
            if self.age >= DONE {
                self.exit = Some(0.);
                ctx.sfx("seal_close");
            } else {
                self.age = DONE;
                ctx.sfx(self.sounds()[4]);
            }
            return false;
        }
        // 允许先落墨，纹理仍在解码时停在全幅墨色，避免空白帧。
        if self.age < ENTER
            && self.age + ctx.dt >= ENTER
            && ceremony::sheets(self.line)
                .iter()
                .any(|k| ctx.media.texture_state(k) == AssetState::Loading)
        {
            self.age = ENTER - 0.001;
            return false;
        }
        let prev = self.age;
        self.age += ctx.dt;
        for (cue, s) in [0., 0.65, 1.22, IMPACT, 2.32]
            .into_iter()
            .zip(self.sounds())
        {
            if prev <= cue && self.age > cue {
                ctx.sfx(s);
            }
        }
        false
    }

    // 同一支画笔绘制远景、半身像、落款和遮幅。无着色器时仍可用原画完成流程。
    fn paint(&self, tex: &Texture2D, at: Rect, mode: f32, q: f32, flip: bool) {
        let tint = if let Some(mat) = &self.page {
            gl_use_material(mat);
            Color::new(style(self.line).0, q.clamp(0., 1.), mode, 1.)
        } else if mode > 0.6 {
            fill_rect(at, ink(0x090811, q));
            return;
        } else if mode > 0.4 {
            fill_gradient_v(at, ink(0x090811, 0.), ink(0x090811, 1.));
            return;
        } else if mode > 0.1 {
            WHITE.with_alpha(q)
        } else {
            Color::new(0.53, 0.5, 0.46, 1.)
        };
        draw_texture_ex(
            tex,
            at.x,
            at.y,
            tint,
            DrawTextureParams {
                dest_size: Some(at.size()),
                flip_x: flip,
                ..Default::default()
            },
        );
        if self.page.is_some() {
            gl_use_default_material();
        }
    }

    pub(super) fn draw(&self, ctx: &Ctx) {
        let t = self.age;
        let line = self.line;
        let [_, _, _, bg, face] = ceremony::sheets(line);
        let plate = ctx.media.texture(bg);
        let view = ctx.gfx.screen();
        let mut b = Brush::new(ctx.gfx.skill_light.as_ref());
        b.wash = self.page.clone();
        if !self.over_camp() {
            let pose = emit::Pose::at(line, t, view.w);
            let emit::Pose {
                feet: here,
                scale,
                edge,
                jolt,
                zoom,
                motion,
            } = pose;
            fill_rect(view, ink(0x121317, 1.));
            if let Some(tex) = &plate {
                let scale = (view.w / tex.width()).max(view.h / tex.height()) * zoom * 1.07;
                let size = tex.size() * scale;
                let pos = (view.size() - size) * 0.5 + jolt * 0.5;
                self.paint(
                    tex,
                    Rect::new(pos.x, pos.y, size.x, size.y),
                    0.,
                    ease((t - 0.4) / 0.49),
                    false,
                );
            }
            particles::atmosphere(&mut b, line, here, t);
            b.flush();
            if let Some(tex) = ctx.media.texture(face) {
                let reveal = ease((t - 0.62) / 1.07);
                let w = if line == Line::Guan { 329. } else { 317. };
                let dx = 17. * (1. - reveal) + 5. * ease((t - 1.1) / 2.);
                self.paint(
                    &tex,
                    Rect::new(9. - dx + jolt.x * 0.24, 7., w, w),
                    0.25,
                    reveal,
                    line != Line::Guan,
                );
            }
            let engine = ctx.gfx.effekseer.as_ref();
            if let Some(fx) = engine {
                fx.batch(&mut b, |b| emit::behind(b, line, here, t));
            }
            particles::wind(&mut b, line, here, t, false, engine.is_some());
            b.vapour(here + vec2(0., 3.), vec2(147., 0.), 0.135, 0x08080c, 0.93);
            b.flush();
            if let Some(tips) = ceremony::draw(
                ctx,
                line,
                here,
                [self.old_tier, self.tier],
                edge,
                scale,
                motion,
                self.figure.as_ref(),
            ) {
                particles::weapons(&mut b, line, here, t, tips, edge, engine.is_some());
                if let Some(fx) = engine {
                    fx.batch(&mut b, |b| {
                        emit::front(
                            b,
                            line,
                            t,
                            view.w,
                            [self.old_tier, self.tier],
                            here,
                            tips[0],
                        )
                    });
                }
            }
            particles::wind(&mut b, line, here, t, true, engine.is_some());
            b.flush();
            if let Some(tex) = &plate {
                self.paint(
                    tex,
                    Rect::new(0., 221., view.w, view.h - 221.),
                    0.5,
                    1.,
                    false,
                );
            } else {
                fill_gradient_v(
                    Rect::new(0., 221., view.w, view.h - 221.),
                    ink(0x080810, 0.),
                    ink(0x080810, 1.),
                );
            }
            self.inscription(ctx, &mut b);
            b.flush();
        }
        let (phase, back) = self.exit.map_or((t / ENTER, false), |v| (v / EXIT, true));
        if phase < 2. {
            let close = phase < 1.;
            let reverse = close == back;
            let q = ease(if close { phase } else { 2. - phase });
            if let Some(tex) = &plate {
                self.paint(tex, view, if reverse { 0.84 } else { 0.70 }, q, false);
            } else {
                fill_rect(view, ink(0x090811, q));
            }
            if let Some(fx) = &ctx.gfx.effekseer {
                fx.batch(&mut b, |b| emit::curtain(b, line, view.size(), phase, back));
            } else {
                particles::curtain(&mut b, line, q, reverse, close);
            }
            b.flush();
        }
    }

    fn inscription(&self, ctx: &Ctx, b: &mut Brush) {
        let gfx = &ctx.gfx;
        let t = self.age;
        let gold = 0xffd383;
        let reveal = ease((t - 1.27) / 0.55);
        // 立绘旁的竖名与表字小印。
        if reveal > 0. {
            let center_x = 42.;
            let top = 50. + (1. - reveal) * 15.;
            b.vapour(
                vec2(center_x, 114.),
                vec2(1., 145.),
                0.25,
                0x08070d,
                0.77 * reveal,
            );
            b.flush();
            for (i, ch) in self.name.chars().enumerate() {
                gfx.text_aligned(
                    &ch.to_string(),
                    center_x - 24.,
                    top + 36. * i as f32,
                    48.,
                    Align::Center,
                    TextStyle::main(ink(PAPER, reveal))
                        .size(3)
                        .shadow(ink(0x08060b, 0.85 * reveal)),
                );
            }
            let courtesy = match self.line {
                Line::Liu => "玄德",
                Line::Guan => "云长",
                Line::Zhang => "翼德",
            };
            let seal = ease((t - 1.72) / 0.17);
            let stamp = Rect::new(center_x - 9., top + 84., 18., 32.);
            fill_rect(stamp, ink(0xa52919, seal));
            draw_rectangle_lines(
                stamp.x + 1.,
                stamp.y + 1.,
                16.,
                30.,
                1.2,
                ink(0xffd6a7, seal),
            );
            for (i, ch) in courtesy.chars().enumerate() {
                gfx.text_aligned(
                    &ch.to_string(),
                    center_x - 9.,
                    stamp.y + 3. + 12. * i as f32,
                    18.,
                    Align::Center,
                    TextStyle::small(ink(PAPER, seal)),
                );
            }
        }
        let w = gfx.size().x;
        let stage = ease((t - 1.83) / 0.47);
        let label = |text: &str, y: f32, size: u8, c: u32, a: f32| {
            if a > 0. {
                gfx.text_aligned(
                    text,
                    0.,
                    y,
                    w,
                    Align::Center,
                    TextStyle::main(ink(c, a))
                        .size(size)
                        .shadow(ink(0x05060a, a * 0.9)),
                );
            }
        };
        let arrival = ease((t - 0.5) / 0.34) * (1. - ease((t - 1.44) / 0.42));
        if arrival > 0. {
            let y = 276. + 8. * (1. - arrival);
            label(&self.opening, y, 2, PAPER, arrival);
            let spread = ease((t - 0.53) / 0.86);
            for side in [-1., 1.] {
                let start = vec2(w * 0.5 + side * 63., y + 15.);
                let end = start + vec2(side * 104. * spread, 0.);
                b.ray(start, end, 1.1, gold, arrival);
                b.glint(end, vec2(23., 0.), PAPER, arrival);
            }
        }
        if stage > 0. {
            label(&self.title, 258., 1, gold, stage);
            label(&self.change, 273. + (1. - stage) * 9., 2, PAPER, stage);
            let result = ease((t - 2.27) / 0.36);
            label(&self.bonus, 311., 1, 0xf6dca5, result);
            for d in [-1., 1.] {
                let x = w * 0.5 + d * (gfx.text_width(&self.change, FontId::Main, 2) * 0.5 + 14.);
                let at = vec2(x, 289.);
                let v = vec2(d * 122. * stage, 0.);
                b.ray(at - vec2(d * 6., 0.), at + v, 1.1, gold, stage * 0.98);
                b.gem(
                    [
                        at + Vec2::Y * 2.6,
                        at + Vec2::X * 4.,
                        at - Vec2::Y * 2.6,
                        at - Vec2::X * 4.,
                    ],
                    GOLD,
                    stage,
                );
                b.glint(at + v, vec2(28., 0.), PAPER, pulse(t, 1.87, 2.12, 2.58));
            }
        }
        let prompt = if t >= DONE {
            "点击继续"
        } else {
            "点击跳过"
        };
        gfx.text_aligned(
            prompt,
            0.,
            333.,
            w - 19.,
            Align::Right,
            TextStyle::small(ink(0xffe4bf, 0.85)),
        );
    }
}
