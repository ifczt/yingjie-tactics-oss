#![cfg(feature = "local-campaign")]

//! 虎牢关四条援军路线，使用启动器组装的主线数据和实际战斗指令。
use hero_core::{
    battle::{Action, ActiveStatus, BattleEvent, BattleState, Outcome, UnitState},
    battledef::{AiMode, Side},
    campaign::{CampaignState, Difficulty},
    data::StatusKind,
    drama::{DramaRunner, Step},
    geom::{Dir, Pos},
    pack::{DirSource, Pack},
};
use std::{collections::BTreeSet, sync::OnceLock};

const ROUTES: [&str; 4] = ["c0_s0_b7", "c0_s0_b7_f0", "c0_s0_b7_f1", "c0_s0_b7_f0_f1"];
const TAUNT: &str = "orig_c0_s0_b7_4";
const WIN: &str = "orig_c0_s0_b7_3";

fn pack() -> &'static Pack {
    static PACK: OnceLock<Pack> = OnceLock::new();
    PACK.get_or_init(|| {
        Pack::load(&DirSource {
            root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base"),
        })
        .expect("请用 ./dev.sh prepare 组装中文剧本")
    })
}
fn start(route: &str) -> BattleState {
    let mut s = BattleState::new(pack(), route, &CampaignState::new_game(pack()), 1).unwrap();
    s.begin(pack());
    s
}
fn scene(events: &[BattleEvent], name: &str) -> bool {
    events
        .iter()
        .any(|e| matches!(e, BattleEvent::Drama { scene, .. } if scene == name))
}
fn walk(s: &mut BattleState, who: &str, x: i32, y: i32) -> Vec<BattleEvent> {
    let unit = s.find_unit(who).unwrap();
    s.apply(
        pack(),
        Action::Move {
            unit,
            to: Pos::new(x, y),
        },
    )
    .unwrap()
}
fn advance(s: &mut BattleState) -> Vec<BattleEvent> {
    let mut events = s.apply(pack(), Action::EndPhase).unwrap();
    while s.phase != Side::Player && !s.is_over() {
        events.extend(s.run_ai_phase(pack()));
    }
    events
}
// 只留下主将，分别检查每一种接敌方式。
fn bridge(route: &str) -> BattleState {
    let mut s = start(route);
    for u in &mut s.units {
        if u.side == Side::Enemy && !u.commander {
            u.state = UnitState::Retreated;
        }
        match u.officer.as_deref() {
            Some("zhang_fei") => u.pos = Pos::new(6, 9),
            Some("guan_yu") => u.pos = Pos::new(5, 9),
            Some("liu_bei") => u.pos = Pos::new(7, 9),
            _ => {}
        }
    }
    s
}

#[test]
fn hulao_hints_stay_in_dialogue_on_both_hua_xiong_branches() {
    let p = pack();
    for route in ROUTES {
        assert_eq!(p.battles[route].objective, "攻下虎牢关");
    }
    for spared in [0, 1] {
        let mut c = CampaignState::new_game(p);
        c.flags.insert("hua_xiong_spared".into(), spared);
        let mut speakers = Vec::new();
        for scene in ["orig_c0_s0_b7_2", TAUNT] {
            let mut drama = DramaRunner::new(p, scene).unwrap();
            loop {
                match drama.next(p, &mut c).unwrap() {
                    Step::Line { speaker, text, .. } => {
                        assert!(!["格", "回合", "金框"].iter().any(|s| text.contains(s)));
                        speakers.push(speaker);
                    }
                    Step::Narration(line) => panic!("多余的攻略旁白：{line}"),
                    Step::End => break,
                    _ => {}
                }
            }
        }
        for name in ["刘备", "关羽"] {
            assert!(speakers.iter().any(|s| s == name));
        }
    }
}

