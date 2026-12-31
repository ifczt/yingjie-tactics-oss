//! 军械所。只在确认后消耗道具或激发已完成的试炼。
mod awakening;
use super::{stats::officer_stats, widgets::*};
use crate::{
    app::{Ctx, Enter, Screen, Transition},
    audio::sfx,
    gfx::{fill_rect, Align, FontId, TextStyle},
    ui::{
        art::draw_portrait_card,
        dialog::{ConfirmDialog, ConfirmEvent},
        menu::{Menu, MenuEvent, MenuItem},
        theme::*,
        window::{draw_icon, draw_window_ex, WindowStyle},
    },
};
use awakening::Awakening;
use hero_core::career::{Course, Line, Requirement};
use hero_core::{
    campaign::{CampaignError, CampaignState, OfficerState},
    career,
    data::{Id, ItemKind},
    gear,
    pack::Pack,
};
use macroquad::prelude::*;
const SLOTS: [ItemKind; 3] = [ItemKind::Weapon, ItemKind::Armor, ItemKind::Accessory];
/// One row of the item picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Take the equipped item off.
    Unequip,
    /// Equip this inventory item; `Err` holds why the officer cannot.
    Item {
        id: Id,
        allowed: Result<(), CampaignError>,
    },
}

/// Candidates for `slot` of `officer`: "take off" (when something is equipped), then every
/// inventory item of the slot's kind, strongest first. Eligibility comes from a dry run of
/// `CampaignState::equip`.
pub fn choices(
    pack: &Pack,
    campaign: &CampaignState,
    officer: &str,
    slot: ItemKind,
) -> Vec<Choice> {
    let mut out = Vec::new();
    let equipped = campaign.officer(officer).and_then(|o| match slot {
        ItemKind::Weapon => o.equip.weapon.clone(),
        ItemKind::Armor => o.equip.armor.clone(),
        ItemKind::Accessory => o.equip.accessory.clone(),
        ItemKind::Consumable => None,
    });
    if equipped.is_some() {
        out.push(Choice::Unequip);
    }
    let mut items: Vec<_> = campaign
        .inventory
        .iter()
        .filter(|(_, n)| **n > 0)
        .filter_map(|(id, _)| pack.item(id))
        .filter(|item| item.kind == slot)
        .collect();
    let strength = |i: &hero_core::data::ItemDef| {
        (
            i.atk_pct + i.def_pct,
            i.move_bonus,
            i.regen_hp + i.regen_morale,
        )
    };
    items.sort_by(|a, b| strength(b).cmp(&strength(a)).then(a.name.cmp(&b.name)));
    for item in items {
        let allowed = campaign.clone().equip(pack, officer, &item.id);
        out.push(Choice::Item {
            id: item.id.clone(),
            allowed,
        });
    }
    out
}

/// The item equipped in `slot` of `officer`.
fn equipped<'a>(campaign: &'a CampaignState, officer: &str, slot: ItemKind) -> Option<&'a Id> {
    let o = campaign.officer(officer)?;
    match slot {
        ItemKind::Weapon => o.equip.weapon.as_ref(),
        ItemKind::Armor => o.equip.armor.as_ref(),
        ItemKind::Accessory => o.equip.accessory.as_ref(),
        ItemKind::Consumable => None,
    }
}

pub fn equip_error(pack: &Pack, e: &CampaignError) -> String {
    match e {
        CampaignError::CannotEquip { item, .. } => {
            let item = pack.item(item).map_or(item.as_str(), |i| i.name.as_str());
            format!("{}与该武将兵种不符。", item.to_owned())
        }
        other => super::shop::error_message(pack, other),
    }
}

