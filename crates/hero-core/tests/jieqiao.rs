#![cfg(feature = "local-campaign")]

//! 平原到界桥的两次分兵与合流。由中文版的实际场景、战役分支和建场代码驱动。
use hero_core::{
    battle::{Action, BattleEvent, BattleState, Outcome, UnitState},
    battledef::{AiMode, Side},
    campaign::{CampaignState, Difficulty},
    drama::{DramaRunner, Step},
    geom::Pos,
    pack::{DirSource, Pack},
};
use std::{collections::BTreeSet, sync::OnceLock};

fn pack() -> &'static Pack {
    static PACK: OnceLock<Pack> = OnceLock::new();
    PACK.get_or_init(|| {
        Pack::load(&DirSource {
            root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base"),
        })
        .expect("请先用 ./dev.sh prepare 组装中文剧本")
    })
}
fn run(c: &mut CampaignState, id: &str, choice: Option<usize>) {
    let mut scene = DramaRunner::new(pack(), id).unwrap();
    let mut answer = choice;
    loop {
        match scene.next(pack(), c).unwrap() {
            Step::Choice(_) => scene.choose(pack(), answer.take().unwrap()).unwrap(),
            Step::End => break,
            _ => (),
        }
    }
    assert!(answer.is_none());
}
fn third(n: u8) -> CampaignState {
    let mut c = CampaignState::new_game(pack());
    run(&mut c, "c1_s0_b1_r2", None);
    run(&mut c, "c1_s0_b3_r1", Some(usize::from(n == 4)));
    if n == 6 {
        run(&mut c, "c1_s0_b3_r4", None);
    }
    assert_eq!(
        c.jump(pack(), "c1_s0_b3_route1").unwrap(),
        format!("c1_s0_b{n}_camp")
    );
    c
}
fn fourth(c: &mut CampaignState, n: u8, next: u8) {
    if n == 4 {
        run(c, "c1_s0_b5_r4", None);
        run(c, "c1_s0_b5_r5", None);
    } else {
        run(c, "c1_s0_b7_r0", None);
        run(c, "c1_s0_b8_r0", None);
    }
    assert_eq!(c.officer("orig_p220").is_some(), n == 6);
    for id in ["orig_p244", "orig_p245"] {
        assert_eq!(c.officer(id).is_some(), n == 4);
    }
    run(c, "c1_s0_b10_r0", Some(usize::from(next == 11)));
    assert_eq!(
        c.jump(pack(), "c1_s0_b10_route1").unwrap(),
        format!("c1_s0_b{next}_before")
    );
    assert_eq!(c.flag("orig_f133"), i64::from(next == 13));
}
fn fifth(c: &mut CampaignState, road: u8) -> &'static str {
    run(
        c,
        if road == 11 {
            "c1_s0_b12_r0"
        } else {
            "c1_s0_b14_r0"
        },
        None,
    );
    run(c, "c1_s0_b15_before", None);
    for id in ["guan_chun", "geng_wu"] {
        assert_eq!(c.officer(id).is_some(), road == 13);
    }
    let key = if road == 11 {
        "c1_s0_b15"
    } else {
        "c1_s0_b15_f133"
    };
    assert_eq!(
        c.jump(pack(), "c1_s0_b15_which").unwrap(),
        format!("{key}_camp")
    );
    key
}
fn jieqiao(road: u8) -> BattleState {
    let mut c = third(4);
    fourth(&mut c, 4, road);
    let key = fifth(&mut c, road);
    let mut s = BattleState::new(pack(), key, &c, 1).unwrap();
    s.begin(pack());
    s
}