#[test]
fn all_routes_have_eighty_valid_spawns_and_three_stronger_lines() {
    for route in ROUTES {
        let mut s = start(route);
        assert_eq!(
            s.sentries(),
            [(18, (false, 24)), (14, (false, 26)), (10, (false, 30))].into()
        );
        assert_eq!(s.units.iter().filter(|u| u.side == Side::Enemy).count(), 80);
        let mut cells = BTreeSet::new();
        let mut rank = [(0, 0, 0, 0); 3];
        for u in &s.units {
            assert!(cells.insert(u.pos));
            assert!(s
                .terrain_at(pack(), u.pos)
                .unwrap()
                .move_cost(&pack().class(&u.class).unwrap().move_type)
                .is_some());
            assert!(pack().battles[route]
                .treasures
                .iter()
                .all(|t| t.pos != u.pos));
            if u.side != Side::Enemy {
                continue;
            }
            let line = u.ai_pos.unwrap().y;
            assert!((line - 5..line).contains(&u.pos.y));
            assert_eq!(u.ai, AiMode::Hold);
            let i = [18, 14, 10].iter().position(|&n| n == line).unwrap();
            if !u.commander {
                assert_eq!(u.level, [3, 5, 7][i]);
            }
            if u.officer.is_none() && u.class != "archer" {
                let (n, h, a, d) = &mut rank[i];
                *n += 1;
                *h += u.hp;
                *a += s.attack_power(pack(), u.id);
                *d += s.defense_power(pack(), u.id);
            }
        }
        for (n, h, a, d) in &mut rank {
            *h /= *n;
            *a /= *n;
            *d /= *n;
        }
        for pair in rank.windows(2) {
            let [(_, h, a, d), (_, hh, aa, dd)] = pair else {
                unreachable!()
            };
            assert!(h < hh && a < aa && d < dd);
        }
        let lu = s.find_unit("lu_bu").unwrap();
        assert_eq!(s.units[lu].taunt_tile(), Some(Pos::new(6, 7)));
        assert!(!advance(&mut s)
            .iter()
            .any(|e| matches!(e, BattleEvent::Moved { .. } | BattleEvent::Strike { .. })));
    }
}

#[test]
fn only_player_movement_wakes_each_line_and_never_lures_lu_bu_by_itself() {
    for y in [19, 18, 15, 14, 11, 10] {
        let mut s = start(ROUTES[3]);
        let g = s.find_unit("guan_yu").unwrap();
        let b = s.find_unit("lu_bu").unwrap();
        for p in [Pos::new(11, y), Pos::new(11, y + 1)] {
            if let Some(id) = s.unit_at(p) {
                s.units[id].state = UnitState::Retreated;
            }
        }
        s.units[g].pos = Pos::new(11, y + 1);
        walk(&mut s, "guan_yu", 11, y);
        for (line, (awake, _)) in s.sentries() {
            assert_eq!(awake, y <= line);
        }
        assert_eq!(s.units[b].ai, AiMode::Hold);
        let loaded: BattleState = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(s.sentries(), loaded.sentries());
    }
    let mut s = start(ROUTES[3]);
    s.apply(pack(), Action::EndPhase).unwrap();
    walk(&mut s, "gongsun_zan", 15, 17);
    assert!(s.sentries().values().all(|(awake, _)| !*awake));
}

#[test]
fn tenfold_stats_follow_difficulty_and_only_apply_at_hulao() {
    let p = pack();
    for difficulty in Difficulty::ALL {
        let mut c = CampaignState::new_game(p);
        c.difficulty = difficulty;
        let mut s = BattleState::new(p, ROUTES[0], &c, 1).unwrap();
        let b = s.find_unit("lu_bu").unwrap();
        let u = &s.units[b];
        assert_eq!(u.hp, u.max_hp);
        assert_eq!(u.hp, 10 * (500 + 60 * (u.level as i32 - 1)));
        let atk = s.attack_power(p, b);
        let def = s.defense_power(p, b);
        s.units[b].tag = None;
        assert_eq!(atk, 10 * s.attack_power(p, b));
        assert_eq!(def, 10 * s.defense_power(p, b));
        let later = BattleState::new(p, "c1_s3_b4", &c, 1).unwrap();
        assert!(!later.units[later.find_unit("lu_bu").unwrap()].is_hulao_boss());
    }
}

