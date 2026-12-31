//! 开战和战中查阅共用的军令。按内容排版，动态任务和增援均取当前战局。
use super::*;
use crate::gfx::{fill_gradient_h, fill_gradient_v, stroke_rect, Gfx};
use crate::ui::window::draw_divider;
use hero_core::battledef::{Condition, EventAction, Trigger};

type Line = (String, Color);

struct Orders {
    victory: Vec<Line>,
    defeat: Vec<Line>,
    notes: Vec<(&'static str, String, Color)>,
}

impl BattleScreen {
    // 麦城撤离由剧本事件结算。军令与地图按同一条件揭示河村，开战前不泄露援军。
    pub(super) fn maicheng_exits(&self) -> impl Iterator<Item = (Pos, &'static str, Color)> + '_ {
        let def = self.def();
        let events = if def.id == "c3_s4_b0" {
            def.events.as_slice()
        } else {
            &[]
        };
        events.iter().filter_map(move |e| {
            let Trigger::Reach {
                who: Some(who),
                pos,
                radius: 0,
                to: None,
            } = &e.trigger
            else {
                return None;
            };
            if who != "guan_yu"
                || !self.state.flags_allow(e)
                || !e.actions.iter().any(|a| matches!(a, EventAction::Victory))
            {
                return None;
            }
            Some(if e.when.iter().any(|c| c.flag == "maicheng_hua_aid") {
                (*pos, "关羽抵达西南河村（绿框）", theme::TEXT_GOOD)
            } else {
                (*pos, "关羽抵达西侧营寨（金框）", theme::TEXT_ACCENT)
            })
        })
    }

    // 绿框是南寨的截援目标，金框是本关的主要奖励目标。军令和地图共用剧本中的区域。
    pub(super) fn field_target(&self, beacon: bool) -> Option<(Pos, Pos, u32, bool)> {
        self.state.formation?;
        self.def().events.iter().enumerate().find_map(|(i, e)| {
            let Trigger::Reach {
                pos,
                to,
                who,
                radius: 0,
            } = &e.trigger
            else {
                return None;
            };
            if self.state.fired.get(i) == Some(&true) || !self.state.flags_allow(e) {
                return None;
            }
            let is_beacon = e
                .actions
                .iter()
                .any(|a| matches!(a, EventAction::SetFlag {flag,..} if flag == "jieqiao_fort"));
            if beacon != is_beacon {
                return None;
            }
            e.actions.iter().find_map(|a| match a {
                EventAction::SoulBonus { amount } => {
                    Some((*pos, to.unwrap_or(*pos), *amount, who.is_some()))
                }
                _ => None,
            })
        })
    }

    fn orders(&self) -> Orders {
        let def = self.def();
        let name = |r: &str| self.ref_name(r);
        let mut victory: Vec<(String, Color)> = def
            .victory
            .iter()
            .map(|c| match c {
                Condition::DefeatAll if self.state.pursuit_remaining() > 0 => {
                    ("歼灭全部守军与后续追兵".into(), theme::TEXT)
                }
                Condition::Reach { .. } if def.id == "c1_s0_b6" => {
                    ("刘备抵达西北方的信都南门".into(), theme::TEXT_GOOD)
                }
                Condition::Reach { .. } if def.id == "c1_s0_b13" => {
                    ("刘备进入西侧营寨".into(), theme::TEXT_GOOD)
                }
                Condition::Reach { .. }
                    if matches!(def.id.as_str(), "c1_s0_b15" | "c1_s0_b15_f133") =>
                {
                    ("刘备占领东北粮仓".into(), theme::TEXT_GOOD)
                }
                _ => (text::condition_text(c, name), theme::TEXT),
            })
            .collect();
        for (_, label, color) in self.maicheng_exits() {
            victory.push((label.into(), color));
        }
        if self.state.units.iter().any(|u| u.is_hulao_boss()) {
            victory.push(("击退吕布".into(), theme::TEXT_GOOD));
        } else if victory.is_empty() {
            victory.push(("—".into(), theme::TEXT_DIM));
        }
        let mut defeat: Vec<(String, Color)> = Vec::new();
        match self.state.units.iter().find(|u| u.lord) {
            Some(l) => defeat.push((format!("{}撤退", l.name), theme::TEXT)),
            // A troop fought without the lord is lost when it has retreated.
            None => defeat.push(("我军全灭".into(), theme::TEXT)),
        }
        defeat.extend(
            def.defeat
                .iter()
                .map(|c| (text::condition_text(c, name), theme::TEXT)),
        );
        defeat.push((format!("超过 {} 回合", self.state.turn_limit), theme::TEXT));
        let mut notes = Vec::new();
        if self.state.formation.is_some() {
            let base = def.front.map_or(0, |f| f.victory_souls);
            let pending = self.state.objective_souls();
            if base > 0 {
                let mut line = format!("魂魄 +{base}");
                if pending > 0 {
                    line.push_str(&format!("　已达成目标另加 {pending} 个"));
                }
                notes.push(("通关奖励", line, theme::TEXT_NAME));
            }
            if let Some((_, _, amount, _)) = self.field_target(true) {
                notes.push((
                    "南寨截援",
                    format!("任一我军停在绿框内，截援并额外得 {amount} 个魂魄"),
                    theme::TEXT_GOOD,
                ));
            }
            if let Some((_, _, amount, escort)) = self.field_target(false) {
                let who = if escort { "刘备" } else { "任一我军" };
                notes.push((
                    "奖励目标",
                    format!("{who}停在金框内，通关额外得 {amount} 个魂魄"),
                    theme::TEXT_GOOD,
                ));
            } else if let Some(exp) = self.state.scripted_bonus {
                // 已达成的旧战斗存档保留当时锁定的经验奖励。
                notes.push((
                    "奖励目标",
                    format!("已达成，胜利时存活我军经验 +{exp}"),
                    theme::TEXT_GOOD,
                ));
            }
            for e in &def.events {
                let Trigger::TurnStart { turn, .. } = e.trigger else {
                    continue;
                };
                if turn <= self.state.turn || !self.state.flags_allow(e) {
                    continue;
                }
                let count: usize = self
                    .state
                    .active_actions(&e.actions)
                    .iter()
                    .filter_map(|a| {
                        let EventAction::Spawn { group } = a else {
                            return None;
                        };
                        Some(
                            self.state
                                .units
                                .iter()
                                .filter(|u| {
                                    u.side == Side::Enemy && u.group.as_ref() == Some(group)
                                })
                                .count(),
                        )
                    })
                    .sum();
                if count > 0 {
                    notes.push((
                        "敌军动向",
                        format!("第 {turn} 回合伏兵最多 {count} 队"),
                        theme::TEXT_ACCENT,
                    ));
                }
            }
        }
        if let Some((turn, count)) = self.state.next_reserves() {
            let remaining = self.state.pursuit_remaining();
            if remaining > 0 {
                notes.push((
                    "东路追兵",
                    format!("尚有 {remaining} 队在途，第 {turn} 回合将到 {count} 队"),
                    theme::TEXT_ACCENT,
                ));
            } else {
                notes.push((
                    "敌军动向",
                    format!("第 {turn} 回合最多增援 {count} 队"),
                    theme::TEXT_ACCENT,
                ));
            }
        } else if self.state.formation.is_some() && def.front.is_some_and(|f| f.pursuit.is_some()) {
            notes.push(("东路追兵", "追兵已全部入场".into(), theme::TEXT));
        }
        if let Some(b) = &def.bonus {
            let (line, color) = if self.state.bonus_done {
                (format!("{}（已达成）", b.desc), theme::TEXT_GOOD)
            } else {
                (format!("{}（经验 +{}）", b.desc, b.exp), theme::TEXT)
            };
            notes.push(("奖励目标", line, color));
        }
        Orders {
            victory,
            defeat,
            notes,
        }
    }

    // Populate the glyph atlas before rendering the first board and its window.
    // Measuring a whole run prevents a texture upload per new character.
    pub(super) fn warm_orders(&self, gfx: &Gfx) {
        gfx.text_width(&self.def().name, FontId::Main, 2);
        gfx.text_width(self.state.objective_text(&self.pack), FontId::Main, 1);
        gfx.text_width("胜利条件失败条件出战返回", FontId::Main, 1);
        gfx.text_width(
            "第回合达成其一我军阶段点击或回车0123456789 /",
            FontId::Small,
            1,
        );
        let orders = self.orders();
        for (line, _) in orders.victory.iter().chain(&orders.defeat) {
            gfx.text_width(line, FontId::Main, 1);
        }
        for (heading, line, _) in orders.notes {
            gfx.text_width(heading, FontId::Small, 1);
            gfx.text_width(&line, FontId::Small, 1);
        }
    }

    pub(super) fn draw_objective(&self, ctx: &Ctx) {
        let gfx = &ctx.gfx;
        let orders = self.orders();
        let size = gfx.size();
        let w = (size.x - 24.).min(420.);
        let split = if orders.victory.len() > orders.defeat.len() {
            0.57
        } else {
            0.50
        };
        let left = ((w - 44.) * split).round();
        let right = w - 44. - left;
        let summary = gfx.wrap(
            self.state.objective_text(&self.pack),
            FontId::Main,
            1,
            w - 40.,
        );
        let wrap = |lines: &[Line], width| {
            let mut rows = Vec::new();
            for (line, color) in lines {
                for (i, part) in gfx
                    .wrap(line, FontId::Main, 1, width - 13.)
                    .into_iter()
                    .enumerate()
                {
                    rows.push((part, *color, i == 0));
                }
            }
            rows
        };
        let victory = wrap(&orders.victory, left);
        let defeat = wrap(&orders.defeat, right);
        let mut notes = Vec::new();
        for (label, line, color) in &orders.notes {
            for (i, part) in gfx
                .wrap(line, FontId::Small, 1, w - 90.)
                .into_iter()
                .enumerate()
            {
                notes.push((if i == 0 { *label } else { "" }, part, *color));
            }
        }
        let rows = victory.len().max(defeat.len()) as f32;
        let head = 48. + 16. * summary.len() as f32;
        let extras = if notes.is_empty() {
            0.
        } else {
            notes.len() as f32 * 15. + 9.
        };
        let fixed = head + 76. + extras;
        let step = ((size.y - fixed - 12.) / rows.max(1.)).clamp(14., 19.);
        let h = fixed + step * rows;
        let r = Rect::new(
            ((size.x - w) * 0.5).round(),
            ((size.y - h) * 0.5).round(),
            w,
            h,
        );
        draw_window(r);
        let small = TextStyle::small(theme::TEXT_DIM);
        let name = gfx.elide(&self.def().name, FontId::Main, 2, w - 82.);
        let title = TextStyle::main(theme::TEXT_NAME).size(2);
        let tx = (w - gfx.text_width(&name, FontId::Main, 2)) * 0.5;
        let gold = theme::BORDER_LIGHT;
        let clear = gold.with_alpha(0.);
        for (x, a, b) in [
            (r.x + 17., clear, gold),
            (r.right() - tx + 11., gold, clear),
        ] {
            fill_gradient_h(Rect::new(x, r.y + 23., tx - 28., 0.8), a, b);
        }
        for x in [r.x + tx - 11., r.right() - tx + 11.] {
            draw_poly(x, r.y + 23., 4, 2., 0., gold);
        }
        gfx.text_aligned(&name, r.x, r.y + 7., w, Align::Center, title);
        for (i, line) in summary.iter().enumerate() {
            gfx.text_aligned(
                line,
                r.x,
                r.y + 39. + i as f32 * 16.,
                w,
                Align::Center,
                TextStyle::main(theme::TEXT),
            );
        }

        let y = r.y + head;
        draw_divider(r.x + 14., y, w - 28.);
        let divider = r.x + 22. + left;
        fill_rect(
            Rect::new(divider, y + 10., 0.6, rows * step + 17.),
            gold.with_alpha(0.35),
        );
        let section = |x: f32, width: f32, won: bool, lines: &[(String, Color, bool)]| {
            let (label, icon, accent) = if won {
                ("胜利条件", "atk", Color::from_hex(0x9ae2c3))
            } else {
                ("失败条件", "def", Color::from_hex(0xffa38a))
            };
            let top = y + 9.;
            fill_gradient_h(
                Rect::new(x, top, width, 18.),
                accent.with_alpha(0.14),
                accent.with_alpha(0.),
            );
            draw_icon(ctx, icon, vec2(x + 3., top + 1.));
            gfx.text(label, x + 23., top + 1., TextStyle::main(accent));
            if won && self.def().victory.len() > 1 {
                gfx.text("达成其一", x + 80., top + 3., small);
            }
            for (i, (line, color, bullet)) in lines.iter().enumerate() {
                let base = y + 32. + i as f32 * step;
                if *bullet {
                    draw_poly(x + 5., base + 8., 4, 1.6, 0., accent.with_alpha(0.85));
                }
                gfx.text(line, x + 13., base, TextStyle::main(*color));
            }
        };
        section(r.x + 15., left, true, &victory);
        section(divider + 7., right, false, &defeat);

        let bottom = r.bottom() - 36.;
        if !notes.is_empty() {
            draw_divider(r.x + 14., bottom - extras, w - 28.);
            for (i, (label, line, color)) in notes.iter().enumerate() {
                let top = bottom - extras + 6. + 15. * i as f32;
                gfx.text(label, r.x + 18., top, small);
                gfx.text(line, r.x + 72., top, small.color(*color));
            }
        }
        draw_divider(r.x + 14., bottom, w - 28.);
        let turns = text::turn_text(
            self.state.turn.min(self.state.turn_limit),
            self.state.turn_limit,
        );
        draw_icon(ctx, "item_drum", vec2(r.x + 17., bottom + 8.));
        gfx.text(&turns, r.x + 37., bottom + 10., small.color(theme::TEXT));
        let start = matches!(self.stage, Stage::Objective);
        let button = Rect::new(r.right() - 91., bottom + 5., 76., 23.);
        let hot = ctx.input.pointer().is_some_and(|p| button.contains(p));
        let top = if hot { 0xd4512c } else { 0xa43420 };
        fill_gradient_v(button, Color::from_hex(top), Color::from_hex(0x53170f));
        stroke_rect(button, if hot { theme::TEXT_NAME } else { gold });
        let (hint, action) = if start {
            ("点击或回车", "出  战")
        } else {
            ("点击或 Esc", "返  回")
        };
        gfx.text_aligned(hint, r.x, bottom + 10., w - 101., Align::Right, small);
        gfx.text_aligned(
            action,
            button.x,
            button.y + 3.,
            button.w,
            Align::Center,
            TextStyle::main(theme::TEXT_NAME),
        );
    }
}