#[derive(Clone)]
enum Op {
    Wear(Id),
    Remove(ItemKind),
    Train(Course),
}
#[derive(Clone)]
struct Entry {
    op: Op,
    label: String,
    detail: String,
}
impl Entry {
    fn apply(&self, p: &Pack, c: &mut CampaignState, id: &str) -> Result<(), String> {
        if c.officer(id).is_none_or(|u| u.away) {
            return Err("武将暂时离队".into());
        }
        match &self.op {
            Op::Wear(i) => c.equip(p, id, i).map_err(|e| equip_error(p, &e)),
            Op::Remove(k) => c.unequip(id, *k).map_err(|e| equip_error(p, &e)),
            Op::Train(r) => c.train(p, id, &r.target),
        }
    }
    // 锁定的项目也能查看达到需求等级时同级武将的前后对比。
    fn preview(
        &self,
        p: &Pack,
        c: &CampaignState,
        id: &str,
    ) -> Result<(OfficerState, OfficerState), String> {
        let mut old = c.officer(id).ok_or("没有这位武将")?.clone();
        if let Op::Train(route) = &self.op {
            let mut after = c
                .preview_course(p, id, &route.target)
                .ok_or("此路线不可用")?;
            old.level = old.level.max(route.level);
            after.level = old.level;
            return Ok((old, after));
        }
        let mut trial = c.clone();
        self.apply(p, &mut trial, id)?;
        Ok((old, trial.officer(id).unwrap().clone()))
    }
}
fn entries(p: &Pack, c: &CampaignState, u: &OfficerState, tab: usize) -> Vec<Entry> {
    let mut out = vec![];
    let mut add = |op, label, detail| out.push(Entry { op, label, detail });
    if let Some(k) = SLOTS.get(tab) {
        for ch in choices(p, c, &u.id, *k) {
            match ch {
                Choice::Unequip => add(Op::Remove(*k), "卸下装备".into(), "退回行囊".into()),
                Choice::Item { id, allowed } => {
                    let item = p.item(&id).unwrap();
                    let info = if allowed.is_ok() {
                        item_effect(p, item)
                    } else {
                        "兵种不符".into()
                    };
                    add(
                        Op::Wear(id.clone()),
                        format!("装备　{} ×{}", item.name, c.inventory[&id]),
                        info,
                    );
                }
            }
        }
    } else {
        for e in c.courses(p, &u.id) {
            let label = format!("{}　{}", e.action, class_name(p, &e.target));
            let how = match &e.need {
                Requirement::Item(k) => format!(
                    "{} ×{}",
                    p.item(k).map_or(k.as_str(), |i| &i.name),
                    c.item_count(k)
                ),
                Requirement::Trial(t) if !t.ready(c) => format!("试炼 {}/3", t.completed(c)),
                Requirement::Trial(_) if u.level < e.level => "试炼已成".into(),
                Requirement::Trial(_) => "可激发".into(),
                Requirement::Unlocked => "已解锁".into(),
            };
            let detail = format!("{} 级　{}", e.level, how);
            add(Op::Train(e), label, detail);
        }
    }
    out
}
fn feature(p: &Pack, id: &str, class: &str) -> String {
    gear::trait_for(id, class)
        .unwrap_or_else(|| p.item(id).map(|i| item_effect(p, i)).unwrap_or_default())
}
fn training(p: &Pack, u: &OfficerState, v: &OfficerState) -> String {
    let old = p.known_strategies(&u.class, u.level);
    let mut info = vec![];
    let crit = career::critical(&v.class);
    if v.class.starts_with("azure_dragon_storm") {
        info.push("断岳十字群伤 240% · 半兵及以下 360%".into())
    }
    if v.class.starts_with("azure_dragon_wall") {
        info.push("反击伤害 +50%".into())
    }
    if v.class.starts_with("serpent_guard_iron") {
        info.push("佩矛反击伤害翻倍".into())
    }
    if v.class.starts_with("benevolent_guard_sage") {
        info.push("治疗 +20%".into())
    }
    if crit > 0 {
        info.push(format!("暴击率 {crit}%"))
    }
    if let Some((r, h, m)) = career::aura(&v.class) {
        let (h, m) = gear::benevolence(v.equip.weapon.as_deref(), &v.class)
            .map_or((h, m), |a| (a.regen_pct, a.morale));
        info.push(format!("佩剑 {r}格回兵 {h}% · 士气 +{m}"))
    }
    if v.equip != u.equip {
        info.push("不适用装备退回行囊".into());
    }
    let new = p
        .known_strategies(&v.class, v.level)
        .into_iter()
        .filter(|id| !old.contains(id))
        .filter_map(|i| p.strategy(&i).map(|s| s.name.clone()))
        .collect::<Vec<_>>();
    if !new.is_empty() {
        info.insert(0, format!("新学 {}", new.join("、")))
    }
    if info.is_empty() {
        info.push("保留等级与经验，按新兵种重算属性和计策".into())
    }
    info.join("　")
}