#[test]
fn taunt_uses_only_zhang_feis_destination_exactly_two_tiles_in_front() {
    for (who, x, y) in [
        ("liu_bei", 6, 7),
        ("guan_yu", 6, 7),
        ("zhang_fei", 5, 7),
        ("zhang_fei", 7, 6),
        ("zhang_fei", 8, 5),
        ("zhang_fei", 6, 8),
        ("zhang_fei", 5, 6),
    ] {
        let mut s = bridge(ROUTES[0]);
        let b = s.find_unit("lu_bu").unwrap();
        let ev = walk(&mut s, who, x, y);
        assert!(!scene(&ev, TAUNT));
        assert_eq!(s.units[b].ai, AiMode::Hold);
        assert!(!s.is_over());
    }
    let mut s = bridge(ROUTES[0]);
    let b = s.find_unit("lu_bu").unwrap();
    s.units[b].facing = Dir::Right;
    assert!(scene(&walk(&mut s, "zhang_fei", 8, 5), TAUNT));
    assert_eq!(s.units[b].pos, Pos::new(7, 5));
}

#[test]
fn waiting_past_turn_eighteen_cannot_replace_the_taunt() {
    let mut s = bridge(ROUTES[0]);
    let b = s.find_unit("lu_bu").unwrap();
    for turn in 2..=20 {
        let events = advance(&mut s);
        assert_eq!(s.turn, turn);
        assert!(!scene(&events, TAUNT));
        assert_eq!(s.units[b].ai, AiMode::Hold);
        assert_eq!(s.units[b].pos, Pos::new(6, 5));
    }
    assert!(scene(&walk(&mut s, "zhang_fei", 6, 7), TAUNT));
}

#[test]
fn charge_then_both_flanks_wins_once_and_preserves_the_campaign_reward() {
    for route in ROUTES {
        let mut s = bridge(route);
        let z = s.find_unit("zhang_fei").unwrap();
        let b = s.find_unit("lu_bu").unwrap();
        let level = s.units[z].level;
        let e = walk(&mut s, "zhang_fei", 6, 7);
        assert!(
            matches!(&e[..], [BattleEvent::Moved{unit,..},BattleEvent::Drama{scene,..},BattleEvent::Moved{unit:boss,path}] if *unit==z && scene==TAUNT && *boss==b && path==&[Pos::new(6,5),Pos::new(6,6)])
        );
        assert_eq!(s.units[b].ai, AiMode::Aggressive);
        assert_eq!(s.units[b].taunt_tile(), None);
        assert!(!s.is_over());
        s.apply(pack(), Action::Wait { unit: z }).unwrap();
        let mut s: BattleState = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert!(!scene(&walk(&mut s, "guan_yu", 5, 6), TAUNT));
        assert_eq!(s.brothers_beside(b), 2);
        assert!(!s.is_over());
        s.apply(
            pack(),
            Action::Wait {
                unit: s.find_unit("guan_yu").unwrap(),
            },
        )
        .unwrap();
        let ev = walk(&mut s, "liu_bei", 7, 6);
        assert!(scene(&ev, WIN));
        assert_eq!(s.outcome, Some(Outcome::Victory));
        assert_eq!(s.units[z].level, level + 1);
        assert_eq!(s.flag("orig_c0_s0_b7_ended"), 1);
        assert!(!s.units[b].is_active());
        assert!(s.apply(pack(), Action::EndPhase).is_err());
        let mut c = CampaignState::new_game(pack());
        c.jump(pack(), &format!("{route}_battle")).unwrap();
        c.apply_battle_result(pack(), &s);
        assert_eq!(c.advance(pack()).unwrap(), "c0_s0_b8");
    }
}

#[test]
fn walking_straight_up_to_lu_bu_checks_both_brothers_immediately() {
    for mask in 0..4 {
        let mut s = bridge(ROUTES[3]);
        let b = s.find_unit("lu_bu").unwrap();
        let z = s.find_unit("zhang_fei").unwrap();
        for (bit, name, x) in [(1, "liu_bei", 7), (2, "guan_yu", 5)] {
            let id = s.find_unit(name).unwrap();
            s.units[id].pos = Pos::new(x, if mask & bit != 0 { 5 } else { 6 });
        }
        let events = walk(&mut s, "zhang_fei", 6, 6);
        // The path passes through the taunt square. Only the final position counts.
        assert!(!scene(&events, TAUNT));
        assert_eq!(scene(&events, WIN), mask == 3);
        assert_eq!(scene(&events, "hulao_vs_zhang_fei"), mask != 3);
        assert_eq!(s.units[z].is_active(), mask == 3);
        assert_eq!(s.units[b].is_active(), mask != 3);
        assert_eq!(s.outcome == Some(Outcome::Victory), mask == 3);
        if mask != 3 {
            assert!(matches!(s.outcome, Some(Outcome::Defeat(_))));
            assert_eq!(s.flag("orig_c0_s0_b7_ended"), 0);
            assert_eq!(s.units[z].level, 1);
        }
    }
}