fn new(n: u8, c: &CampaignState) -> BattleState {
    BattleState::new(pack(), &format!("c1_s0_b{n}"), c, 1).unwrap()
}
fn start(n: u8) -> BattleState {
    let mut c = third(if n == 4 { 4 } else { 6 });
    if n > 6 {
        fourth(&mut c, 6, n);
    }
    let mut s = new(n, &c);
    s.begin(pack());
    s
}
fn reload(s: &BattleState) -> BattleState {
    serde_json::from_slice(&serde_json::to_vec(s).unwrap()).unwrap()
}
fn next_turn(s: &mut BattleState, turn: u32) {
    while s.turn < turn && !s.is_over() {
        s.apply(pack(), Action::EndPhase).unwrap();
    }
    assert_eq!(s.turn, turn);
}
fn step(s: &mut BattleState, who: &str, to: Pos) -> Vec<BattleEvent> {
    let unit = s.find_unit(who).unwrap();
    s.apply(pack(), Action::Move { unit, to }).unwrap()
}
fn active(s: &BattleState) -> (usize, i32) {
    let mut cells = BTreeSet::new();
    let mut count = 0;
    let mut troops = 0;
    for u in s.units.iter().filter(|u| u.is_active()) {
        assert!(cells.insert(u.pos), "{} {:?} 重叠", s.battle_id, u.pos);
        if u.ai == AiMode::Guard {
            assert!(
                u.pos.manhattan(u.ai_pos.unwrap()) <= 3,
                "{} {} 脱离守区",
                s.battle_id,
                u.name
            );
        }
        assert!(
            s.terrain_at(pack(), u.pos)
                .unwrap()
                .move_cost(&pack().classes[&u.class].move_type)
                .is_some(),
            "{} {} {:?}",
            s.battle_id,
            u.name,
            u.pos
        );
        if u.side == Side::Enemy {
            count += 1;
            troops += u.max_hp;
        }
    }
    (count, troops)
}

// 第三关之后只领剧情奖励，不再调整等级或位置。同一份战果分别走清河和巨鹿。
fn play_routes(n: u8, level: u32, seed: u64) -> Vec<(String, bool, u32)> {
    let mut results = Vec::new();
    let mut fight = |c: &mut CampaignState, id: &str| {
        let mut s = BattleState::new(pack(), id, c, seed).unwrap();
        s.begin(pack());
        while !s.is_over() {
            s.run_ai_phase(pack());
            active(&s);
        }
        let won = s.outcome == Some(Outcome::Victory);
        results.push((id.to_string(), won, s.turn));
        c.apply_battle_result(pack(), &s);
        won
    };
    let mut c = third(n);
    for o in &mut c.roster {
        if o.id != "jian_yong" {
            o.level = level;
        }
    }
    if fight(&mut c, &format!("c1_s0_b{n}")) {
        assert!(c.officer("liu_bei").unwrap().level > level);
        for next in [11, 13] {
            let mut route = c.clone();
            fourth(&mut route, n, next);
            assert_eq!(
                route.flag("orig_route_c1_s0_b3"),
                if n == 4 { 1 } else { 2 }
            );
            if fight(&mut route, &format!("c1_s0_b{next}")) {
                let key = fifth(&mut route, next);
                if fight(&mut route, key) {
                    run(&mut route, "c1_s0_b16_r0", None);
                    assert!(route.officer("zhao_yun").is_none());
                }
            }
        }
    }
    results
}

#[test]
fn carry_the_same_roster_through_both_roads_and_into_jieqiao() {
    // 两种第三关开局，各保留一份能走通两条后续路线的固定回放。
    for (n, level, seed) in [(4, 10, 3), (6, 12, 1)] {
        let results = play_routes(n, level, seed);
        assert_eq!(results.len(), 5, "{n} {results:?}");
        assert!(results.iter().all(|(_, won, _)| *won), "{n} {results:?}");
    }
}

#[test]
#[ignore = "普通难度连续行军抽样，复核战役难度表"]
fn route_trials() {
    let mut totals = std::collections::BTreeMap::new();
    for n in [4, 6] {
        for level in [10, 12] {
            for seed in 1..=5 {
                for (id, won, turn) in play_routes(n, level, seed) {
                    let (count, wins, turns) = totals.entry(id).or_insert((0, 0, 0));
                    *count += 1;
                    *wins += u32::from(won);
                    *turns += turn;
                }
            }
        }
    }
    for (id, (count, wins, turns)) in totals {
        let b = &pack().battles[&id];
        println!(
            "{id} {} {wins}/{count}，平均 {:.2} 回合",
            b.name,
            turns as f64 / count as f64
        );
    }
}

