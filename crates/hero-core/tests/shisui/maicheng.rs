//! 从汜水关存档继承选择。另测百队追击、来援时机、出生点被占、友军伤退和战后归队。
use super::{
    pack, scenes, Action, BattleEvent, BattleState, CampaignState, DramaRunner, Pos, Side, Step,
};
use hero_core::{
    battle::{Outcome, UnitState},
    battledef::AiMode,
};
use std::collections::BTreeSet;

const FERRY: Pos = Pos::new(7, 16);
const CAMP: Pos = Pos::new(0, 3);

fn scene(c: &mut CampaignState, name: &str) -> String {
    let mut runner = DramaRunner::new(pack(), name).unwrap();
    let mut lines = String::new();
    loop {
        match runner.next(pack(), c).unwrap() {
            Step::Line { text, .. } | Step::Narration(text) => lines.push_str(&text),
            Step::Choice(_) => panic!("unexpected choice in {name}"),
            Step::End => return lines,
            _ => {}
        }
    }
}

fn read_events(s: &mut BattleState, c: &mut CampaignState, events: &[BattleEvent]) -> String {
    let mut lines = String::new();
    for id in scenes(events) {
        c.merge_battle_flags(s);
        lines.push_str(&scene(c, id));
        s.take_scene_flags(&c.flags);
    }
    lines
}

fn march(mut c: CampaignState) -> (CampaignState, BattleState) {
    let p = pack();
    c.jump(p, "c3_s4_b0_before").unwrap();
    scene(&mut c, "c3_s4_b0_before");
    assert_eq!(c.advance(p).unwrap(), "c3_s4_b0_camp");
    assert_eq!(c.advance(p).unwrap(), "c3_s4_b0_sortie");
    scene(&mut c, "c3_s4_b0_sortie");
    assert_eq!(c.advance(p).unwrap(), "c3_s4_b0_battle");
    for o in &mut c.roster {
        o.level = 88;
    }
    let mut s = BattleState::new(p, "c3_s4_b0", &c, 1).unwrap();
    let events = s.begin(p);
    assert!(!read_events(&mut s, &mut c, &events).contains("华雄"));
    assert_eq!(s.units.iter().filter(|u| u.side == Side::Player).count(), 6);
    assert!(!s
        .units
        .iter()
        .any(|u| u.side == Side::Ally && u.is_active()));
    (c, s)
}

fn from_choice(spared: bool) -> (CampaignState, BattleState) {
    let mut c = CampaignState::new_game(pack());
    if spared {
        c.flags.insert("hua_xiong_spared".into(), 1);
    }
    march(c)
}

fn reload(s: &BattleState) -> BattleState {
    serde_json::from_slice(&serde_json::to_vec(s).unwrap()).unwrap()
}

fn rescue_turn(s: &mut BattleState) -> Vec<BattleEvent> {
    let mut ev = Vec::new();
    while s.turn < 6 && !s.is_over() {
        assert_eq!(s.flag("maicheng_hua_aid"), 0);
        assert!(!s
            .units
            .iter()
            .any(|u| u.side == Side::Ally && u.is_active()));
        assert_eq!(
            s.units[s.find_unit("cao_ren").unwrap()].is_active(),
            s.turn >= 2
        );
        ev.extend(s.apply(pack(), Action::EndPhase).unwrap());
    }
    assert_eq!((s.turn, s.phase), (6, Side::Player));
    ev
}

pub(super) fn check_inherited_choice(c: CampaignState, spared: bool) {
    let (mut c, mut s) = march(c);
    let events = rescue_turn(&mut s);
    let lines = read_events(&mut s, &mut c, &events);
    assert_eq!(lines.contains("南坡忽然传来两声短哨"), spared);
    assert_eq!(lines.contains("汜水关下"), spared);
    assert_eq!(s.flag("maicheng_hua_aid"), i64::from(spared));
    assert_eq!(
        s.units
            .iter()
            .filter(|u| u.is_active() && u.side == Side::Ally)
            .count(),
        if spared { 3 } else { 0 }
    );
    let pan = &s.units[s.find_unit("pan_zhang").unwrap()];
    assert_eq!(pan.ai_target.as_deref(), spared.then_some("hua_xiong"));
    let zhou = &s.units[s.find_unit("zhou_tai").unwrap()];
    assert_eq!(
        zhou.ai_target.as_deref(),
        spared.then_some("maicheng_guide")
    );
    assert_eq!(
        pan.ai,
        if spared {
            AiMode::Target
        } else {
            AiMode::Guard
        }
    );
    assert!(s.units[s.find_unit("cao_ren").unwrap()].is_active());
    assert!(c.officer("hua_xiong").is_none());
    assert!(s
        .units
        .iter()
        .filter(|u| u.group.as_deref() == Some("maicheng_xiliang"))
        .all(|u| u.side == Side::Ally && u.is_active() == spared));
    assert!(s
        .units
        .iter()
        .filter(|u| u.side == Side::Ally && u.is_active())
        .all(|u| u.ai_pos.unwrap().manhattan(FERRY) > 3));
}