#[test]
fn incomplete_charge_is_punished_at_enemy_phase_before_normal_attacks() {
    let mut s = bridge(ROUTES[0]);
    walk(&mut s, "zhang_fei", 6, 7);
    walk(&mut s, "guan_yu", 5, 6);
    assert_eq!(s.outcome, None);
    let ev = advance(&mut s);
    assert!(scene(&ev, "hulao_vs_zhang_fei"));
    assert!(scene(&ev, "hulao_vs_guan_yu"));
    assert!(!scene(&ev, WIN));
    assert!(!ev.iter().any(|e| matches!(e, BattleEvent::Strike { .. })));
    assert!(matches!(s.outcome, Some(Outcome::Defeat(_))));
    for who in ["zhang_fei", "guan_yu"] {
        assert!(!s.units[s.find_unit(who).unwrap()].is_active());
    }
}

#[test]
fn enemy_challenges_each_adjacent_opponent_including_allies() {
    for who in ["liu_bei", "guan_yu", "zhang_fei", "gongsun_zan", "tao_qian"] {
        let mut s = bridge(ROUTES[3]);
        let id = s.find_unit(who).unwrap();
        let ally = s.units[id].side == Side::Ally;
        s.units[id].pos = Pos::new(6, 6);
        s.phase = Side::Ally;
        let ev = s.apply(pack(), Action::EndPhase).unwrap();
        assert!(scene(&ev, &format!("hulao_vs_{who}")));
        assert!(ev.contains(&BattleEvent::Retreated { unit: id }));
        assert_eq!(s.outcome.is_none(), ally);
        assert!(!scene(&ev, WIN));
    }
    let mut s = bridge(ROUTES[0]);
    for (who, pos) in [
        ("zhang_fei", (6, 6)),
        ("guan_yu", (5, 5)),
        ("liu_bei", (7, 5)),
    ] {
        let id = s.find_unit(who).unwrap();
        s.units[id].pos = Pos::new(pos.0, pos.1);
    }
    // Directly enter the enemy phase, as when restoring a phase boundary.
    s.phase = Side::Ally;
    let ev = s.apply(pack(), Action::EndPhase).unwrap();
    assert!(scene(&ev, WIN));
    assert!(!ev
        .iter()
        .any(|e| matches!(e,BattleEvent::Drama{scene,..} if scene.starts_with("hulao_vs_"))));
    assert_eq!(s.outcome, Some(Outcome::Victory));
}

#[test]
fn blocked_charge_does_not_jump_through_a_guard_and_contact_after_marching_duels() {
    let mut s = bridge(ROUTES[0]);
    let guard = s.find_unit("hou_cheng").unwrap();
    let b = s.find_unit("lu_bu").unwrap();
    s.units[guard].state = UnitState::Active;
    s.units[guard].pos = Pos::new(6, 6);
    let ev = walk(&mut s, "zhang_fei", 6, 7);
    assert!(scene(&ev, TAUNT));
    assert_eq!(s.units[b].pos, Pos::new(6, 5));
    assert_eq!(s.units[b].ai, AiMode::Aggressive);
    assert_eq!(s.unit_at(Pos::new(6, 6)), Some(guard));
    s.units[guard].state = UnitState::Retreated;
    let ev = advance(&mut s);
    assert!(!scene(&ev, TAUNT));
    assert!(scene(&ev, "hulao_vs_zhang_fei"));
    assert!(matches!(s.outcome, Some(Outcome::Defeat(_))));
    assert_eq!(s.units[b].pos, Pos::new(6, 6));
}