#[test]
fn all_four_routes_grow_from_hulao_and_join_the_correct_army_at_jieqiao() {
    for difficulty in [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard] {
        for n in [4, 6] {
            for next in [11, 13] {
                let mut c = third(n);
                c.difficulty = difficulty;
                let tiger = BattleState::new(pack(), "c0_s0_b7", &c, 1).unwrap();
                let a = new(n, &c);
                fourth(&mut c, n, next);
                let b = new(next, &c);
                let (prev, base) = active(&tiger);
                let (first, hp3) = active(&a);
                let (second, hp4) = active(&b);
                assert_eq!((prev, first, second), (80, 84, 96));
                assert!(
                    base < hp3 && hp3 < hp4,
                    "{difficulty:?} {n} {next} {base}/{hp3}/{hp4}"
                );
                for s in [&a, &b] {
                    assert_eq!(s.turn_limit, 30);
                    assert!(s.is_pass_battle() && s.next_reserves().is_none());
                    assert_eq!(s.sentries().len(), 3);
                    assert!(s.units.iter().all(|u| s
                        .def(pack())
                        .treasures
                        .iter()
                        .all(|t| t.pos != u.pos)));
                    assert_eq!(
                        s.units.iter().filter(|u| u.side == Side::Player).count(),
                        s.def(pack()).deploy.max as usize
                    );
                    assert_eq!(reload(s), *s);
                }
                let id = fifth(&mut c, next);
                let last = BattleState::new(pack(), id, &c, 1).unwrap();
                let (count, hp5) = active(&last);
                assert_eq!(count, 120);
                assert!(hp5 > hp4);
                assert_eq!(last.turn_limit, 40);
                assert_eq!(last.sentries().len(), 4);
                assert!(last.units.iter().all(|u| last
                    .def(pack())
                    .treasures
                    .iter()
                    .all(|t| t.pos != u.pos)));
                for who in ["zhang_he", "yan_liang", "shen_pei", "gao_lan", "feng_ji"] {
                    assert_eq!(last.find_unit(who).is_some(), next == 11);
                }
                for who in ["qu_yi", "zhang_nan", "chen_zhen", "xu_you"] {
                    assert_eq!(last.find_unit(who).is_some(), next == 13);
                }
                if difficulty == Difficulty::Normal {
                    println!("{n} → {next} → {id} 兵力 {base} → {hp3} → {hp4} → {hp5}");
                }
            }
        }
    }
}
#[test]
fn only_the_first_line_responds_to_a_short_advance_in_both_directions() {
    for (n, x, y, axis) in [
        (4, 16, 0, 16),
        (6, 19, 7, 19),
        (11, 21, 10, 21),
        (13, 3, 4, -4),
    ] {
        let mut s = start(n);
        let before = s.clone();
        step(&mut s, "liu_bei", Pos::new(x, y));
        for (key, (awake, _)) in s.sentries() {
            assert_eq!(awake, key == axis, "{n} {key}");
        }
        assert!(before.sentries().values().all(|(active, _)| !*active));
        let mut reloaded = reload(&s);
        assert_eq!(s.sentries(), reloaded.sentries());
        while s.phase != Side::Enemy {
            s.apply(pack(), Action::EndPhase).unwrap();
            reloaded.apply(pack(), Action::EndPhase).unwrap();
        }
        assert_eq!(s.run_ai_phase(pack()), reloaded.run_ai_phase(pack()));
        assert_eq!(s, reloaded);
        active(&s);
    }
}
#[test]
fn drum_and_standard_have_deadlines_and_cannot_reward_late_arrivals() {
    for (n, pos, turn, bonus, blocked) in [
        (4, Pos::new(7, 6), 12, 3, 0),
        (11, Pos::new(14, 7), 7, 4, 3),
    ] {
        let mut s = start(n);
        next_turn(&mut s, turn - 1);
        let mut late = s.clone();
        let unit = s.find_unit("liu_bei").unwrap();
        s.units[unit].pos = pos;
        s.apply(pack(), Action::Wait { unit }).unwrap();
        assert_eq!(s.objective_souls(), bonus);
        assert_eq!(s.souls_gained(), 0);
        assert_eq!(s.scripted_bonus, None);
        s = reload(&s);
        let base = active(&s).0;
        next_turn(&mut s, turn);
        assert_eq!(active(&s).0, base + blocked);
        next_turn(&mut late, turn);
        assert_eq!(active(&late).0, base + if n == 4 { 4 } else { 6 });
        late.units[unit].pos = pos;
        late.apply(pack(), Action::Wait { unit }).unwrap();
        assert_eq!(late.objective_souls(), 0);
        let commander = s
            .units
            .iter_mut()
            .find(|u| u.commander && u.side == Side::Enemy)
            .unwrap();
        commander.state = UnitState::Retreated;
        s.apply(pack(), Action::Wait { unit }).unwrap();
        assert_eq!(s.outcome, Some(Outcome::Victory));
        assert_eq!(s.souls_gained(), if n == 4 { 5 } else { 7 });
    }
}
#[test]
fn duels_require_an_edge_and_yan_liang_is_not_the_commander() {
    for (n, hero, enemy) in [
        (4, "guan_yu", "feng_ji"),
        (6, "zhang_fei", "chunyu_qiong"),
        (11, "guan_yu", "qu_yi"),
        (13, "zhang_fei", "yan_liang"),
    ] {
        let mut s = start(n);
        let foe = s.find_unit(enemy).unwrap();
        let i = s.find_unit(hero).unwrap();
        let level = s.units[i].level;
        let at = s.units[foe].pos;
        for (dx, dy) in [(1, 1), (1, 0)] {
            let mut st = s.clone();
            let to = at.offset(dx, dy);
            if let Some(other) = st.unit_at(to) {
                st.units[other].state = UnitState::Retreated;
            }
            st.units[i].pos = to;
            let ev = st.apply(pack(), Action::Wait { unit: i }).unwrap();
            assert_eq!(
                ev.iter().any(|e| matches!(e, BattleEvent::Drama { .. })),
                dy == 0
            );
            assert_eq!(st.units[i].level, level + u32::from(dy == 0));
            assert_eq!(st.units[foe].is_active(), dy != 0);
            assert_eq!(st.outcome == Some(Outcome::Victory), dy == 0 && n != 13);
            let base = if dy != 0 || n == 13 {
                0
            } else if n == 11 {
                3
            } else {
                2
            };
            assert_eq!(st.victory_souls_paid(), base);
            assert_eq!(st.souls_gained(), base + i64::from(dy == 0 && n == 11));
        }
        if n == 11 {
            assert!(!s.units[s.find_unit("yan_gang").unwrap()].is_active());
        }
        if n == 6 {
            next_turn(&mut s, 6);
            assert_eq!(active(&s).0, 88);
            assert_eq!(s.units[foe].ai, AiMode::Hold);
            next_turn(&mut s, 14);
            assert_eq!(s.units[foe].ai, AiMode::Aggressive);
        }
    }
}
#[test]
fn escort_wins_only_on_the_exact_tile_and_pursuit_is_latched() {
    for (n, goal) in [(6, Pos::new(1, 3)), (13, Pos::new(0, 10))] {
        let mut s = start(n);
        if n == 13 {
            next_turn(&mut s, 3);
            assert_eq!(active(&s).0, 102);
            for id in ["guan_chun", "geng_wu"] {
                assert!(s.units[s.find_unit(id).unwrap()].is_active());
            }
            let liu = s.find_unit("liu_bei").unwrap();
            s.units[liu].pos = Pos::new(12, 16);
            step(&mut s, "liu_bei", Pos::new(11, 16));
            assert_eq!(s.flag("orig_f162"), 1);
            s = reload(&s);
            for id in [
                "zhang_he",
                "gao_lan",
                "yan_liang",
                "person_257",
                "person_274",
                "person_348",
            ] {
                let u = &s.units[s.find_unit(id).unwrap()];
                assert_eq!(u.ai, AiMode::Target);
                assert_eq!(u.ai_target.as_deref(), Some("liu_bei"));
            }
            next_turn(&mut s, 4);
        }
        let liu = s.find_unit("liu_bei").unwrap();
        let guan = s.find_unit("guan_yu").unwrap();
        let from = goal.offset(1, 0);
        if let Some(i) = s.unit_at(from) {
            s.units[i].state = UnitState::Retreated;
        }
        let origin = s.units[guan].pos;
        s.units[guan].pos = goal;
        s.units[liu].pos = from;
        s.apply(pack(), Action::Wait { unit: guan }).unwrap();
        assert!(!s.is_over());
        s.units[guan].pos = origin;
        let ev = step(&mut s, "liu_bei", goal);
        assert_eq!(s.outcome, Some(Outcome::Victory));
        assert_eq!(s.scripted_bonus, None);
        assert_eq!(s.objective_souls(), if n == 6 { 3 } else { 4 });
        assert_eq!(s.souls_gained(), if n == 6 { 5 } else { 7 });
        assert!(s.units.iter().any(|u| u.commander && u.is_active()));
        assert_eq!(
            ev.iter()
                .filter(|e| matches!(e, BattleEvent::Victory))
                .count(),
            1
        );
    }
}