#[test]
fn southern_route_is_playable_and_returns_to_the_existing_survival_story() {
    // 真实行动和整轮 AI，不改兵力、站位、战果或敌人。关羽向河村突围，队友自行作战。
    let (mut c, mut s) = from_choice(true);
    let g = s.find_unit("guan_yu").unwrap();
    let mut calls = 0;
    let mut text = String::new();
    while !s.is_over() {
        let events = if s.phase == Side::Player && s.can_act(g) && !s.units[g].moved {
            let range = s.movement_range(pack(), g);
            let to = *range
                .tiles
                .keys()
                .min_by_key(|t| (t.manhattan(FERRY), t.y.abs_diff(FERRY.y), t.x, t.y))
                .unwrap();
            if to == s.units[g].pos {
                s.run_ai_phase(pack())
            } else {
                s.apply(pack(), Action::Move { unit: g, to }).unwrap()
            }
        } else {
            s.run_ai_phase(pack())
        };
        calls += scenes(&events)
            .filter(|name| *name == "maicheng_old_debt")
            .count();
        text.push_str(&read_events(&mut s, &mut c, &events));
        assert_eq!(s.flag("maicheng_hua_aid"), i64::from(s.turn >= 6));
        if s.turn == 1 && s.phase == Side::Player {
            assert!(s.units[g].pos.y >= 11);
            s = reload(&s);
        }
        assert_eq!(s.objective_text(pack()).contains("西南"), s.turn >= 6);
    }
    assert_eq!(calls, 1);
    assert_eq!(s.outcome, Some(Outcome::Victory));
    assert_eq!(s.units[g].pos, FERRY);
    assert!(text.contains("船篙") && text.contains("酒囊"));
    c.apply_battle_result(pack(), &s);
    assert_eq!(c.advance(pack()).unwrap(), "c3_s4_b2");
    assert_eq!(c.flag("orig_f58"), 1);
    assert_eq!(c.flag("maicheng_hua_rescued"), 1);
    assert!(c.officer("guan_yu").unwrap().away);
    assert_eq!(c.flag("maicheng_hua_follow"), 1);
    let hua = c.officer("hua_xiong").unwrap();
    let ally = &s.units[s.find_unit("hua_xiong").unwrap()];
    assert!(hua.away);
    assert_eq!((hua.level, &hua.class), (ally.level, &ally.class));
    let mut c: CampaignState = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    let report = scene(&mut c, "c3_s4_b3_r1");
    assert!(report.contains("西凉人") && !report.contains("被斩首"));
    let reunion = scene(&mut c, "c4_s1_b1_r0");
    assert!(reunion.contains("关门开了"));
    assert!(!c.officer("guan_yu").unwrap().away);
    assert!(reunion.contains("华雄领命"));
    let hua = c.officer("hua_xiong").unwrap();
    assert!(!hua.away);
    assert_eq!(hua.level, 98);
    assert_eq!(hua.class, "guard_cavalry");
    assert_eq!(c.roster.iter().filter(|o| o.id == "hua_xiong").count(), 1);
    // 归队后能在可自由编成的战场选作我方武将，且不再是友军。
    c.join(pack(), "zhuge_liang").unwrap();
    c.deployed = vec!["guan_yu".into(), "hua_xiong".into()];
    let mut luoyang = BattleState::new(pack(), "c4_s1_b5", &c, 1).unwrap();
    luoyang.begin(pack());
    for id in ["guan_yu", "hua_xiong"] {
        let unit = &luoyang.units[luoyang.find_unit(id).unwrap()];
        assert!(unit.is_active() && unit.side == Side::Player);
    }
}