#[test]
fn attack_strategy_and_morale_cannot_bypass_the_duel() {
    for strategy in [false, true] {
        let mut s = bridge(ROUTES[0]);
        let g = s.find_unit("guan_yu").unwrap();
        let b = s.find_unit("lu_bu").unwrap();
        s.units[b].hp = 1;
        s.units[b].morale = 0;
        s.units[b].statuses.push(ActiveStatus {
            status: StatusKind::Confused,
            turns: 2,
        });
        walk(&mut s, "guan_yu", 5, 5);
        let target = s.units[b].pos;
        let action = if strategy {
            assert_eq!(
                s.forecast_strategy(pack(), g, "crescent", target)[0].amount,
                0
            );
            Action::Strategy {
                unit: g,
                strategy: "crescent".into(),
                target,
            }
        } else {
            assert_eq!(s.forecast_attack(pack(), g, b).damage, 0);
            Action::Attack { unit: g, target: b }
        };
        let ev = s.apply(pack(), action).unwrap();
        assert!(!ev.contains(&BattleEvent::Retreated { unit: b }));
        assert_eq!(s.units[b].hp, 1);
        assert!(s.units[b].is_active());
        assert!(!s.is_over());
    }
}

#[test]
fn resuming_an_older_roster_preserves_hp_fraction_and_upgrades_only_once() {
    let mut s = bridge(ROUTES[0]);
    let b = s.find_unit("lu_bu").unwrap();
    let lu = &mut s.units[b];
    lu.tag = None;
    lu.ai_pos = None;
    lu.max_hp = 800;
    lu.hp = 400;
    s.fired = vec![true, false, true];
    s.resume_hulao(pack());
    assert_eq!((s.units[b].hp, s.units[b].max_hp), (4000, 8000));
    assert_eq!(s.fired, [true, false]);
    let upgraded = s.clone();
    s.resume_hulao(pack());
    assert_eq!(s, upgraded);
    assert!(scene(&walk(&mut s, "zhang_fei", 6, 7), TAUNT));
    assert!(scene(&advance(&mut s), "hulao_vs_zhang_fei"));
}

// 三英横排推进，张飞在中央，内关出动。故意留出一个完整回合供玩家拆阵。
fn marked(route: &str) -> BattleState {
    let mut s = bridge(route);
    let z = s.find_unit("zhang_fei").unwrap();
    let b = s.find_unit("lu_bu").unwrap();
    s.units[z].pos = Pos::new(6, 10);
    walk(&mut s, "zhang_fei", 6, 9);
    let target = Pos::new(6, 9);
    let events = advance(&mut s);
    assert!(events.contains(&BattleEvent::HalberdMark { target }));
    assert!(!events
        .iter()
        .any(|e| matches!(e, BattleEvent::StrategyUsed { caster, .. } if *caster == b)));
    assert_eq!(s.halberd_mark, Some(target));
    assert_eq!(s.halberd_tiles().count(), 5);
    assert_eq!(s.units[b].taunt_tile(), Some(Pos::new(6, 7)));
    s
}

fn dance(events: &[BattleEvent]) -> Option<&[hero_core::battle::StrategyHit]> {
    events.iter().find_map(|e| match e {
        BattleEvent::StrategyUsed { strategy, hits, .. }
            if strategy == hero_core::battle::PEERLESS_DANCE =>
        {
            Some(hits.as_slice())
        }
        _ => None,
    })
}

#[test]
fn guard_waits_for_the_inner_line_and_a_target_in_range() {
    let mut s = bridge(ROUTES[0]);
    let lu = s.find_unit("lu_bu").unwrap();
    let z = s.find_unit("zhang_fei").unwrap();
    let no_mark = |s: &mut BattleState| {
        let events = advance(s);
        assert!(!events
            .iter()
            .any(|e| matches!(e, BattleEvent::HalberdMark { .. })));
        assert!(s.halberd_mark.is_none());
        assert_eq!(s.signature_cooldown(lu), 0);
    };
    // 只有实际走入内关才能惊动守军。
    no_mark(&mut s);
    walk(&mut s, "zhang_fei", 6, 10);
    assert!(s.sentries()[&10].0);
    for u in &mut s.units {
        if u.side == Side::Player {
            u.pos.y = 13;
        }
    }
    no_mark(&mut s);
    let edge = s.units[lu].pos.offset(0, 7);
    s.units[z].pos = edge;
    assert!(advance(&mut s).contains(&BattleEvent::HalberdMark { target: edge }));
}