#[test]
fn river_rescue_and_wen_chou_duel_leave_both_victory_routes_open() {
    for road in [11, 13] {
        let mut s = jieqiao(road);
        assert_eq!(active(&s).0, 120);
        assert!(!s.units[s.find_unit("orig_p227").unwrap()].is_active());
        let yun = s.find_unit("zhao_yun").unwrap();
        assert_eq!(s.units[yun].side, Side::Ally);
        assert_eq!(s.units[yun].pos, Pos::new(3, 16));
        let wen = s.find_unit("wen_chou").unwrap();
        assert_eq!(s.units[wen].pos, Pos::new(15, 22));
        assert!(s.sentries().values().all(|v| !v.0));
        let fei = s.find_unit("zhang_fei").unwrap();
        let level = s.units[fei].level;
        let at = Pos::new(15, 21);
        let obstacle = s.unit_at(at).unwrap();
        s.units[obstacle].state = UnitState::Retreated;
        s.units[fei].pos = at;
        s.apply(pack(), Action::Wait { unit: fei }).unwrap();
        assert_eq!(s.units[fei].level, level + 1);
        assert!(!s.units[wen].is_active() && !s.is_over());
        assert_eq!(s.flag("orig_f213"), 1);
        assert_eq!(s.souls_gained(), 0);
        // 绕道粮仓时，未退场的两路主力接到不同的回援军令。
        let liu = s.find_unit("liu_bei").unwrap();
        s.units[liu].pos = Pos::new(21, 10);
        s.apply(pack(), Action::Wait { unit: liu }).unwrap();
        let lead = s
            .find_unit(if road == 11 { "zhang_he" } else { "qu_yi" })
            .unwrap();
        assert_eq!(s.units[lead].ai, AiMode::Target);
        assert_eq!(s.units[lead].ai_target.as_deref(), Some("liu_bei"));
        assert_eq!(s.flag("orig_f148"), 1);
        next_turn(&mut s, 2);
        let mut assault = reload(&s);
        let yuan = s.find_unit("yuan_shao").unwrap();
        assault.units[yuan].state = UnitState::Retreated;
        assault.apply(pack(), Action::Wait { unit: liu }).unwrap();
        assert_eq!(assault.outcome, Some(Outcome::Victory));
        assert_eq!(assault.scripted_bonus, None);
        assert_eq!(assault.gold_found, 200);
        assert_eq!(assault.souls_gained(), 4);
        s.units[fei].pos = Pos::new(27, 1);
        s.apply(pack(), Action::Wait { unit: fei }).unwrap();
        assert!(!s.is_over());
        s.units[fei].pos = at;
        s.units[liu].pos = Pos::new(27, 0);
        step(&mut s, "liu_bei", Pos::new(27, 1));
        assert_eq!(s.outcome, Some(Outcome::Victory));
        assert_eq!(s.scripted_bonus, None);
        assert_eq!(s.objective_souls(), 4);
        assert_eq!(s.souls_gained(), 8);
        assert_eq!(s.gold_found, 200);
        assert!(s.units[yuan].is_active());
    }
}