fn wait_at(s: &mut BattleState, unit: usize, pos: Pos) -> Vec<BattleEvent> {
    if let Some(i) = s.unit_at(pos) {
        assert_ne!(i, unit);
        s.units[i].state = UnitState::Retreated;
    }
    s.units[unit].pos = pos;
    s.apply(pack(), Action::Wait { unit }).unwrap()
}

#[test]
fn ferry_requires_aid_and_only_guan_yu_can_take_either_exit() {
    for spared in [false, true] {
        let (_, mut s) = from_choice(spared);
        rescue_turn(&mut s);
        let g = s.find_unit("guan_yu").unwrap();
        let ping = s.find_unit("guan_ping").unwrap();
        for to in [FERRY, CAMP] {
            let mut wrong = reload(&s);
            wait_at(&mut wrong, ping, to);
            assert!(!wrong.is_over());
            let mut right = reload(&s);
            let events = wait_at(&mut right, g, to);
            let success = spared || to == CAMP;
            assert_eq!(right.outcome, success.then_some(Outcome::Victory));
            assert_eq!(right.flag("orig_f58"), i64::from(success));
            if success {
                let (mut c, _) = from_choice(spared);
                read_events(&mut right, &mut c, &events);
                c.apply_battle_result(pack(), &right);
                scene(&mut c, "c4_s1_b1_r0");
                assert_eq!(c.officer("hua_xiong").is_some_and(|o| !o.away), spared);
            }
        }
    }
}

#[test]
fn rescue_survives_occupied_spawn_meeting_withdrawal_and_an_actual_defeat() {
    let (mut c, mut s) = from_choice(true);
    let hua = s.find_unit("hua_xiong").unwrap();
    let ping = s.find_unit("guan_ping").unwrap();
    let g = s.find_unit("guan_yu").unwrap();
    let spawn = s.units[hua].pos;
    s.units[ping].pos = spawn;
    let events = rescue_turn(&mut s);
    assert_eq!(scenes(&events).last(), Some("maicheng_old_debt"));
    assert_eq!(s.units[ping].pos, spawn);
    assert_ne!(s.units[hua].pos, spawn);
    let mut cells = BTreeSet::new();
    for u in s.units.iter().filter(|u| u.is_active()) {
        assert!(cells.insert(u.pos));
    }
    let pos = s.units[hua]
        .pos
        .neighbors4()
        .into_iter()
        .find(|&p| s.unit_at(p).is_none())
        .unwrap();
    let ev = wait_at(&mut s, g, pos);
    assert_eq!(scenes(&ev).collect::<Vec<_>>(), ["maicheng_reunion"]);
    s = reload(&s);
    s.units[hua].state = UnitState::Retreated;
    let ev = s.apply(pack(), Action::EndPhase).unwrap();
    assert_eq!(scenes(&ev).collect::<Vec<_>>(), ["maicheng_rearguard"]);
    assert!(!s.is_over());
    let mut lost = reload(&s);
    lost.units[g].state = UnitState::Retreated;
    lost.apply(pack(), Action::EndPhase).unwrap();
    assert!(matches!(lost.outcome, Some(Outcome::Defeat(_))));
    let mut failed = c.clone();
    failed.apply_battle_result(pack(), &lost);
    assert!(scene(&mut failed, "c3_s4_b0_defeat").contains("西凉老卒"));
    assert_eq!(failed.flag("maicheng_hua_rescued"), 0);
    assert_eq!(failed.flag("orig_f58"), 0);
    assert!(scene(&mut failed, "c3_s4_b3_r1").contains("被斩首"));
    while s.phase != Side::Player {
        s.apply(pack(), Action::EndPhase).unwrap();
    }
    let ev = wait_at(&mut s, g, FERRY);
    assert_eq!(s.outcome, Some(Outcome::Victory));
    assert!(read_events(&mut s, &mut c, &ev).contains("肩上裹了"));
    c.apply_battle_result(pack(), &s);
    assert!(!scene(&mut c, "c4_s1_b1_r0").contains("华雄领命"));
    assert_eq!(c.flag("maicheng_hua_follow"), 0);
    assert!(c.officer("hua_xiong").is_none());
    assert!(!c.officer("guan_yu").unwrap().away);
}

