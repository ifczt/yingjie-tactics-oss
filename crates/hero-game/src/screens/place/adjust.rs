//! 大营的隐藏菜单。解锁跟随本次游戏，草稿只在菜单打开时存在。
use super::*;
use crate::{
    audio::sfx,
    gfx::{Align, TextStyle},
    secret::SecretStep,
    ui::hd::panel,
};
use hero_core::{
    campaign::{CampaignState, OfficerState, ABILITY_MAX},
    pack::Pack,
};

pub(super) const FACE: Rect = Rect {
    x: 525.,
    y: 15.,
    w: 96.,
    h: 122.,
};
fn entry() -> Rect {
    Rect::new(525., 139., 96., 25.)
}

fn nose(p: Vec2) -> bool {
    // 000.webp，鼻梁至鼻翼。以立绘的绘制矩形为准，适配窗口缩放。
    let q = (p - FACE.point()) / FACE.size();
    ((q - vec2(0.646, 0.473)) / vec2(0.101, 0.075)).length_squared() <= 1.
}

const FIELDS: [&str; 5] = ["等级", "武力", "智力", "统率", "金钱"];
const GOLD_ROW: usize = 4;

#[derive(Clone, Copy)]
enum Change {
    Min,
    Step(i64),
    Max,
}

#[derive(Clone, Copy)]
enum Action {
    Previous,
    Next,
    Adjust(usize, Change),
    Cancel,
    Apply,
}

fn buttons() -> impl Iterator<Item = (Rect, &'static str, Action)> {
    [
        (Rect::new(149., 60., 60., 25.), "上一位", Action::Previous),
        (Rect::new(431., 60., 60., 25.), "下一位", Action::Next),
        (Rect::new(198., 288., 111., 29.), "取消", Action::Cancel),
        (Rect::new(331., 288., 111., 29.), "应用", Action::Apply),
    ]
    .into_iter()
    .chain((0..FIELDS.len()).flat_map(|i| {
        let y = 99. + i as f32 * 32.;
        let (step, minus, plus) = if i == GOLD_ROW {
            (100, "-100", "+100")
        } else {
            (1, "-1", "+1")
        };
        [
            (250., "最小", Change::Min),
            (298., minus, Change::Step(-step)),
            (400., plus, Change::Step(step)),
            (448., "最大", Change::Max),
        ]
        .map(move |(x, label, change)| {
            (Rect::new(x, y, 44., 25.), label, Action::Adjust(i, change))
        })
    }))
}

pub(super) struct Draft {
    index: usize,
    // 按原军册顺序保存变动量，切换武将时保留修改。金钱全军共用。
    changes: Vec<[i64; 4]>,
    gold: i64,
}
fn values(o: &OfficerState, gold: i64) -> [i64; 5] {
    [
        o.level.into(),
        o.strength.into(),
        o.int.into(),
        o.lead.into(),
        gold,
    ]
}
impl Draft {
    fn new(c: &CampaignState) -> Self {
        Self {
            index: c.roster.iter().position(|o| o.id == "liu_bei").unwrap_or(0),
            changes: vec![[0; 4]; c.roster.len()],
            gold: 0,
        }
    }
    fn edit(&mut self, c: &CampaignState, pack: &Pack, i: usize, change: Change) {
        let before = values(&c.roster[self.index], c.gold)[i];
        let (min, max) = match i {
            0 => (1, i64::from(pack.rules.level_cap)),
            GOLD_ROW => (0, pack.rules.gold_cap),
            _ => (1, i64::from(ABILITY_MAX)),
        };
        let delta = if i == GOLD_ROW {
            &mut self.gold
        } else {
            &mut self.changes[self.index][i]
        };
        let next = match change {
            Change::Min => min,
            Change::Max => max,
            Change::Step(step) => (before + *delta).saturating_add(step).clamp(min, max),
        };
        *delta = next - before;
    }