impl Default for EquipScreen {
    fn default() -> Self {
        Self {
            tab: 0,
            roster: Menu::new(vec![]),
            actions: Menu::new(vec![]),
            rows: vec![],
            browsing: false,
            dialog: None,
            awakening: None,
        }
    }
}
pub struct EquipScreen {
    tab: usize,
    roster: Menu,
    actions: Menu,
    rows: Vec<Entry>,
    browsing: bool,
    dialog: Option<(ConfirmDialog, Id, Entry)>,
    awakening: Option<Awakening>,
}
const LIST: f32 = 138.;
fn tab_rect(r: Rect, i: usize) -> Rect {
    let w = ((r.w - 16.) / 6.).floor();
    Rect::new(r.x + 8. + i as f32 * w, r.y + 81., w - 2., 24.)
}
impl EquipScreen {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn training() -> Self {
        Self {
            tab: 3,
            ..Self::default()
        }
    }
    fn populate(&mut self, ctx: &Ctx) {
        let (Some(p), Some(s)) = (ctx.pack.as_deref(), ctx.session.as_ref()) else {
            return;
        };
        let c = &s.campaign;
        let (list, r) = columns(ctx.gfx.size(), LIST);
        let idx = self.roster.cursor();
        self.roster = Menu::new(
            c.roster
                .iter()
                .map(|o| {
                    MenuItem::new(officer_name(p, &o.id)).detail(if o.away {
                        "离队".into()
                    } else {
                        format!("{}级", o.level)
                    })
                })
                .collect(),
        )
        .at(list.x + 2., list.y + LIST_TOP, list.w - 4.)
        .rows(((list.h - LIST_TOP - 4.) / 28.) as usize);
        self.roster.framed = false;
        self.roster.tag_width = 25.;
        self.roster.row_height = 28.;
        self.roster.set_cursor(idx);
        self.rows = c
            .roster
            .get(self.roster.cursor())
            .map(|u| entries(p, c, u, self.tab))
            .unwrap_or_default();
        self.actions = Menu::new(
            self.rows
                .iter()
                .map(|row| MenuItem::new(&row.label).detail(&row.detail))
                .collect(),
        )
        .at(r.x + 9., r.y + 160., r.w - 18.)
        .rows(((r.h - 248.) / 22.).max(1.) as usize);
        self.actions.row_height = 22.;
        self.actions.framed = false;
        self.actions.wrap = false;
        self.select(self.browsing);
    }
    fn select(&mut self, actions: bool) {
        self.browsing = actions;
        self.roster.active = !actions;
        self.actions.active = actions;
    }
}
impl Screen for EquipScreen {
    fn name(&self) -> &'static str {
        "camp-equip"
    }
    fn on_enter(&mut self, ctx: &mut Ctx, _: Enter) {
        self.populate(ctx)
    }
    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        if let Some(fx) = &mut self.awakening {
            let done = fx.update(ctx);
            let covered = !fx.over_camp() && fx.before.take().is_some();
            if done {
                self.awakening = None;
            }
            if covered {
                self.populate(ctx);
            }
            return Transition::None;
        }
        if let Some((mut dialog, id, row)) = self.dialog.take() {
            match dialog.update(ctx) {
                ConfirmEvent::None => self.dialog = Some((dialog, id, row)),
                ConfirmEvent::No => {}
                ConfirmEvent::Yes => {
                    if let (Some(p), Some(s)) = (ctx.pack.clone(), ctx.session.as_mut()) {
                        let before = s.campaign.officer(&id).cloned();
                        // 只保留入场遮幅前的旧画面，正式存档仍在确认时一次性结算。
                        let snapshot = matches!(&row.op, Op::Train(r) if !matches!(r.need, Requirement::Item(_)))
                            .then(|| Box::new(s.campaign.clone()));
                        match row.apply(&p, &mut s.campaign, &id) {
                            Ok(()) => {
                                let special = before.as_ref().and_then(|u| Line::of(&u.class));
                                if let (Op::Train(_), Some(line), Some(old)) =
                                    (&row.op, special, before)
                                {
                                    let new = s.campaign.officer(&id).unwrap();
                                    let mut fx = Awakening::new(&p, line, &old, new);
                                    fx.before = snapshot;
                                    fx.prepare(ctx);
                                    self.awakening = Some(fx);
                                } else {
                                    ctx.sfx(if matches!(row.op, Op::Train(_)) {
                                        sfx::LEVELUP
                                    } else {
                                        sfx::CONFIRM
                                    });
                                    ctx.toast(format!("已完成　{}", row.label));
                                }
                            }
                            Err(e) => ctx.toast(e),
                        }
                    }
                    if self.awakening.is_none() {
                        self.populate(ctx);
                    }
                }
            }
            return Transition::None;
        }
        if back_tapped(ctx) || ctx.input.cancel() || ctx.input.right_click() {
            return Transition::Pop;
        }
        let (list, r) = columns(ctx.gfx.size(), LIST);
        let shift = match ctx.input.nav() {
            Some(crate::input::Dir::Left) => 3,
            Some(crate::input::Dir::Right) => 1,
            _ => 0,
        };
        let tab = (0..6)
            .find(|&i| ctx.input.tapped(tab_rect(r, i)))
            .or_else(|| (shift > 0).then_some((self.tab + shift) % 4));
        if let Some(i) = tab {
            if i == 5 {
                if let Some(p) = ctx.pack.as_deref() {
                    return Transition::push(super::shop::ShopScreen::new(&gear::stock(p)));
                }
                return Transition::None;
            }
            if i == 4 {
                return Transition::push(super::tools::ToolsScreen::new());
            }
            self.tab = i;
            self.browsing = true;
            self.populate(ctx);
            return Transition::None;
        }
        if ctx.input.key_pressed(KeyCode::Tab) {
            self.select(!self.browsing)
        }
        if ctx.input.pressed()
            || ctx.input.tap().is_some()
            || ctx.input.wheel() != 0
            || ctx.input.pointer_moved()
        {
            if ctx.input.hovering(list) {
                self.select(false)
            } else if ctx.input.hovering(self.actions.rect()) {
                self.select(true)
            }
        }
        if !self.browsing {
            let prev = self.roster.cursor();
            let selected = matches!(self.roster.update(ctx), MenuEvent::Selected(_));
            if selected || prev != self.roster.cursor() {
                self.browsing = selected;
                self.populate(ctx)
            }
        } else if let MenuEvent::Selected(i) = self.actions.update(ctx) {
            if let (Some(row), Some(p), Some(s)) =
                (self.rows.get(i), ctx.pack.as_deref(), ctx.session.as_ref())
            {
                let c = &s.campaign;
                if let Some(u) = c.roster.get(self.roster.cursor()) {
                    if let Err(e) = row.apply(p, &mut c.clone(), &u.id) {
                        ctx.sfx(sfx::ERROR);
                        ctx.toast(e);
                        return Transition::None;
                    }
                    let name = officer_name(p, &u.id);
                    let (text, yes) = match &row.op {
                        Op::Train(e) => {
                            let change = format!(
                                "{} → {}",
                                class_name(p, &u.class),
                                class_name(p, &e.target)
                            );
                            match &e.need {
                                Requirement::Item(k) => (
                                    format!(
                                        "为{name}使用{} ×1？\n{change}",
                                        p.item(k).unwrap().name
                                    ),
                                    "使用",
                                ),
                                Requirement::Trial(t) => (
                                    format!("{name}已完成「{}」试炼，激发转职？\n{change}", t.name),
                                    "激发",
                                ),
                                Requirement::Unlocked => {
                                    (format!("为{name}切换专精？\n{change}"), "切换")
                                }
                            }
                        }
                        _ => (format!("{name}　{}？", row.label), "确认"),
                    };
                    self.dialog = Some((
                        ConfirmDialog::new(&ctx.gfx, &text).labels(yes, "取消"),
                        u.id.clone(),
                        row.clone(),
                    ));
                }
            }
        }
        Transition::None
    }
    fn draw(&self, ctx: &Ctx) {
        let (Some(p), Some(s)) = (ctx.pack.as_deref(), ctx.session.as_ref()) else {
            return;
        };
        if let Some(fx) = self.awakening.as_ref().filter(|fx| !fx.over_camp()) {
            fx.draw(ctx);
            return;
        }
        let c = self
            .awakening
            .as_ref()
            .and_then(|fx| fx.before.as_deref())
            .unwrap_or(&s.campaign);
        let gfx = &ctx.gfx;
        let (list, r) = columns(gfx.size(), LIST);
        draw_camp_backdrop(ctx, 0.74);
        draw_header(ctx, "军械所　·　整备与升阶", c.gold);
        draw_list_frame(ctx, list, "出阵武将", !self.browsing);
        self.roster.draw(ctx);
        for (i, row) in visible_rows(&self.roster) {
            if let Some(u) = c.roster.get(i) {
                draw_officer_sprite(
                    ctx,
                    p,
                    u,
                    vec2(row.x + 24., row.bottom() - 2.),
                    i == self.roster.cursor(),
                )
            }
        }
        draw_help(
            ctx,
            if self.tab == 3 {
                match c
                    .roster
                    .get(self.roster.cursor())
                    .and_then(|u| Line::of(&u.class))
                {
                    Some(Line::Zhang) => "首胜结算　·　装备丈八蛇矛可反击，强化蛇矛能提高反击率",
                    Some(Line::Liu) => "首胜结算　·　按治疗前兵力判定，自疗和光环不计",
                    Some(Line::Guan) => "首胜结算　·　武圣断岳歼敌可再动，普攻歼敌含青龙偃月刀横扫",
                    None => "上下或滚轮查看路线　·　确认后生效　·　保留等级经验，冲突装备退回行囊",
                }
            } else {
                "装备强化　进城 → 武器店 → 找铁匠　　左右切换栏目"
            },
        );
        draw_back_button(ctx);
        let Some(u) = c.roster.get(self.roster.cursor()) else {
            return;
        };
        draw_window_ex(r, WindowStyle::Panel, 1.);
        let (x, y) = (r.x + 12., r.y);
        let txt = |t: &str, a: f32, b: f32, color| {
            gfx.text(
                &gfx.elide(t, FontId::Small, 1, r.w - a - 24.),
                x + a,
                y + b,
                TextStyle::small(color).shadow(TEXT_SHADOW),
            )
        };
        draw_portrait_card(
            ctx,
            Some(portrait_key(p, &u.id)),
            Rect::new(x, y + 9., 52., 65.),
            1.,
            1.,
        );
        gfx.text(
            &format!("{}　{}级", officer_name(p, &u.id), u.level),
            x + 62.,
            y + 11.,
            TextStyle::main(TEXT_NAME),
        );
        txt(
            &format!(
                "{}　{}阶",
                class_name(p, &u.class),
                p.class(&u.class).map_or(1, |cl| cl.tier)
            ),
            62.,
            38.,
            TEXT_ACCENT,
        );
        txt(&format!("经验　{}", u.exp), 62., 57., TEXT_DIM);
        let tier = p.class(&u.class).map_or(1, |cl| cl.tier);
        let line = Line::of(&u.class);
        let task = line.and_then(|l| l.trial(tier));
        if self.tab == 3 {
            let start = 230.;
            let width = r.w - start - 28.;
            if let Some(t) = task {
                let done = t.completed(c);
                let color = if t.ready(c) { TEXT_GOOD } else { TEXT_ACCENT };
                txt(
                    &format!("转职试炼  ·  {}　　　 {done} / 3 项", t.name),
                    start,
                    13.,
                    color,
                );
                for (i, item) in t.tasks.iter().enumerate() {
                    let segment = (width - 8.) / 3.;
                    let bar =
                        Rect::new(x + start + (segment + 4.) * i as f32, y + 36., segment, 5.);
                    fill_rect(bar, BORDER_MID);
                    let n = item.progress(c);
                    fill_rect(
                        Rect::new(bar.x, bar.y, segment * n as f32 / item.goal as f32, bar.h),
                        if n == item.goal {
                            TEXT_GOOD
                        } else {
                            TEXT_ACCENT
                        },
                    );
                }
                let need = career::RANKS[tier as usize - 1];
                let status = if t.ready(c) && u.level >= need {
                    "三项已成，可激发"
                } else if t.resets_on_death() {
                    "阵亡后本轮三项重置"
                } else if t.ready(c) {
                    "三项已成，待升级"
                } else {
                    "首胜结算，三项全成后激发"
                };
                txt(&format!("{need} 级　·　{status}"), start, 52., color);
            } else if line.is_some() {
                txt("四阶已成　·　双专精已解锁", start, 26., TEXT_GOOD);
            } else {
                for (i, k) in career::TIGERS.iter().enumerate() {
                    if let Some(item) = p.item(k) {
                        let n = c.item_count(k);
                        txt(
                            &format!("{} 级　{}　× {n}", career::RANKS[i], item.name),
                            start,
                            11. + i as f32 * 21.,
                            if n > 0 { TEXT_ACCENT } else { TEXT_DIM },
                        );
                    }
                }
            }
        } else {
            for (i, slot) in SLOTS.iter().enumerate() {
                let item = equipped(c, &u.id, *slot).and_then(|id| p.item(id));
                draw_icon(
                    ctx,
                    item.map_or(slot_icon(*slot), item_icon),
                    vec2(x + 249., y + 10. + i as f32 * 21.),
                );
                txt(
                    item.map_or("未装备", |v| &v.name),
                    270.,
                    12. + i as f32 * 21.,
                    if item.is_some() { TEXT } else { TEXT_DISABLED },
                );
            }
        }
        for (i, name) in ["武器", "防具", "饰品", "升阶转职", "使用道具", "军需铺"]
            .iter()
            .enumerate()
        {
            let t = tab_rect(r, i);
            let active = self.tab == i;
            fill_rect(
                t,
                if active {
                    BORDER_MID
                } else if ctx.input.hovering(t) {
                    CURSOR_TOP
                } else {
                    CURSOR_IDLE
                },
            );
            gfx.text_aligned(
                name,
                t.x,
                t.y + 5.,
                t.w,
                Align::Center,
                TextStyle::small(if active { TEXT_NAME } else { TEXT }),
            );
        }
        if let Some(k) = SLOTS.get(self.tab) {
            let trial = gear::trial(c, &u.id)
                .filter(|_| *k == ItemKind::Weapon)
                .and_then(|q| {
                    let (label, total) = q.trial?;
                    Some(format!(
                        "{}　{}　{}/{}　魂魄 {}/{}",
                        p.item(&q.target)?.name,
                        label,
                        q.progress(c),
                        total,
                        c.flag(gear::SOUL),
                        q.souls
                    ))
                });
            if let Some(item) = equipped(c, &u.id, *k).and_then(|id| p.item(id)) {
                let rank = gear::quality(&item.id).1;
                let lv = if rank == gear::STEPS.len() {
                    "已满级".into()
                } else {
                    format!("强化 {rank}/{}", gear::STEPS.len())
                };
                txt(
                    &format!("{}　{}　{}", item.name, lv, item_effect(p, item)),
                    0.,
                    114.,
                    TEXT_ACCENT,
                );
                txt(
                    &gear::trait_for(&item.id, &u.class)
                        .or(trial)
                        .unwrap_or_else(|| item.desc.clone()),
                    0.,
                    134.,
                    TEXT,
                );
            } else {
                txt("当前未装备", 0., 114., TEXT_ACCENT);
                txt(
                    trial
                        .as_deref()
                        .unwrap_or("可在军需铺购置基础装备。进城后到武器店找铁匠锻造。"),
                    0.,
                    134.,
                    TEXT,
                );
            }
        } else if let Some(t) = task {
            for (i, item) in t.tasks.iter().enumerate() {
                let n = item.progress(c);
                let met = n == item.goal;
                let color = if met { TEXT_GOOD } else { TEXT_ACCENT };
                let top = 109. + 15. * i as f32;
                txt(["一", "二", "三"][i], 0., top, color);
                txt(item.task, 19., top, if met { TEXT_GOOD } else { TEXT });
                let progress = if item.survival() {
                    if met { "保持中" } else { "待首胜" }.to_string()
                } else {
                    format!("{n} / {}", item.goal)
                };
                gfx.text_aligned(
                    &progress,
                    x + r.w - 96.,
                    y + top,
                    70.,
                    Align::Right,
                    TextStyle::small(color).shadow(TEXT_SHADOW),
                );
            }
        } else if line.is_some() {
            txt("试炼圆满　·　选择另一条路线切换专精", 0., 114., TEXT_GOOD);
            txt("切换保留兵阶、等级和经验。", 0., 134., TEXT);
        } else {
            let hint = p
                .class(&u.class)
                .and_then(|cl| cl.promote.as_ref())
                .and_then(|pr| p.item(&pr.item))
                .filter(|it| !career::TIGERS.contains(&it.id.as_str()))
                .map(|it| format!("本次升阶也可用{}，持有时优先消耗。", it.name))
                .unwrap_or_else(|| "每三场首胜获一枚虎符，军需铺可补购。".into());
            txt(
                "虎符升阶，转职书同阶换兵种。选择路线或点「使用道具」。",
                0.,
                114.,
                TEXT_ACCENT,
            );
            txt(&hint, 0., 134., TEXT);
        }
        fill_rect(Rect::new(x, y + 154., r.w - 24., 1.), BORDER_MID);
        if self.rows.is_empty() {
            txt(
                if self.tab == 3 {
                    "暂无可选路线"
                } else {
                    "行囊中没有此类装备"
                },
                0.,
                171.,
                TEXT_DIM,
            );
        } else {
            self.actions.draw(ctx)
        }
        let bottom = r.h - 81.;
        fill_rect(Rect::new(x, y + bottom, r.w - 24., 1.), BORDER_MID);
        let row = self.rows.get(self.actions.cursor());
        let trial = row.map(|v| v.preview(p, c, &u.id));
        let (a, b) = match &trial {
            Some(Ok((a, b))) => (a, b),
            _ => (u, u),
        };
        let reason = if let Some(Err(e)) = &trial {
            Some(e.clone())
        } else {
            row.and_then(|v| match &v.op {
                Op::Train(r) => r.locked(p, c, u.level),
                _ => None,
            })
        };
        let detail = if self.tab == 3 {
            training(p, a, b)
        } else if let Some(i) = SLOTS.get(self.tab).and_then(|k| match k {
            ItemKind::Weapon => b.equip.weapon.as_ref(),
            ItemKind::Armor => b.equip.armor.as_ref(),
            _ => b.equip.accessory.as_ref(),
        }) {
            feature(p, i, &b.class)
        } else {
            "空栏　不提供属性与装备特性".into()
        };
        txt(
            if row.is_none() {
                "当前属性"
            } else {
                "变更预览"
            },
            0.,
            bottom + 7.,
            TEXT_ACCENT,
        );
        if let Some(msg) = reason {
            txt(&msg, 94., bottom + 7., TEXT_BAD);
        } else if let Some(Entry {
            op: Op::Train(route),
            ..
        }) = row
        {
            let hint = match &route.need {
                Requirement::Item(k) => format!("使用{} ×1", p.item(k).unwrap().name),
                Requirement::Trial(_) => "点击路线激发转职".into(),
                Requirement::Unlocked => "点击路线切换专精".into(),
            };
            txt(&hint, 94., bottom + 7., TEXT_GOOD);
        }
        if let (Some(a), Some(b)) = (officer_stats(p, a), officer_stats(p, b)) {
            for (offset, label, before, after) in [
                (0., "兵力", a.hp, b.hp),
                (116., "攻", a.atk, b.atk),
                (211., "防", a.def, b.def),
                (305., "策", a.mp, b.mp),
                (385., "移", a.mov, b.mov),
            ] {
                let num = if before == after {
                    before.to_string()
                } else {
                    format!("{before}→{after}")
                };
                txt(
                    &format!("{label} {num}"),
                    offset,
                    bottom + 29.,
                    delta_color(before, after),
                );
            }
        }
        txt(&detail, 0., bottom + 51., TEXT_GOOD);
        if let Some((dialog, ..)) = &self.dialog {
            dialog.draw(ctx)
        }
        if let Some(fx) = &self.awakening {
            fx.draw(ctx);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::camp::test_pack;

    #[test]
    fn candidates_are_sorted_and_checked_by_the_campaign() {
        let mut pack = test_pack();
        // Make one weapon infantry-only so the cavalry officers cannot use it.
        pack.items.get_mut("seven_star_sword").unwrap().families = vec!["infantry".into()];
        let mut campaign = CampaignState::new_game(&pack);
        campaign.add_item("seven_star_sword", 2);
        campaign.add_item("hero_sword", 1);
        campaign.add_item("bean", 3);

        let c = choices(&pack, &campaign, "guan_yu", ItemKind::Weapon);
        assert_eq!(c[0], Choice::Unequip);
        assert!(matches!(&c[1], Choice::Item { id, allowed: Ok(()) } if id == "hero_sword"));
        assert!(matches!(
            &c[2],
            Choice::Item { id, allowed: Err(CampaignError::CannotEquip { .. }) } if id == "seven_star_sword"
        ));
        assert_eq!(c.len(), 3);

        // Liu Bei (infantry) may use the sword; nothing to take off.
        let c = choices(&pack, &campaign, "liu_bei", ItemKind::Weapon);
        assert!(c.iter().all(|c| !matches!(c, Choice::Unequip)));
        assert!(c.iter().all(|c| matches!(
            c,
            Choice::Item {
                allowed: Ok(()),
                ..
            }
        )));
        assert!(choices(&pack, &campaign, "liu_bei", ItemKind::Armor).is_empty());

        let e = campaign
            .clone()
            .equip(&pack, "guan_yu", "seven_star_sword")
            .unwrap_err();
        assert!(equip_error(&pack, &e).starts_with("칠성검"));
    }
}