#[test]
fn legacy_battle_without_the_hidden_riders_cannot_signal_a_phantom_rescue() {
    let (_, mut s) = from_choice(true);
    s.units
        .retain(|u| u.group.as_deref() != Some("maicheng_xiliang"));
    for (i, u) in s.units.iter_mut().enumerate() {
        u.id = i;
    }
    s.fired.truncate(3);
    let mut s = reload(&s);
    let ev = rescue_turn(&mut s);
    assert!(!scenes(&ev).any(|id| id == "maicheng_old_debt"));
    assert_eq!(s.flag("maicheng_hua_aid"), 0);
    assert!(s.units[s.find_unit("cao_ren").unwrap()].is_active());
}

#[test]
fn defeating_all_enemies_also_returns_surviving_hua_with_the_six() {
    for spared in [false, true] {
        let (mut c, mut s) = from_choice(spared);
        rescue_turn(&mut s);
        for u in s.units.iter_mut().filter(|u| u.side == Side::Enemy) {
            u.state = UnitState::Retreated;
        }
        let g = s.find_unit("guan_yu").unwrap();
        let ev = s.apply(pack(), Action::Wait { unit: g }).unwrap();
        assert_eq!(s.outcome, Some(Outcome::Victory));
        read_events(&mut s, &mut c, &ev);
        c.apply_battle_result(pack(), &s);
        assert_eq!(c.flag("orig_f58"), 1);
        assert_eq!(c.flag("maicheng_hua_rescued"), i64::from(spared));
        let dialogue = scene(&mut c, "c4_s1_story1");
        assert_eq!(dialogue.contains("关门开了"), spared);
        for id in &s.def(pack()).deploy.required {
            assert!(!c.officer(id).unwrap().away);
        }
        assert_eq!(c.officer("hua_xiong").is_some_and(|o| !o.away), spared);
    }
}

#[test]
fn hundred_pursuers_enter_even_without_losses_and_resume_after_reload() {
    for spared in [false, true] {
        let (_, mut s) = from_choice(spared);
        for turn in 1..=11 {
            assert_eq!((s.turn, s.phase), (turn, Side::Player));
            let arrived = 10 * turn.min(10) as usize;
            assert_eq!(s.pursuit_remaining(), 100 - arrived);
            assert_eq!(s.next_reserves(), (turn < 10).then_some((turn + 1, 10)));
            let active: Vec<_> = s
                .units
                .iter()
                .filter(|u| u.side == Side::Enemy && u.is_active())
                .collect();
            assert_eq!(active.len(), arrived + if turn == 1 { 7 } else { 16 });
            assert!(active
                .iter()
                .filter(|u| u
                    .group
                    .as_deref()
                    .is_some_and(|g| g.starts_with("front_chase_")))
                .all(|u| u.pos.x >= 18));
            assert_eq!(
                active
                    .iter()
                    .filter(|u| u.ai == AiMode::Target && u.ai_target.as_deref() == Some("guan_yu"))
                    .count(),
                arrived * 6 / 10
            );
            if turn == 5 {
                s = reload(&s);
            }
            s.apply(pack(), Action::EndPhase).unwrap();
            while s.phase != Side::Player && !s.is_over() {
                s.apply(pack(), Action::EndPhase).unwrap();
            }
        }
    }
}

#[test]
fn clearing_one_wave_is_not_a_victory_and_early_ferry_does_not_summon_hua() {
    let (_, mut s) = from_choice(true);
    let g = s.find_unit("guan_yu").unwrap();
    for u in s
        .units
        .iter_mut()
        .filter(|u| u.side == Side::Enemy && u.is_active())
    {
        u.state = UnitState::Retreated;
    }
    wait_at(&mut s, g, FERRY);
    assert_eq!(s.flag("maicheng_hua_aid"), 0);
    assert!(!s.is_over());
    let events = rescue_turn(&mut s);
    assert_eq!(
        scenes(&events)
            .filter(|id| *id == "maicheng_old_debt")
            .count(),
        1
    );
    assert_eq!(s.outcome, Some(Outcome::Victory));
}