#[test]
fn halberd_warns_then_hits_the_saved_cross_once_and_recharges() {
    let mut s = marked(ROUTES[0]);
    let b = s.find_unit("lu_bu").unwrap();
    let mut load: BattleState = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    assert_eq!(s, load);
    // 在敌军阶段开始时检查伤害。进入下个我军阶段会触发刘备的恢复光环。
    let events = s.apply(pack(), Action::EndPhase).unwrap();
    assert_eq!(events, load.apply(pack(), Action::EndPhase).unwrap());
    assert_eq!(s, load);
    let hits = dance(&events).unwrap();
    assert_eq!(hits.len(), 3);
    for h in hits {
        let u = &s.units[h.unit];
        let center = u.pos == Pos::new(6, 9);
        assert_eq!(h.damage, u.max_hp * if center { 35 } else { 18 } / 100);
        assert!(h.morale <= if center { -12 } else { -6 });
        assert_eq!(u.hp, u.max_hp - h.damage);
    }
    assert!(s.halberd_mark.is_none());
    s.run_ai_phase(pack());
    assert_eq!(s.signature_cooldown(b), 1);
    assert!(dance(&advance(&mut s)).is_none());
    assert_eq!(s.halberd_mark, None);
    assert_eq!(s.signature_cooldown(b), 0);
    assert!(advance(&mut s).contains(&BattleEvent::HalberdMark {
        target: Pos::new(6, 9)
    }));
    assert_eq!(s.units[b].taunt_tile(), Some(Pos::new(6, 7)));
}

#[test]
fn cross_does_not_follow_escapees_and_hits_new_occupants_only() {
    let mut s = marked(ROUTES[0]);
    walk(&mut s, "liu_bei", 8, 9);
    walk(&mut s, "guan_yu", 4, 9);
    walk(&mut s, "zhang_fei", 6, 11);
    let mut empty = s.clone();
    assert!(dance(&advance(&mut empty)).unwrap().is_empty());
    assert!(empty
        .units
        .iter()
        .all(|u| !u.is_active() || u.hp == u.max_hp));
    let g = s.find_unit("guan_yu").unwrap();
    s.units[g].pos = Pos::new(6, 9);
    let guard = s.find_unit("hou_cheng").unwrap();
    s.units[guard].state = UnitState::Active;
    s.units[guard].pos = Pos::new(6, 8);
    let events = s.apply(pack(), Action::EndPhase).unwrap();
    let hits = dance(&events).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].unit, g);
    assert_eq!(hits[0].damage, s.units[g].max_hp * 35 / 100);
    assert_eq!(s.units[guard].hp, s.units[guard].max_hp);
}

#[test]
fn taunting_during_charge_interrupts_without_changing_encirclement() {
    for route in ROUTES {
        let mut s = marked(route);
        let ev = walk(&mut s, "zhang_fei", 6, 7);
        assert!(scene(&ev, TAUNT));
        assert!(s.halberd_mark.is_none());
        let mut incomplete = s.clone();
        let failure = advance(&mut incomplete);
        assert!(dance(&failure).is_none());
        assert!(scene(&failure, "hulao_vs_zhang_fei"));
        walk(&mut s, "guan_yu", 5, 6);
        assert!(scene(&walk(&mut s, "liu_bei", 7, 6), WIN));
        assert_eq!(s.outcome, Some(Outcome::Victory));
    }
}

#[test]
fn a_lethal_dance_plays_before_retreat_and_ends_the_battle() {
    let mut s = marked(ROUTES[0]);
    let z = s.find_unit("zhang_fei").unwrap();
    s.units[z].hp = 2;
    let events = advance(&mut s);
    let cast=events.iter().position(|e|matches!(e,BattleEvent::StrategyUsed{caster,..} if s.units[*caster].is_hulao_boss())).unwrap();
    let retreat = events
        .iter()
        .position(|e| *e == BattleEvent::Retreated { unit: z })
        .unwrap();
    assert!(cast < retreat);
    assert_eq!(s.units[z].hp, 0);
    assert!(matches!(s.outcome, Some(Outcome::Defeat(_))));
    assert!(s.halberd_mark.is_none());
}

