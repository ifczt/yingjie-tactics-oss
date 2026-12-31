//! Chinese labels and forecasts for the battle screen.
use hero_core::battle::{AttackForecast, DefeatReason, StrategyForecast, Weather};
use hero_core::battledef::{Condition, Side};

pub fn subject(word: &str) -> String {
    word.to_owned()
}
pub fn object(word: &str) -> String {
    word.to_owned()
}

pub fn side_name(side: Side) -> &'static str {
    match side {
        Side::Player => "我军",
        Side::Ally => "友军",
        Side::Enemy => "敌军",
    }
}

/// Phase banner title: `敌军阶段`.
pub fn phase_title(side: Side) -> String {
    format!("{}阶段", side_name(side))
}

/// Phase banner subtitle: `第 3 回合 / 30`.
pub fn turn_text(turn: u32, limit: u32) -> String {
    format!("第 {turn} 回合 / {limit}")
}

pub fn weather_name(w: Weather) -> &'static str {
    match w {
        Weather::Clear => "晴",
        Weather::Cloudy => "阴",
        Weather::Rain => "雨",
    }
}

/// Icon key of a weather (`docs/ASSETS.md`).
pub fn weather_icon(w: Weather) -> &'static str {
    match w {
        Weather::Clear => "weather_clear",
        Weather::Cloudy => "weather_cloudy",
        Weather::Rain => "weather_rain",
    }
}

/// One condition of the objective window. `name` resolves a unit reference (tag or officer id)
/// to a display name.
pub fn condition_text(c: &Condition, name: impl Fn(&str) -> String) -> String {
    match c {
        Condition::DefeatAll => "歼灭敌军".into(),
        Condition::DefeatUnit { target } => format!("击败{}", name(target)),
        Condition::DefeatCommander => "击败敌军主将".into(),
        Condition::Reach {
            who,
            pos,
            radius,
            to,
        } => {
            let who = who.as_deref().map(&name).unwrap_or_else(|| "我军".into());
            let place = if let Some(to) = to {
                format!("区域 ({}, {})–({}, {})", pos.x, pos.y, to.x, to.y)
            } else if *radius > 0 {
                format!("距 ({}, {}) 不超过 {} 格", pos.x, pos.y, radius)
            } else {
                format!("坐标 ({}, {})", pos.x, pos.y)
            };
            format!("{}抵达{place}", subject(&who))
        }
        Condition::SurviveTurns { turns } => format!("坚守 {turns} 回合"),
        Condition::UnitRetreated { target } => format!("{}撤退", name(target)),
    }
}

/// Why a battle was lost, for the result window.
pub fn defeat_text(reason: DefeatReason, lord: Option<&str>) -> String {
    match reason {
        DefeatReason::LordRetreated => match lord {
            Some(l) => format!("{}已撤退", subject(l)),
            None => "主帅已撤退".into(),
        },
        DefeatReason::ArmyRetreated => "我军全体撤退".into(),
        DefeatReason::TurnLimit => "超过回合上限".into(),
        DefeatReason::Condition => "触发失败条件".into(),
        DefeatReason::Event => "战局不利".into(),
    }
}

/// Class affinity of an attack: `Some(true)` = advantage (▲), `Some(false)` = disadvantage (▼).
pub fn affinity_mark(affinity_pct: i32) -> Option<bool> {
    match affinity_pct {
        p if p < 100 => Some(true),
        p if p > 100 => Some(false),
        _ => None,
    }
}

/// Lines of the attack forecast window (without the affinity arrow, which is drawn).
pub struct AttackLines {
    /// `伤害 210`
    pub damage: String,
    /// `兵力 500 → 290` (or `→ 撤退` when the hit defeats the target).
    pub result: String,
    /// `反击 61% · 伤害 45` / `无法反击`.
    pub counter: String,
    pub defeats: bool,
}

pub fn attack_lines(f: &AttackForecast, target_hp: i32) -> AttackLines {
    let left = (target_hp - f.damage).max(0);
    let defeats = left == 0;
    AttackLines {
        damage: format!("伤害 {}", f.damage),
        result: if defeats {
            format!("兵力 {target_hp} → 撤退")
        } else {
            format!("兵力 {target_hp} → {left}")
        },
        counter: match f.counter {
            Some(c) => format!("反击 {}% · 伤害 {}", c.chance, c.damage),
            None => "无法反击".into(),
        },
        defeats,
    }
}

/// One line per affected unit in the strategy forecast: `命中 85% · 伤害 230`, `恢复 400`,
/// `命中 60%` (pure status/morale effects).
pub fn strategy_line(f: &StrategyForecast) -> String {
    let amount = if f.amount > 0 {
        Some(format!("伤害 {}", f.amount))
    } else if f.amount < 0 {
        Some(format!("恢复 {}", -f.amount))
    } else {
        None
    };
    match (f.chance >= 100, amount) {
        (true, Some(a)) => a,
        (true, None) => "成功率 100%".into(),
        (false, Some(a)) => format!("命中 {}% · {a}", f.chance),
        (false, None) => format!("命中 {}%", f.chance),
    }
}