#[test]
fn south_fort_cutoff_is_optional_expires_and_survives_a_save() {
    for road in [11, 13] {
        let mut s = jieqiao(road);
        next_turn(&mut s, 15);
        let wen = s.find_unit("wen_chou").unwrap();
        s.units[wen].state = UnitState::Retreated;
        let mut late = reload(&s);
        let liu = s.find_unit("liu_bei").unwrap();
        s.units[liu].pos = Pos::new(15, 22);
        s.apply(pack(), Action::Wait { unit: liu }).unwrap();
        assert_eq!(s.flag("jieqiao_fort"), 1);
        let count = active(&s).0;
        s = reload(&s);
        next_turn(&mut s, 16);
        assert_eq!(active(&s).0, count);
        assert_eq!(s.objective_souls(), 2);
        assert_eq!(s.souls_gained(), 0);
        assert_eq!(s.scripted_bonus, None);
        next_turn(&mut late, 16);
        assert_eq!(active(&late).0, count + 8);
        late.units[liu].pos = Pos::new(15, 22);
        late.apply(pack(), Action::Wait { unit: liu }).unwrap();
        assert_eq!(late.flag("jieqiao_fort"), 0);
        assert_eq!(late.objective_souls(), 0);
        next_turn(&mut late, 17);
        assert_eq!(active(&late).0, count + 8);
    }
}