#[test]
fn compare_the_two_passes_and_check_invitation_scopes() {
    let p = pack();
    for route in ROUTES {
        let prev = route.replace("b7", "b5");
        let s = start(route);
        let first = start(&prev);
        let garrison = |s: &BattleState| {
            let army: Vec<_> = s
                .units
                .iter()
                .filter(|u| u.side == Side::Enemy && u.is_active())
                .collect();
            (
                army.len(),
                army.iter().map(|u| u.max_hp).sum::<i32>(),
                army.iter()
                    .filter(|u| !u.commander)
                    .map(|u| u.max_hp)
                    .sum::<i32>(),
            )
        };
        let (a, b) = (garrison(&first), garrison(&s));
        eprintln!("{route} 守军人数、总兵力、扣除主将后兵力　汜水关 {a:?}　虎牢关 {b:?}");
        assert_eq!((a.0, b.0), (60, 80));
        assert!(b.2 > a.2);
        assert_eq!(first.turn_limit, s.turn_limit);
        let signatures: Vec<_> = first
            .units
            .iter()
            .filter_map(|u| {
                first
                    .signature(p, u.id)
                    .map(|s| (u.officer.as_deref(), s.id.as_str()))
            })
            .collect();
        assert_eq!(
            signatures,
            [
                (Some("hu_zhen"), "art_hu_zhen"),
                (Some("zhao_cen"), "art_zhao_cen"),
                (Some("li_su"), "persuasion"),
            ]
        );
        for (officer, skill) in signatures {
            let unit = first.find_unit(officer.unwrap()).unwrap();
            assert!(!first.usable_strategies(p, unit).iter().any(|s| s == skill));
            let mut awake = first.clone();
            awake.units[unit].ai = AiMode::Aggressive;
            assert!(awake.usable_strategies(p, unit).iter().any(|s| s == skill));
        }
        let mut active = Vec::new();
        for u in &s.units {
            if let Some(skill) = s.signature(p, u.id) {
                assert_eq!(
                    skill.signature.as_ref().unwrap().officer,
                    u.officer.as_deref().unwrap()
                );
                assert!(s.strategy_targets(p, u.id, &skill.id, u.pos).is_empty());
                active.push(skill.id.as_str());
            }
        }
        for skill in ["pincer", "xiaoyao_roar", "double_shot", "remount"] {
            assert!(active.contains(&skill));
        }
        assert_eq!(active.contains(&"xuzhou_relief"), route.contains("f1"));
        assert_eq!(active.contains(&"white_riders"), route.contains("f0"));
        assert!(!active.contains(&"peerless_dance"));
    }
}

fn field() -> BattleState {
    let mut s = start(ROUTES[3]);
    for u in &mut s.units {
        if !u.is_hulao_boss() && u.side != Side::Player {
            u.state = UnitState::Hidden;
        }
        if !u.is_hulao_boss() {
            u.ai = AiMode::Aggressive;
        }
        u.acted = false;
        u.moved = true;
    }
    s.phase = Side::Enemy;
    s
}
fn place(s: &mut BattleState, who: &str, x: i32, y: i32) -> usize {
    let i = s.find_unit(who).unwrap();
    let u = &mut s.units[i];
    u.pos = Pos::new(x, y);
    u.state = UnitState::Active;
    u.hp = 5000;
    u.max_hp = 5000;
    i
}

#[test]
fn formation_picks_a_legal_signature_and_spends_only_one_action() {
    let p = pack();
    for (who, skill, d, cd) in [
        ("song_xian", "double_shot", 2, 2),
        ("wei_xu", "pincer", 1, 2),
        ("zhang_liao", "xiaoyao_roar", 2, 3),
    ] {
        let mut s = field();
        let i = place(&mut s, who, 6, 11);
        let target = Pos::new(6, 11 + d);
        let t = place(&mut s, "liu_bei", target.x, target.y);
        if who == "wei_xu" {
            assert!(s.strategy_targets(p, i, skill, s.units[i].pos).is_empty());
            let helper = place(&mut s, "song_xian", 7, 12);
            s.units[helper].ai = AiMode::Hold;
            assert!(s.strategy_targets(p, i, skill, s.units[i].pos).is_empty());
            s.units[helper].ai = AiMode::Aggressive;
        } else if who == "song_xian" {
            s.units[t].pos.y -= 1;
            assert!(s.strategy_targets(p, i, skill, s.units[i].pos).is_empty());
            s.units[t].pos = target;
        }
        let from = s.units[i].pos;
        assert!(!s.strategy_targets(p, i, skill, from).is_empty());
        let mut confused = s.clone();
        confused.units[i].statuses.push(ActiveStatus {
            status: StatusKind::Confused,
            turns: 2,
        });
        assert!(!confused
            .run_ai_phase(p)
            .iter()
            .any(|e| matches!(e,BattleEvent::StrategyUsed{caster,..} if *caster==i)));
        let events = s.run_ai_phase(p);
        let spells: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                BattleEvent::StrategyUsed {
                    caster,
                    strategy,
                    hits,
                    ..
                } if *caster == i && strategy == skill => Some(hits),
                _ => None,
            })
            .collect();
        assert_eq!(spells.len(), 1, "{who}: {events:?}");
        assert_eq!(spells[0].len(), 1);
        assert_eq!(spells[0][0].unit, t);
        assert!(spells[0][0].damage > 0);
        assert!(spells[0]
            .iter()
            .all(|h| s.units[h.unit].side == Side::Player));
        assert_eq!(s.signature_cooldown(i), cd - 1);
    }
}