/// `士气 +20` / `士气 -23`.
pub fn morale_text(delta: i32) -> String {
    format!("士气 {delta:+}")
}

/// Element label used in the strategy list.
pub fn element_name(element: Option<&str>) -> &'static str {
    match element {
        Some("fire") => "火计",
        Some("water") => "水计",
        Some("earth") => "地计",
        Some(_) => "特殊",
        None => "",
    }
}

/// Banner text of a found treasure: `获得豆！` / `获得金钱 100！` /
/// `获得焦热书和金钱 50！`.
pub fn treasure_text(item: Option<&str>, gold: i64) -> String {
    match (item, gold) {
        (Some(i), g) if g > 0 => format!("获得{i}和金钱 {g}！"),
        (Some(i), _) => format!("获得{}！", object(i)),
        (None, g) => format!("获得金钱 {g}！"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hero_core::battle::CounterForecast;
    use hero_core::geom::Pos;

    #[test]
    fn chinese_names_need_no_particle() {
        assert_eq!(subject("关羽"), "关羽");
        assert_eq!(object("焦热书"), "焦热书");
    }

    #[test]
    fn names() {
        assert_eq!(phase_title(Side::Enemy), "敌军阶段");
        assert_eq!(turn_text(3, 30), "第 3 回合 / 30");
        assert_eq!(weather_name(Weather::Rain), "雨");
        assert_eq!(weather_icon(Weather::Cloudy), "weather_cloudy");
        assert_eq!(element_name(Some("fire")), "火计");
        assert_eq!(element_name(None), "");
    }

    #[test]
    fn conditions() {
        let name = |r: &str| {
            if r == "hua_xiong" {
                "华雄".to_string()
            } else {
                r.to_string()
            }
        };
        assert_eq!(
            condition_text(
                &Condition::DefeatUnit {
                    target: "hua_xiong".into()
                },
                name
            ),
            "击败华雄"
        );
        assert_eq!(condition_text(&Condition::DefeatAll, name), "歼灭敌军");
        assert_eq!(
            condition_text(&Condition::SurviveTurns { turns: 10 }, name),
            "坚守 10 回合"
        );
        assert_eq!(
            condition_text(
                &Condition::Reach {
                    who: None,
                    pos: Pos::new(3, 4),
                    radius: 0,
                    to: None,
                },
                name
            ),
            "我军抵达坐标 (3, 4)"
        );
        assert_eq!(
            condition_text(
                &Condition::Reach {
                    who: Some("hua_xiong".into()),
                    pos: Pos::new(3, 4),
                    radius: 2,
                    to: None,
                },
                name
            ),
            "华雄抵达距 (3, 4) 不超过 2 格"
        );
        assert_eq!(
            condition_text(
                &Condition::Reach {
                    who: None,
                    pos: Pos::new(29, 10),
                    radius: 0,
                    to: Some(Pos::new(29, 14)),
                },
                name
            ),
            "我军抵达区域 (29, 10)–(29, 14)"
        );
        assert_eq!(
            defeat_text(DefeatReason::LordRetreated, Some("刘备")),
            "刘备已撤退"
        );
        assert_eq!(defeat_text(DefeatReason::TurnLimit, None), "超过回合上限");
    }

    #[test]
    fn attack_forecast_lines() {
        let f = AttackForecast {
            damage: 210,
            affinity: 75,
            counter: Some(CounterForecast {
                damage: 45,
                chance: 61,
            }),
        };
        let l = attack_lines(&f, 500);
        assert_eq!(l.damage, "伤害 210");
        assert_eq!(l.result, "兵力 500 → 290");
        assert_eq!(l.counter, "反击 61% · 伤害 45");
        assert!(!l.defeats);
        assert_eq!(affinity_mark(f.affinity), Some(true));
        assert_eq!(affinity_mark(125), Some(false));
        assert_eq!(affinity_mark(100), None);
        let f = AttackForecast {
            damage: 900,
            affinity: 100,
            counter: None,
        };
        let l = attack_lines(&f, 500);
        assert_eq!(l.result, "兵力 500 → 撤退");
        assert_eq!(l.counter, "无法反击");
        assert!(l.defeats);
    }

    #[test]
    fn strategy_forecast_lines() {
        let f = |chance, amount| StrategyForecast {
            unit: 0,
            chance,
            amount,
        };
        assert_eq!(strategy_line(&f(85, 230)), "命中 85% · 伤害 230");
        assert_eq!(strategy_line(&f(100, -400)), "恢复 400");
        assert_eq!(strategy_line(&f(60, 0)), "命中 60%");
        assert_eq!(strategy_line(&f(100, 0)), "成功率 100%");
        assert_eq!(morale_text(20), "士气 +20");
        assert_eq!(morale_text(-23), "士气 -23");
    }

    #[test]
    fn treasures() {
        assert_eq!(treasure_text(Some("豆"), 0), "获得豆！");
        assert_eq!(treasure_text(None, 100), "获得金钱 100！");
        assert_eq!(treasure_text(Some("焦热书"), 50), "获得焦热书和金钱 50！");
        assert_eq!(treasure_text(Some("豆"), 50), "获得豆和金钱 50！");
    }
}
