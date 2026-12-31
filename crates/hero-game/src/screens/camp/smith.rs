//! 城内铁匠。确认时原子结算，动画只显示结果，跳过和恢复都不再执行交易。
use super::{stats::officer_stats, widgets::*};
use crate::{
    app::{Ctx, Enter, Screen, Transition},
    audio::sfx,
    gfx::{fill_rect, Align, FontId, TextStyle},
    ui::{
        dialog::{ConfirmDialog, ConfirmEvent},
        hd,
        menu::{Menu, MenuEvent, MenuItem},
        theme::*,
    },
};
use hero_core::{
    campaign::{CampaignState, OfficerState},
    gear::{self, Order, Smithy},
    pack::Pack,
};
use macroquad::prelude::*;
mod clip;
mod forge;
use forge::DONE;
const GOLD: Color = Color::new(1., 0.77, 0.37, 1.);
const GO: Rect = Rect::new(474., 294., 144., 30.);
fn tab(first: usize, i: usize) -> Rect {
    let width = 468. / (4 - first) as f32;
    Rect::new(156. + width * (i - first) as f32, 35., width - 3., 26.)
}
fn small(ctx: &Ctx, t: &str, x: f32, y: f32, c: Color) {
    ctx.gfx
        .text(t, x, y, TextStyle::small(c).shadow(TEXT_SHADOW));
}
fn center(ctx: &Ctx, t: &str, x: f32, y: f32, w: f32, c: Color) {
    ctx.gfx.text_aligned(
        t,
        x,
        y,
        w,
        Align::Center,
        TextStyle::small(c).shadow(TEXT_SHADOW),
    );
}
fn bar(x: f32, y: f32, w: f32, q: f32, good: bool) {
    draw_rectangle(x, y, w, 4., Color::from_rgba(62, 47, 34, 255));
    draw_rectangle(
        x,
        y,
        w * q.clamp(0., 1.),
        3.,
        if good { TEXT_GOOD } else { GOLD },
    );
}
/// 预览和锻成页从同一份装备与战斗特性计算，包含佩戴者的兵种光环。
fn differences(p: &Pack, order: &Order, class: &str) -> Vec<String> {
    let Some(new) = p.item(&order.target) else {
        return vec![];
    };
    let Some(old) = order.previous.as_deref().and_then(|k| p.item(k)) else {
        return vec![item_effect(p, new)];
    };
    let mut rows = Vec::new();
    let mut row = |label: &str, a: i32, b: i32, unit: &str| {
        if a != b {
            rows.push(format!("{label} {a}{unit}→{b}{unit}"));
        }
    };
    row(
        "攻击加成",
        old.atk_pct.max(100) - 100,
        new.atk_pct.max(100) - 100,
        "%",
    );
    row(
        "防御加成",
        old.def_pct.max(100) - 100,
        new.def_pct.max(100) - 100,
        "%",
    );
    row("每回合回兵", old.regen_hp, new.regen_hp, "%");
    row("每回合士气", old.regen_morale, new.regen_morale, "");
    let (a, b) = (Some(old.id.as_str()), Some(new.id.as_str()));
    row("横扫溅射", gear::splash(a), gear::splash(b), "%");
    if let Some((x, y)) = gear::counter(a).zip(gear::counter(b)) {
        row("回马反击率", x, y, "%");
        row(
            "反击伤害加成",
            gear::counter_bonus(a),
            gear::counter_bonus(b),
            "%",
        );
    }
    if let Some((x, y)) = gear::benevolence(a, class).zip(gear::benevolence(b, class)) {
        row("回兵", x.regen_pct, y.regen_pct, "%");
        row("士气", x.morale, y.morale, "");
        row("回策", x.strategy, y.strategy, "");
        row("治疗", x.healing_pct, y.healing_pct, "%");
        row("鼓舞", x.rally, y.rally, "");
    }
    rows
}
struct ResultFx {
    clip: clip::Clip,
    closing: Option<f32>,
    clock: f32,
    owner: String,
    key: String,
    description: Vec<String>,
    previous: Option<String>,
    opening: Option<CampaignState>,
    change: String,
}
pub struct SmithScreen {
    room: String,
    smith: Smithy,
    officers: Menu,
    index: usize,
    first: usize,
    confirm: Option<(Order, ConfirmDialog)>,
    fx: Option<ResultFx>,
}
impl SmithScreen {
    pub fn new(smith: Smithy, scene: &str) -> Self {
        Self {
            room: format!("bg/{scene}"),
            smith,
            officers: Menu::new(vec![]),
            index: 1,
            first: 1,
            confirm: None,
            fx: None,
        }
    }
    fn current<'a>(&self, c: &'a CampaignState) -> Option<&'a OfficerState> {
        c.roster.get(self.officers.cursor())
    }
    fn choose(&self, p: &Pack, c: &CampaignState) -> Option<Order> {
        let u = self.current(c)?;
        if self.index == 0 {
            return gear::trial(c, &u.id);
        }
        let key = match self.index {
            1 => &u.equip.weapon,
            2 => &u.equip.armor,
            _ => &u.equip.accessory,
        };
        gear::upgrade(p, c, &u.id, key.as_deref()?)
    }
    fn open(&mut self, ctx: &mut Ctx) {
        let (Some(p), Some(s)) = (ctx.pack.as_deref(), ctx.session.as_ref()) else {
            return;
        };
        let c = &s.campaign;
        let Some(order) = self.choose(p, c) else {
            return;
        };
        if order.missing(c, &self.smith).is_some() {
            ctx.sfx(sfx::ERROR);
            return;
        }
        let name = &p.item(&order.target).unwrap().name;
        let text = format!(
            "为{}锻造{}？\n消耗魂魄 {}、镔铁 {}、百炼钢 {}、{} 金",
            officer_name(p, &order.officer),
            name,
            order.souls,
            order.iron,
            order.steel,
            order.gold
        );
        self.confirm = Some((
            order,
            ConfirmDialog::new(&ctx.gfx, &text).labels("开炉", "取消"),
        ));
    }
    fn process(&mut self, ctx: &mut Ctx, order: Order) {
        let (Some(p), Some(s)) = (ctx.pack.as_deref(), ctx.session.as_mut()) else {
            return;
        };
        let opening = Some(s.campaign.clone());
        let old = s
            .campaign
            .officer(&order.officer)
            .and_then(|u| officer_stats(p, u));
        if let Err(e) = self.smith.complete(p, &mut s.campaign, &order) {
            ctx.toast(e);
            return;
        }
        let item = p.item(&order.target).unwrap();
        let user = s.campaign.officer(&order.officer).unwrap();
        let change = match old.zip(officer_stats(p, user)) {
            Some((a, b)) if a.atk != b.atk => format!("攻击　{} → {}", a.atk, b.atk),
            Some((a, b)) if a.def != b.def => format!("防御　{} → {}", a.def, b.def),
            _ => item_effect(p, item),
        };
        if order.trial.is_some() {
            self.index = 1;
        }
        self.fx = Some(ResultFx {
            clock: -forge::OPEN,
            clip: clip::Clip::new(ctx.media.root()),
            closing: None,
            owner: officer_name(p, &user.id).to_string(),
            key: order.target.clone(),
            change,
            description: differences(p, &order, &user.class),
            previous: order.previous.clone(),
            opening,
        });
        ctx.sfx(sfx::CONFIRM);
    }
}
impl Screen for SmithScreen {
    #[cfg(not(target_arch = "wasm32"))]
    fn smoke_forge(&self) -> Option<usize> {
        self.fx
            .as_ref()
            .filter(|f| f.clock >= -0.00001)
            .map(|f| forge::pose(f.clock))
    }
    fn name(&self) -> &'static str {
        "city-smith"
    }
    fn on_enter(&mut self, ctx: &mut Ctx, _: Enter) {
        for key in ["clash", "armor_hit", "draw_steel", "levelup"] {
            ctx.media.sound_state(&format!("sfx/{key}"));
        }
        ctx.media
            .preload_textures(&["smith/arms", "smith/light", clip::FIRST, "smith/idle"]);
        if let (Some(p), Some(s)) = (ctx.pack.as_ref(), ctx.session.as_ref()) {
            self.first = usize::from(
                !s.campaign
                    .roster
                    .iter()
                    .any(|u| gear::trial(&s.campaign, &u.id).is_some()),
            );
            self.index = self.first;
            let mut m = Menu::new(
                s.campaign
                    .roster
                    .iter()
                    .map(|u| MenuItem::new(officer_name(p, &u.id)).detail(format!("{}级", u.level)))
                    .collect(),
            )
            .at(11., 51., 126.)
            .rows(9);
            m.framed = false;
            m.row_height = 30.;
            m.tag_width = 24.;
            self.officers = m;
        }
    }
    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        if let Some(f) = &mut self.fx {
            let skip = ctx.input.confirm()
                || ctx.input.cancel()
                || ctx.input.right_click()
                || ctx.input.tap().is_some();
            if let Some(time) = &mut f.closing {
                *time += ctx.dt;
                if *time >= forge::CLOSE {
                    self.fx = None
                }
            } else if skip && f.clock >= DONE {
                f.closing = Some(0.);
            } else {
                forge::advance(ctx, f, skip);
            }
            return Transition::None;
        }
        if let Some((order, mut dlg)) = self.confirm.take() {
            match dlg.update(ctx) {
                ConfirmEvent::Yes => self.process(ctx, order),
                ConfirmEvent::No => (),
                ConfirmEvent::None => self.confirm = Some((order, dlg)),
            }
            return Transition::None;
        }
        if back_tapped(ctx) || ctx.input.cancel() || ctx.input.right_click() {
            return Transition::Pop;
        }
        let count = 4 - self.first;
        let shift = match ctx.input.nav() {
            Some(crate::input::Dir::Left) => count - 1,
            Some(crate::input::Dir::Right) => 1,
            _ => 0,
        };
        if let Some(i) = (self.first..4)
            .find(|i| ctx.input.tapped(tab(self.first, *i)))
            .or_else(|| {
                (shift > 0).then_some(self.first + (self.index - self.first + shift) % count)
            })
        {
            self.index = i;
            ctx.sfx(sfx::CURSOR)
        } else if ctx.input.tapped(GO) || ctx.input.confirm_key() {
            self.open(ctx)
        } else if matches!(self.officers.update(ctx), MenuEvent::Cancelled) {
            return Transition::Pop;
        }
        Transition::None
    }
    fn draw(&self, ctx: &Ctx) {
        let (Some(p), Some(s)) = (ctx.pack.as_deref(), ctx.session.as_ref()) else {
            return;
        };
        let c = self
            .fx
            .as_ref()
            .and_then(|f| f.opening.as_ref())
            .unwrap_or(&s.campaign);
        if let Some(f) = self
            .fx
            .as_ref()
            .filter(|f| f.clock >= 0. && f.closing.is_none())
        {
            forge::animation(ctx, &self.room, f, p, &self.smith);
            return;
        }
        draw_camp_backdrop(ctx, 0.78);
        draw_header(
            ctx,
            &format!(
                "{}铁匠铺　·　{}　最高可锻至 +{}",
                self.smith.name, self.smith.scale, self.smith.cap
            ),
            c.gold,
        );
        draw_list_frame(ctx, Rect::new(8., 28., 132., 305.), "选择武将", true);
        self.officers.draw(ctx);
        for (i, r) in visible_rows(&self.officers) {
            if let Some(o) = c.roster.get(i) {
                draw_officer_sprite(
                    ctx,
                    p,
                    o,
                    vec2(r.x + 23., r.bottom() - 2.),
                    i == self.officers.cursor(),
                );
            }
        }
        hd::panel(ctx, Rect::new(146., 28., 486., 305.), "window", 7.);
        for (i, text) in ["名器试炼", "武器强化", "防具强化", "饰品强化"]
            .iter()
            .enumerate()
            .skip(self.first)
        {
            let r = tab(self.first, i);
            fill_rect(
                r,
                if i == self.index {
                    Color::from_hex(0x783118)
                } else if ctx.input.hovering(r) {
                    CURSOR_TOP
                } else {
                    CURSOR_IDLE
                },
            );
            if i == self.index {
                hd::border(ctx, r, "button", 5.)
            }
            center(
                ctx,
                text,
                r.x,
                r.y + 6.,
                r.w,
                if i == self.index { TEXT_NAME } else { TEXT_DIM },
            );
        }
        draw_help(
            ctx,
            "斩将得 1 魂魄，第三至五关另奖魂魄　·　首胜得镔铁，每三胜得百炼钢",
        );
        draw_back_button(ctx);
        let Some(u) = self.current(c) else { return };
        let scene = forge::PREVIEW;
        forge::shop(ctx, &self.room, scene);
        hd::border(ctx, scene, "panel", 5.);
        let row = self.choose(p, c);
        let slot = match self.index {
            2 => &u.equip.armor,
            3 => &u.equip.accessory,
            _ => &u.equip.weapon,
        };
        let current = slot.as_deref().and_then(|id| p.item(id));
        let preview = row.as_ref().and_then(|q| p.item(&q.target)).or(current);
        if let Some(i) = preview {
            if let Some(cur) = current.filter(|cur| cur.id != i.id) {
                forge::item(ctx, cur, vec2(410., 117.), 62., 1.);
                center(ctx, "→", 434., 109., 18., GOLD);
                forge::item(ctx, i, vec2(485., 117.), 79., 1.);
            } else {
                forge::item(ctx, i, vec2(447., 117.), 108., 1.);
            }
            center(
                ctx,
                &format!("{}　{}级", officer_name(p, &u.id), u.level),
                517.,
                73.,
                106.,
                TEXT,
            );
            let name = ctx.gfx.elide(&i.name, FontId::Small, 1, 104.);
            center(ctx, &name, 517., 94., 106., TEXT_NAME);
            let from = current.map_or_else(
                || "未穿戴".to_owned(),
                |a| {
                    let level = gear::quality(&a.id).1;
                    if level == 0 {
                        "当前　初始".into()
                    } else {
                        format!("当前　+{level}")
                    }
                },
            );
            center(ctx, &from, 517., 116., 106., TEXT_DIM);
            forge::rank(ctx, 525., 151., gear::quality(&i.id).1, self.smith.cap);
        } else {
            center(
                ctx,
                &format!("{}　{}级", officer_name(p, &u.id), u.level),
                380.,
                97.,
                234.,
                TEXT_NAME,
            );
            center(ctx, class_name(p, &u.class), 380., 124., 234., TEXT);
        }
        if let Some(q) = &row {
            let item = p.item(&q.target).unwrap();
            let next = q.preview(p, u);
            let rows = differences(p, q, &u.class);
            if let (Some(a), Some(b)) = (officer_stats(p, u), officer_stats(p, &next)) {
                let (label, l, r) = if a.def != b.def {
                    ("防御", a.def, b.def)
                } else if a.mov != b.mov {
                    ("移动", a.mov, b.mov)
                } else {
                    ("攻击", a.atk, b.atk)
                };
                let benefit = if l != r {
                    format!("{label} {l}→{r}")
                } else {
                    String::new()
                };
                let benefit = format!(
                    "{}　{}",
                    benefit,
                    rows.first().map(String::as_str).unwrap_or_default()
                );
                center(
                    ctx,
                    &ctx.gfx.elide(&benefit, FontId::Small, 1, 228.),
                    381.,
                    175.,
                    235.,
                    delta_color(l, r),
                );
            }
            let effect = if rows.len() > 1 {
                rows[1..].join("　")
            } else {
                gear::trait_for(&q.target, &u.class).unwrap_or_else(|| item_effect(p, item))
            };
            small(
                ctx,
                &ctx.gfx.elide(&effect, FontId::Small, 1, 451.),
                163.,
                201.,
                GOLD,
            );
            let (label, value, total) = if let Some((title, n)) = q.trial {
                (title.to_owned(), q.progress(c), n)
            } else {
                ("武将等级".into(), u.level as i64, q.level as i64)
            };
            small(
                ctx,
                &format!("{}　{}/{}", label, value, total),
                164.,
                220.,
                if value >= total { TEXT_GOOD } else { TEXT },
            );
            bar(
                164.,
                237.,
                448.,
                value as f32 / total as f32,
                value >= total,
            );
            for (i, (label, have, need)) in [
                ("魂魄", c.flag(gear::SOUL), q.souls),
                ("镔铁", c.flag(gear::IRON), q.iron),
                ("百炼钢", c.flag(gear::STEEL), q.steel),
                ("军资", c.gold, q.gold),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 160. + 115. * i as f32;
                fill_rect(Rect::new(x, 247., 110., 36.), CURSOR_IDLE);
                center(ctx, label, x, 248., 110., TEXT_DIM);
                center(
                    ctx,
                    &if need == 0 {
                        "无需".into()
                    } else {
                        format!("{have} / {need}")
                    },
                    x,
                    265.,
                    110.,
                    if have >= need { TEXT_GOOD } else { TEXT_BAD },
                );
            }
            let missing = q.missing(c, &self.smith);
            small(
                ctx,
                missing.as_deref().unwrap_or("条件已满足　锻成后自动穿戴"),
                162.,
                303.,
                if missing.is_none() {
                    TEXT_GOOD
                } else {
                    TEXT_BAD
                },
            );
            fill_rect(
                GO,
                if missing.is_some() {
                    CURSOR_IDLE
                } else if ctx.input.hovering(GO) {
                    BORDER_MID
                } else {
                    Color::from_hex(0x883418)
                },
            );
            hd::border(ctx, GO, "button", 6.);
            center(
                ctx,
                if missing.is_some() {
                    "条件不足"
                } else if q.trial.is_some() {
                    "铸造名器"
                } else {
                    "开炉强化"
                },
                GO.x,
                GO.y + 8.,
                GO.w,
                TEXT_NAME,
            );
        } else {
            let message = match self.index {
                0 if hero_core::career::Line::of(&u.class).is_some() => {
                    "名器已取得，请选择武器强化。"
                }
                0 => "此将没有专属名器，可强化已穿戴的装备。",
                i => {
                    let slot = match i {
                        1 => &u.equip.weapon,
                        2 => &u.equip.armor,
                        _ => &u.equip.accessory,
                    };
                    if slot.is_some() {
                        "此装备已达强化上限"
                    } else {
                        "请先在装备栏穿戴要强化的装备。"
                    }
                }
            };
            center(ctx, message, 155., 213., 462., GOLD);
            center(
                ctx,
                &format!(
                    "魂魄 {}　　镔铁 {}　　百炼钢 {}",
                    c.flag(gear::SOUL),
                    c.flag(gear::IRON),
                    c.flag(gear::STEEL)
                ),
                155.,
                246.,
                462.,
                TEXT,
            );
            center(
                ctx,
                "北平可锻至 +2　徐州可锻至 +3　成都可锻至 +4",
                155.,
                284.,
                462.,
                TEXT_DIM,
            );
        }
        if let Some(f) = &self.fx {
            forge::animation(ctx, &self.room, f, p, &self.smith);
        }
        if let Some((_, d)) = &self.confirm {
            d.draw(ctx)
        }
    }
}