#[test]
fn fresh_mounts_last_for_exactly_the_next_turn_and_cannot_move_lu_bu() {
    let p = pack();
    for ally in [false, true] {
        let mut s = field();
        let hou = place(&mut s, "hou_cheng", 6, 10);
        let z = place(&mut s, "zhang_fei", 4, 11);
        let l = place(&mut s, "liu_bei", 3, 11);
        let g = place(&mut s, "guan_yu", 1, 12);
        let (caster, skill, target, recipient) = if ally {
            s.phase = Side::Ally;
            let i = place(&mut s, "gongsun_zan", 4, 10);
            (i, "white_riders", s.units[hou].pos, z)
        } else {
            let horse = s
                .units
                .iter()
                .position(|u| u.class == "gate_elite")
                .unwrap();
            s.units[horse].state = UnitState::Active;
            s.units[horse].pos = Pos::new(7, 9);
            s.units[horse].hp -= 230;
            let lu = s.find_unit("lu_bu").unwrap();
            s.units[hou].pos = Pos::new(6, 7);
            let aim = s.strategy_targets(p, hou, "remount", s.units[hou].pos);
            assert!(!aim.contains(&s.units[lu].pos));
            assert_eq!(aim, [s.units[horse].pos]);
            (hou, "remount", s.units[horse].pos, horse)
        };
        let stride = s.move_points(p, recipient);
        let ev = s
            .apply(
                p,
                Action::Strategy {
                    unit: caster,
                    strategy: skill.into(),
                    target,
                },
            )
            .unwrap();
        assert!(ev.contains(&BattleEvent::FreshHorses {
            units: vec![recipient]
        }));
        assert!(!s.fresh_horses.contains_key(&l) && !s.fresh_horses.contains_key(&g));
        assert_eq!(s.move_points(p, recipient), stride);
        assert!(s.units[caster].acted);
        assert_eq!(s.signature_cooldown(caster), 3);
        let mut loaded: BattleState =
            serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        loaded.turn += 1;
        assert_eq!(loaded.move_points(p, recipient), stride + 2);
        loaded.turn += 1;
        assert_eq!(loaded.move_points(p, recipient), stride);
    }
}

#[test]
fn xuzhou_relief_targets_an_injured_friend_not_an_enemy() {
    let p = pack();
    let mut s = field();
    s.phase = Side::Ally;
    let tao = place(&mut s, "tao_qian", 7, 12);
    let patient = place(&mut s, "zhang_fei", 6, 11);
    let enemy = place(&mut s, "hou_cheng", 7, 14);
    s.units[patient].hp = 1200;
    s.units[patient].morale = 45;
    let candidates = s.strategy_targets(p, tao, "xuzhou_relief", s.units[tao].pos);
    assert!(candidates.contains(&s.units[patient].pos));
    assert!(!candidates.contains(&s.units[enemy].pos));
    let events = s.run_ai_phase(p);
    assert!(events.iter().any(|e|matches!(e,BattleEvent::StrategyUsed{strategy,hits,..} if strategy=="xuzhou_relief" && hits[0].unit==patient && hits[0].healed>=420 && hits[0].morale>=12)));
}
