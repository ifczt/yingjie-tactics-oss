//! 隔离验收用的操作路线。只发玩家可用的指令，敌军、单挑和胜负都由主线结算。
use super::{player, Action, BattleState, Outcome, Pack, Pos, Side};

pub(super) const HULAO_SEED: u64 = 23;

/// 验收路线在内关前保留三次断岳，避免两格外耗尽策略值、被守军堵住。
pub(super) fn sishui_action(s: &BattleState, p: &Pack, unit: usize) -> Action {
    let wait = Action::Wait { unit };
    let plan = s
        .ai_actions(p, unit)
        .into_iter()
        .next()
        .unwrap_or_else(|| wait.clone());
    let actor = &s.units[unit];
    if actor.officer.as_deref() == Some("guan_yu")
        && actor.mp <= 24
        && matches!(plan, Action::Strategy { .. })
        && s.sentries().get(&8).is_some_and(|(alert, _)| !alert)
    {
        return s
            .attack_targets(p, unit, actor.pos)
            .into_iter()
            .min_by_key(|&target| s.units[target].hp)
            .map_or(wait, |target| Action::Attack { unit, target });
    }
    plan
}

pub(super) fn hulao(s: &BattleState, p: &Pack) -> Action {
    let g = s.find_unit("guan_yu").unwrap();
    let z = s.find_unit("zhang_fei").unwrap();
    let l = s.find_unit("liu_bei").unwrap();
    let lu = &s.units[s.find_unit("lu_bu").unwrap()];
    let ready = |id| player::can_command(s, id);
    let flank = [(g, Pos::new(5, 6)), (l, Pos::new(7, 6))];
    if let Some(to) = lu.taunt_tile() {
        // 骂阵后控制区会改变。先用副本验证两翼仍能赶上。
        if ready(z) && s.movement_range(p, z).tiles.contains_key(&to) {
            let mut trial = s.clone();
            let provoke = Action::Move { unit: z, to };
            let step = |(unit, to)| Action::Move { unit, to };
            let orders = [
                provoke.clone(),
                Action::Wait { unit: z },
                step(flank[0]),
                Action::Wait { unit: g },
                step(flank[1]),
            ];
            if orders.into_iter().all(|a| trial.apply(p, a).is_ok())
                && trial.outcome == Some(Outcome::Victory)
            {
                return provoke;
            }
        }
    } else {
        if ready(z) {
            return Action::Wait { unit: z };
        }
        for (unit, to) in flank {
            if ready(unit) {
                return if s.units[unit].moved {
                    Action::Wait { unit }
                } else {
                    Action::Move { unit, to }
                };
            }
        }
    }
    let Some((index, unit)) = [g, z, l].into_iter().enumerate().find(|(_, id)| ready(*id)) else {
        return Action::EndPhase;
    };
    let wait = Action::Wait { unit };
    let mut plan = s
        .ai_actions(p, unit)
        .into_iter()
        .next()
        .unwrap_or_else(|| wait.clone());
    let line = s.sentries();
    let actor = &s.units[unit];
    let targets = || s.attack_targets(p, unit, actor.pos).into_iter();
    // 为内关守军保留两次断岳和鼓舞。
    if !line[&10].0
        && ((unit == g && actor.mp < 23) || unit == l)
        && matches!(plan, Action::Strategy { .. })
    {
        plan = targets()
            .min_by_key(|&t| s.units[t].hp)
            .map_or_else(|| wait.clone(), |target| Action::Attack { unit, target });
    }
    let count = s
        .units
        .iter()
        .filter(|u| u.side == Side::Enemy && u.is_active())
        .count();
    if actor.moved || !line[&14].0 || count > 34 {
        return plan;
    }
    // 依托村庄抵挡内关兵，清出道路后在桥前展开。
    let goal = if count <= 5 {
        Pos::new(5 + index as i32, 9)
    } else {
        Pos::new(8, 10 + index as i32)
    };
    let range = s.movement_range(p, unit);
    let dest = range
        .tiles
        .keys()
        .filter(|t| t.manhattan(lu.pos) > if count <= 5 { 1 } else { 5 })
        .min_by_key(|t| (t.manhattan(goal), t.y.abs_diff(goal.y), t.x, t.y));
    match dest {
        Some(&to) if to != actor.pos => Action::Move { unit, to },
        _ if matches!(plan, Action::Move { .. }) => targets()
            .next()
            .map_or(wait, |target| Action::Attack { unit, target }),
        _ => plan,
    }
}

#[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
#[test]
fn hulao_full_battle() {
    use hero_core::{
        battle::BattleEvent,
        campaign::{CampaignState, Difficulty},
        pack::DirSource,
    };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
    let pack = Pack::load(&DirSource { root }).unwrap();
    // 简单难度、两路援军、购入平安符。固定早期存档的等级和装备，验证旧档仍可合围。
    let mut campaign = CampaignState::new_game(&pack);
    campaign.difficulty = Difficulty::Easy;
    campaign.gold = 500;
    campaign.buy(&pack, "camp_charm").unwrap();
    campaign.equip(&pack, "liu_bei", "camp_charm").unwrap();
    for (who, level, exp) in [("guan_yu", 7, 22), ("zhang_fei", 4, 83), ("liu_bei", 2, 12)] {
        let officer = campaign.officer_mut(who).unwrap();
        officer.level = level;
        officer.exp = exp;
    }
    campaign.deployed = ["guan_yu", "zhang_fei", "liu_bei"]
        .map(String::from)
        .to_vec();
    let mut s = BattleState::new(&pack, "c0_s0_b7_f0_f1", &campaign, HULAO_SEED).unwrap();
    s.begin(&pack);
    let mut seen = Vec::new();
    let mut marks = 0;
    let mut casts = 0;
    let mut signatures = std::collections::BTreeMap::new();
    for _ in 0..350 {
        if s.is_over() {
            break;
        }
        let events = if s.phase == Side::Player {
            let action = hulao(&s, &pack);
            s.apply(&pack, action).unwrap()
        } else {
            s.run_ai_phase(&pack)
        };
        for ev in events {
            match ev {
                BattleEvent::Drama { scene, .. } => seen.push(scene),
                BattleEvent::HalberdMark { .. } => marks += 1,
                BattleEvent::StrategyUsed { strategy, .. }
                    if strategy == hero_core::battle::PEERLESS_DANCE =>
                {
                    casts += 1
                }
                BattleEvent::StrategyUsed { strategy, .. }
                    if pack.strategies[&strategy].signature.is_some() =>
                {
                    *signatures
                        .entry(pack.strategies[&strategy].name.clone())
                        .or_insert(0) += 1;
                }
                _ => {}
            }
        }
    }
    assert_eq!(s.outcome, Some(Outcome::Victory));
    eprintln!("虎牢关武将施放次数 {signatures:?}");
    assert!(
        marks >= casts && casts > 0,
        "预警 {marks} 次，落戟 {casts} 次"
    );
    eprintln!(
        "虎牢关第 {} 回合合围，预警 {marks} 次，落戟 {casts} 次",
        s.turn
    );
    assert_eq!(
        seen,
        [
            "orig_c0_s0_b7_4",
            "orig_c0_s0_b7_3",
            "orig_c0_s0_b7_3_2",
            "c0_s0_b7_outro"
        ]
    );
}