#[test]
fn both_objectives_stack_once_and_only_pay_on_victory() {
    use hero_core::gear::SOUL;
    for road in [11, 13] {
        let mut camp = third(4);
        fourth(&mut camp, 4, road);
        let key = fifth(&mut camp, road);
        camp.flags.insert(SOUL.into(), 7);
        let mut s = BattleState::new(pack(), key, &camp, 1).unwrap();
        s.begin(pack());
        let wen = s.find_unit("wen_chou").unwrap();
        s.units[wen].state = UnitState::Retreated;
        let liu = s.find_unit("liu_bei").unwrap();
        s.units[liu].pos = Pos::new(15, 22);
        let ev = s.apply(pack(), Action::Wait { unit: liu }).unwrap();
        assert!(ev
            .iter()
            .any(|e| matches!(e, BattleEvent::SoulBonusAchieved { amount: 2 })));
        camp.merge_battle_flags(&s);
        assert_eq!(camp.flag(SOUL), 7);
        assert!(!camp.flags.keys().any(|f| f.starts_with("battle_smith_")));
        s = reload(&s);
        next_turn(&mut s, 2);
        s.apply(pack(), Action::Wait { unit: liu }).unwrap();
        assert_eq!(s.objective_souls(), 2);
        assert_eq!(s.souls_gained(), 0);
        let mut lost = s.clone();
        lost.units[liu].state = UnitState::Retreated;
        lost.apply(pack(), Action::EndPhase).unwrap();
        assert!(matches!(lost.outcome, Some(Outcome::Defeat(_))));
        let mut failed = camp.clone();
        failed.apply_battle_result(pack(), &lost);
        assert_eq!(failed.flag(SOUL), 7);
        next_turn(&mut s, 3);
        s.units[liu].pos = Pos::new(27, 0);
        step(&mut s, "liu_bei", Pos::new(27, 1));
        assert_eq!(s.outcome, Some(Outcome::Victory));
        assert_eq!(s.objective_souls(), 6);
        assert_eq!(s.victory_souls_paid(), 10);
        assert_eq!(s.souls_gained(), 10);
        assert_eq!(s.gold_found, 200);
        assert!(s.scripted_bonus.is_none());
        camp.merge_battle_flags(&s);
        camp.apply_battle_result(pack(), &reload(&s));
        assert_eq!(camp.flag(SOUL), 17);
        assert!(!camp.flags.keys().any(|f| f.starts_with("battle_smith_")));
    }
}

#[test]
fn eastward_alarm_does_not_release_the_granary_guard() {
    let mut s = jieqiao(11);
    let fei = s.find_unit("zhang_fei").unwrap();
    s.units[fei].pos = Pos::new(23, 10);
    step(&mut s, "zhang_fei", Pos::new(24, 10));
    assert!(s.sentries().values().all(|v| v.0));
    let guo = s.find_unit("guo_tu").unwrap();
    assert_eq!(s.units[guo].ai, AiMode::Guard);
    let start = s.units[guo].pos;
    s.phase = Side::Enemy;
    let mut saved = reload(&s);
    assert_eq!(s.run_ai_phase(pack()), saved.run_ai_phase(pack()));
    assert_eq!(s.units[guo].pos, start);
    assert_eq!(s, saved);
    active(&s);
}

#[test]
fn cavalry_changes_flanks_when_an_isolated_target_gets_cover() {
    let mut s = start(4);
    let horse = s.units.iter().find(|u| u.class == "gate_elite").unwrap().id;
    for at in s.map.positions().collect::<Vec<_>>() {
        s.map.set_terrain(at, "plain");
    }
    // 左边近一格，但有人掩护。右边落单时骑兵绕右，掩护移到右边后回攻左路。
    for u in &mut s.units {
        if u.side == Side::Enemy && u.id != horse && !u.commander {
            u.state = UnitState::Hidden;
        }
    }
    s.units[horse].pos = Pos::new(9, 5);
    s.units[horse].ai = AiMode::Aggressive;
    s.phase = Side::Enemy;
    for (who, x) in [
        ("guan_yu", 6),
        ("zhang_fei", 13),
        ("jian_yong", 5),
        ("liu_bei", 0),
    ] {
        let i = s.find_unit(who).unwrap();
        s.units[i].pos = Pos::new(x, 5);
    }
    let mut covered = s.clone();
    let aid = covered.find_unit("jian_yong").unwrap();
    covered.units[aid].pos = Pos::new(14, 5);
    s.run_ai_phase(pack());
    covered.run_ai_phase(pack());
    assert_eq!(s.units[horse].pos, Pos::new(12, 5));
    assert_eq!(covered.units[horse].pos, Pos::new(7, 5));
}