    fn apply(&self, c: &mut CampaignState, pack: &Pack) {
        for (o, &[level, strength, int, lead]) in c.roster.iter_mut().zip(&self.changes) {
            o.level = (i64::from(o.level) + level) as u32;
            o.strength += strength as i32;
            o.int += int as i32;
            o.lead += lead as i32;
        }
        if self.gold != 0 {
            c.add_gold(pack, self.gold);
        }
    }
}

impl PlaceScreen {
    fn in_tent(&self) -> bool {
        matches!(
            self.cp.state.map.as_str(),
            "room 14" | "room 15" | "room 16"
        )
    }
    pub(super) fn unlocked(&self, ctx: &Ctx) -> bool {
        self.in_tent()
            && ctx
                .session
                .as_ref()
                .is_some_and(|s| s.secret.camp_unlocked())
    }
    pub(super) fn tap_portrait(&mut self, ctx: &mut Ctx, p: Vec2) -> bool {
        if !self.in_tent() || !(nose(p) || self.unlocked(ctx) && entry().contains(p)) {
            return false;
        }
        let Some(session) = ctx.session.as_mut() else {
            return false;
        };
        match session.secret.tap_in_camp() {
            SecretStep::Ask if !session.campaign.roster.is_empty() => {
                self.draft = Some(Draft::new(&session.campaign));
                ctx.sfx(sfx::TREASURE);
            }
            SecretStep::Chime => ctx.sfx(sfx::CURSOR),
            _ => {}
        }
        ctx.input.consume();
        true
    }
    pub(super) fn update_draft(&mut self, ctx: &mut Ctx) {
        let action = if ctx.input.cancel() {
            Action::Cancel
        } else {
            let Some(p) = ctx.input.tap() else { return };
            let Some((_, _, action)) = buttons().find(|(rect, _, _)| rect.contains(p)) else {
                ctx.input.consume();
                return;
            };
            action
        };
        ctx.input.consume();
        let (Some(draft), Some(session), Some(pack)) =
            (self.draft.as_mut(), ctx.session.as_mut(), ctx.pack.as_ref())
        else {
            return;
        };
        let count = session.campaign.roster.len();
        match action {
            Action::Previous => draft.index = (draft.index + count - 1) % count,
            Action::Next => draft.index = (draft.index + 1) % count,
            Action::Adjust(i, change) => draft.edit(&session.campaign, pack, i, change),
            Action::Apply => {
                draft.apply(&mut session.campaign, pack);
                self.persist(ctx, false);
                ctx.toast("调整已应用");
                self.draft = None;
                ctx.sfx(sfx::CONFIRM);
                return;
            }
            Action::Cancel => {
                self.draft = None;
                ctx.sfx(sfx::CANCEL);
                return;
            }
        }
        ctx.sfx(sfx::CURSOR);
    }
    pub(super) fn draw_draft(&self, ctx: &Ctx) {
        let (Some(d), Some(session), Some(pack)) = (&self.draft, &ctx.session, &ctx.pack) else {
            return;
        };
        let c = &session.campaign;
        let o = &c.roster[d.index];
        let gold = Color::from_hex(0xffd383);
        let paper = Color::from_hex(0xffedc5);
        let text = |s: &str, x, y, w, color| {
            ctx.gfx.text_aligned(
                s,
                x,
                y,
                w,
                Align::Center,
                TextStyle::small(color).shadow(BLACK),
            )
        };
        draw_rectangle(0., 0., 640., 360., BLACK.with_alpha(0.62));
        panel(ctx, Rect::new(124., 19., 392., 316.), "window", 14.);
        ctx.gfx.text_aligned(
            "作弊菜单",
            154.,
            33.,
            332.,
            Align::Center,
            TextStyle::main(gold).shadow(BLACK),
        );
        let name = camp::widgets::officer_name(pack, &o.id);
        text(
            &format!("{}　{}/{}", name, d.index + 1, c.roster.len()),
            237.,
            67.,
            166.,
            paper,
        );
        let old = values(o, c.gold);
        for (i, key) in FIELDS.iter().enumerate() {
            let y = 98. + i as f32 * 32.;
            let delta = if i == GOLD_ROW {
                d.gold
            } else {
                d.changes[d.index][i]
            };
            draw_rectangle(144., y, 352., 27., BLACK.with_alpha(0.42));
            text(key, 145., y + 7., 45., gold);
            text(&old[i].to_string(), 190., y + 7., 58., paper);
            text(
                &(old[i] + delta).to_string(),
                342.,
                y + 7.,
                58.,
                if delta == 0 { paper } else { gold },
            );
        }
        text(
            "左侧为原值，点「应用」后所有调整一起生效",
            154.,
            264.,
            332.,
            paper,
        );
        for (r, s, action) in buttons() {
            panel(ctx, r, "button", 7.);
            let hot = ctx.input.pointer().is_some_and(|p| r.contains(p));
            text(
                s,
                r.x,
                r.y + (r.h - 12.) * 0.5,
                r.w,
                if hot || matches!(action, Action::Apply) {
                    gold
                } else {
                    paper
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_nose_counts() {
        assert!(nose(vec2(587., 74.)));
        for point in [
            vec2(555., 60.),
            vec2(587., 54.),
            vec2(587., 96.),
            entry().center(),
        ] {
            assert!(!nose(point));
        }
    }

    #[test]
    fn edits_follow_the_officer_and_only_apply_once_confirmed() {
        let pack = camp::test_pack();
        let mut c = CampaignState::new_game(&pack);
        let mut draft = Draft::new(&c);
        let i = draft.index;
        c.roster[i].level = 5;
        c.roster[i].strength = 98;
        c.roster[i].int = 40;
        c.roster[i].lead = 2;
        let before = c.clone();
        for _ in 0..12 {
            for (field, step) in [1, 1, 1, -1, 100].into_iter().enumerate() {
                draft.edit(&c, &pack, field, Change::Step(step));
            }
        }
        let j = (i + 1) % c.roster.len();
        draft.index = j;
        draft.edit(&c, &pack, 1, Change::Step(-1));
        draft.index = i;
        assert_eq!(c.roster, before.roster);
        assert_eq!(c.gold, before.gold);
        let cancelled = Draft::new(&c);
        assert_eq!(cancelled.changes[i], [0; 4]);
        assert_eq!(cancelled.gold, 0);
        draft.apply(&mut c, &pack);
        assert_eq!(
            values(&c.roster[i], c.gold),
            [17, 100, 52, 1, before.gold + 1200]
        );
        assert_eq!(c.roster[j].strength, before.roster[j].strength - 1);
    }

    #[test]
    fn full_range_changes_survive_a_save_and_reload() {
        use hero_core::save::SaveGame;
        let mut pack = camp::test_pack();
        pack.rules.level_cap = 200;
        pack.rules.gold_cap = 10000;
        let mut session = flow::Session::new(CampaignState::new_game(&pack));
        let mut draft = Draft::new(&session.campaign);
        for i in 0..FIELDS.len() {
            draft.edit(&session.campaign, &pack, i, Change::Max);
            draft.edit(&session.campaign, &pack, i, Change::Step(1));
        }
        draft.apply(&mut session.campaign, &pack);
        let json = session.to_save(&pack).to_json();
        let save = SaveGame::from_json(&json, &pack.manifest.id).unwrap();
        let mut c = flow::Session::from_save(save).campaign;
        let i = draft.index;
        assert_eq!(values(&c.roster[i], c.gold), [200, 100, 100, 100, 10000]);

        let mut draft = Draft::new(&c);
        draft.edit(&c, &pack, GOLD_ROW, Change::Step(-100));
        assert_eq!(draft.gold, -100);
        for field in 0..FIELDS.len() {
            draft.edit(&c, &pack, field, Change::Min);
            draft.edit(&c, &pack, field, Change::Step(-1));
        }
        draft.apply(&mut c, &pack);
        assert_eq!(values(&c.roster[i], c.gold), [1, 1, 1, 1, 0]);
    }
}
