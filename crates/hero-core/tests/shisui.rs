#![cfg(feature = "local-campaign")]

//! Integration checks on the playable Chinese campaign. ./dev.sh test prepares
//! the same pack as the launcher, including all four reinforcement variants.
use hero_core::{
    battle::{Action, BattleEvent, BattleState},
    battledef::Side,
    campaign::CampaignState,
    drama::{DramaRunner, Step},
    geom::Pos,
    pack::{DirSource, Pack},
};
use std::{collections::BTreeSet, sync::OnceLock};

#[path = "shisui/maicheng.rs"]
mod maicheng;

fn pack() -> &'static Pack {
    static FULL: OnceLock<Pack> = OnceLock::new();
    FULL.get_or_init(|| {
        Pack::load(&DirSource {
            root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base"),
        })
        .expect("请先通过 ./dev.sh prepare 组装中文资源")
    })
}
fn start(id: &str, seed: u64) -> BattleState {
    let p = pack();
    let mut s = BattleState::new(p, id, &CampaignState::new_game(p), seed).unwrap();
    s.begin(p);
    s
}

const PLEA: &str = "sishui_hua_xiong_plea";
const DUEL: &str = "orig_c0_s0_b5_5";

// Walk from two tiles away to the tile immediately east of Hua Xiong.
fn challenge(s: &mut BattleState) -> Vec<BattleEvent> {
    let g = s.find_unit("guan_yu").unwrap();
    let h = s.find_unit("hua_xiong").unwrap();
    s.units[g].pos = Pos::new(20, 11);
    s.units[h].pos = Pos::new(18, 11);
    s.apply(
        pack(),
        Action::Move {
            unit: g,
            to: Pos::new(19, 11),
        },
    )
    .unwrap()
}

fn scenes(events: &[BattleEvent]) -> impl Iterator<Item = &str> {
    events.iter().filter_map(|e| match e {
        BattleEvent::Drama { scene, .. } => Some(scene.as_str()),
        _ => None,
    })
}

#[test]
fn challenge_requires_a_shared_edge_on_every_route() {
    for route in ["c0_s0_b5", "c0_s0_b5_f0", "c0_s0_b5_f1", "c0_s0_b5_f0_f1"] {
        let initial = start(route, 1);
        let g = initial.find_unit("guan_yu").unwrap();
        let h = initial.find_unit("hua_xiong").unwrap();
        let center = Pos::new(18, 11);
        for dx in -2..=2 {
            for dy in -2..=2 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let mut s = initial.clone();
                s.units[h].pos = center;
                s.units[g].pos = center.offset(dx, dy);
                let events = s.apply(pack(), Action::Wait { unit: g }).unwrap();
                let adjacent = matches!((dx, dy), (0, 1) | (1, 0) | (0, -1) | (-1, 0));
                assert_eq!(
                    scenes(&events).any(|id| id == DUEL || id == PLEA),
                    adjacent,
                    "{route} offset ({dx}, {dy})"
                );
                assert_eq!(s.is_over(), adjacent);
            }
        }
    }
}

#[test]
fn plea_checks_current_hp_only_at_the_duel_on_every_route() {
    for route in ["c0_s0_b5", "c0_s0_b5_f0", "c0_s0_b5_f1", "c0_s0_b5_f0_f1"] {
        let mut s = start(route, 1);
        let h = s.find_unit("hua_xiong").unwrap();
        let z = s.find_unit("zhang_fei").unwrap();
        s.units[h].hp = 1;
        let far = s.apply(pack(), Action::Wait { unit: z }).unwrap();
        assert!(scenes(&far).next().is_none());
        assert!(!s.is_over());
        let max = s.units[h].max_hp;
        for (hp, total, expected) in [
            (1, max, PLEA),
            (max * 3 / 10, max, PLEA),
            (max * 3 / 10 + 1, max, DUEL),
            (300, 1000, PLEA),
            (301, 1000, DUEL),
            (max, max, DUEL),
        ] {
            let mut battle = s.clone();
            battle.units[h].hp = hp;
            battle.units[h].max_hp = total;
            let events = challenge(&mut battle);
            let duels: Vec<_> = scenes(&events)
                .filter(|&id| id == DUEL || id == PLEA)
                .collect();
            assert_eq!(duels, [expected], "{route} {hp}/{total}");
            assert_eq!(battle.souls_gained(), i64::from(expected == DUEL));
            assert!(events.contains(&BattleEvent::Victory));
            assert_eq!(battle.flag("hua_xiong_spared"), 0);
        }
        s.units[h].hp = 0;
        s.units[h].state = hero_core::battle::UnitState::Retreated;
        assert!(!scenes(&challenge(&mut s)).any(|id| id == DUEL || id == PLEA));
    }
}

#[test]
fn plea_choice_survives_victory_and_changes_the_next_battle() {
    let p = pack();
    for (hp, choice, spared) in [(1, Some(0), true), (1, Some(1), false), (1000, None, false)] {
        let mut c = CampaignState::new_game(p);
        c.jump(p, "c0_s0_b5_battle").unwrap();
        let mut s = start("c0_s0_b5", 1);
        let h = s.find_unit("hua_xiong").unwrap();
        let g = s.find_unit("guan_yu").unwrap();
        let level = s.units[g].level;
        s.units[h].hp = hp;
        let events = challenge(&mut s);
        let mut pending = choice;
        let mut dialogue = String::new();
        for id in scenes(&events) {
            c.merge_battle_flags(&s);
            let mut scene = DramaRunner::new(p, id).unwrap();
            let mut duel_ended = false;
            loop {
                match scene.next(p, &mut c).unwrap() {
                    Step::DuelEnd => duel_ended = true,
                    Step::Line { text, .. } => dialogue.push_str(&text),
                    Step::Choice(options) => {
                        assert!(duel_ended);
                        assert_eq!(options, ["放过华雄", "斩杀华雄"]);
                        assert_eq!(c.flag("hua_xiong_spared"), 0);
                        assert!(!dialogue.contains("斩于马下"));
                        scene.choose(p, pending.take().unwrap()).unwrap();
                    }
                    Step::End => break,
                    _ => {}
                }
            }
            s.take_scene_flags(&c.flags);
        }
        assert!(pending.is_none());
        assert_eq!(dialogue.contains("二哥斩了华雄"), !spared);
        assert_eq!(dialogue.contains("降者勿伤"), spared);
        assert_eq!(dialogue.contains("日后必报"), spared);
        assert!(!dialogue.contains("麦城"));
        c.apply_battle_result(p, &s);
        assert_eq!(c.officer("guan_yu").unwrap().level, level + 1);
        assert_eq!(c.advance(p).unwrap(), "c0_s0_b6");
        let mut loaded: CampaignState =
            serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        assert_eq!(loaded.flag("hua_xiong_spared"), i64::from(spared));
        assert_eq!(loaded.flag(hero_core::gear::SOUL), i64::from(!spared));
        maicheng::check_inherited_choice(loaded.clone(), spared);
        let mut next = DramaRunner::new(p, "orig_c0_s0_b7_2").unwrap();
        loop {
            match next.next(p, &mut loaded).unwrap() {
                Step::Line { text, .. } => {
                    assert_eq!(text.contains("求饶"), spared);
                    assert_eq!(text.contains("能斩华雄"), !spared);
                    break;
                }
                Step::End => panic!("missing Hulao dialogue"),
                _ => {}
            }
        }
    }
}

#[test]
fn lines_and_reinforcements() {
    for name in ["c0_s0_b5", "c0_s0_b5_f0", "c0_s0_b5_f1", "c0_s0_b5_f0_f1"] {
        let mut s = start(name, 2);
        assert_eq!(
            s.sentries(),
            [(17, (false, 20)), (13, (false, 20)), (8, (false, 20))].into()
        );
        let mut cells = BTreeSet::new();
        for u in &s.units {
            assert!(cells.insert(u.pos), "{} 重叠 {:?}", name, u.pos);
            let class = pack().class(&u.class).unwrap();
            assert!(
                s.terrain_at(pack(), u.pos)
                    .unwrap()
                    .move_cost(&class.move_type)
                    .is_some(),
                "{} {}",
                u.name,
                u.class
            );
            if u.side == Side::Enemy {
                let x = u.ai_pos.unwrap().x;
                assert!(u.pos.x < x);
                assert!(match x {
                    17 => u.level == 2,
                    13 => u.level == 4,
                    8 => u.level >= 6,
                    _ => false,
                });
            }
        }
        s.apply(pack(), Action::EndPhase).unwrap();
        while s.phase != Side::Player {
            let log = s.run_ai_phase(pack());
            assert!(!log
                .iter()
                .any(|e| matches!(e, BattleEvent::Strike { .. } | BattleEvent::Moved { .. })));
        }
    }
}
#[test]
fn hidden_thresholds_wake_each_zone_on_its_first_tile() {
    let p = pack();
    for x in [18, 17, 14, 13, 9, 8] {
        let mut s = start("c0_s0_b5", 7);
        let g = s.find_unit("guan_yu").unwrap();
        let y = if x >= 17 {
            10
        } else if x >= 13 {
            6
        } else {
            9
        };
        // Keep the original terrain and guards, clearing just this one-step test path.
        for col in [x, x + 1] {
            if let Some(other) = s.unit_at(Pos::new(col, y)) {
                s.units[other].pos = Pos::new(16, 8 + col - x);
            }
        }
        s.units[g].pos = Pos::new(x + 1, y);
        s.apply(
            p,
            Action::Move {
                unit: g,
                to: Pos::new(x, y),
            },
        )
        .unwrap_or_else(|err| panic!("移动至 {x}, {y} 出错 {err:?}"));
        for (threshold, (awake, count)) in s.sentries() {
            assert_eq!(count, 20);
            assert_eq!(awake, x <= threshold, "位置 {x}，分界 {threshold}");
        }
    }
}

#[test]
fn alarms_persist_and_formation_does_not_overlap() {
    let p = pack();
    let mut s = start("c0_s0_b5", 7);
    let guan = s.find_unit("guan_yu").unwrap();
    s.apply(
        p,
        Action::Move {
            unit: guan,
            to: Pos::new(16, 10),
        },
    )
    .unwrap();
    assert_eq!(
        s.sentries(),
        [(17, (true, 20)), (13, (false, 20)), (8, (false, 20))].into()
    );
    s.apply(p, Action::EndPhase).unwrap();
    assert_eq!(s.phase, Side::Enemy);
    let mut loaded: BattleState =
        serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    let before = s.clone();
    let ev = s.run_ai_phase(p);
    assert_eq!(loaded.run_ai_phase(p), ev);
    assert_eq!(loaded, s);
    let paths = ev
        .iter()
        .filter_map(|e| {
            if let BattleEvent::Moved { unit, path } = e {
                Some((*unit, path))
            } else {
                None
            }
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert!(paths.len() >= 3);
    for tick in 0..=7 {
        let mut cells = BTreeSet::new();
        for u in &before.units {
            let at = paths
                .get(&u.id)
                .map_or(u.pos, |path| path[tick.min(path.len() - 1)]);
            assert!(cells.insert(at), "第 {tick} 步有重叠 {:?}", at);
            if u.side == Side::Enemy && u.ai_pos.unwrap().x < 17 {
                assert_eq!(u.pos, at);
            }
        }
    }
}
#[test]
fn sweep_hits_only_enemies_and_does_not_chain() {
    let mut s = start("c0_s0_b5", 1);
    let g = s.find_unit("guan_yu").unwrap();
    assert_eq!(
        s.units[g].equip.weapon.as_deref(),
        Some("green_dragon_blade")
    );
    let z = s.find_unit("zhang_fei").unwrap();
    s.units[g].pos = Pos::new(16, 9);
    s.units[z].pos = Pos::new(16, 8);
    let target = s.unit_at(Pos::new(15, 9)).unwrap();
    let expected = s.sweep_targets(g, target);
    assert_eq!(expected.len(), 5);
    let log = s.apply(pack(), Action::Attack { unit: g, target }).unwrap();
    let hits = log
        .iter()
        .filter_map(|e| {
            if let BattleEvent::Strike {
                defender,
                counter: false,
                ..
            } = e
            {
                Some(*defender)
            } else {
                None
            }
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(hits.len(), 6);
    assert!(expected.iter().all(|i| hits.contains(i)));
    assert!(!hits.contains(&z));
}
#[test]
fn spear_can_crit_and_forecast_does_not_advance_the_roll() {
    let mut kinds = BTreeSet::new();
    for seed in 1..=40 {
        let mut s = start("c0_s0_b5", seed);
        let unit = s.find_unit("zhang_fei").unwrap();
        s.units[unit].pos = Pos::new(16, 9);
        let target = s.unit_at(Pos::new(15, 9)).unwrap();
        let base = s.forecast_attack(pack(), unit, target).damage;
        let mut clone = s.clone();
        let action = Action::Attack { unit, target };
        let log = s.apply(pack(), action.clone()).unwrap();
        assert_eq!(clone.apply(pack(), action).unwrap(), log);
        let crit = log
            .iter()
            .any(|e| matches!(e, BattleEvent::Technique { .. }));
        assert!(log.iter().any(
            |e| matches!(e,BattleEvent::Strike{damage,..} if *damage==base*if crit{2}else{1})
        ));
        kinds.insert(crit);
    }
    assert_eq!(kinds.len(), 2);
}
#[test]
fn liu_heals_and_rallies_at_level_one() {
    for (strategy, base, cost) in [("kind_heal", 430, 6), ("rally_army", 150, 9)] {
        let mut s = start("c0_s0_b5", 3);
        let unit = s.find_unit("liu_bei").unwrap();
        assert_eq!(s.units[unit].equip.weapon.as_deref(), Some("twin_swords"));
        let g = s.find_unit("guan_yu").unwrap();
        s.units[unit].pos = Pos::new(20, 11);
        s.units[g].hp = 100;
        s.units[g].morale = 30;
        let target = if strategy == "kind_heal" {
            s.units[g].pos
        } else {
            s.units[unit].pos
        };
        assert!(s
            .usable_strategies(pack(), unit)
            .contains(&strategy.to_string()));
        let expected = (base + 64 / 20) * 105 / 100 * 130 / 100;
        let forecast = s.forecast_strategy(pack(), unit, strategy, target);
        assert_eq!(
            forecast.iter().find(|f| f.unit == g).unwrap().amount,
            -expected
        );
        s.apply(
            pack(),
            Action::Strategy {
                unit,
                strategy: strategy.into(),
                target,
            },
        )
        .unwrap();
        // 一级刘备智力 64，双剑治疗量增加 5%，原版算法至多再浮动一成。
        assert!((expected..=expected * 110 / 100).contains(&(s.units[g].hp - 100)));
        assert_eq!(pack().strategy(strategy).unwrap().mp, cost);
        if strategy == "rally_army" {
            assert!((60..=63).contains(&s.units[g].morale))
        }
        let hp = s.units[g].hp;
        s.apply(pack(), Action::EndPhase).unwrap();
        s.run_ai_phase(pack());
        assert!(s.units[g].hp > hp);
    }
}

#[test]
fn scripted_marches_use_connected_roads() {
    use hero_core::walking::Area;
    use std::collections::BTreeMap;
    let p = pack();
    let world = p.world.as_ref().unwrap();
    let script = include_str!("../../../中文剧本/base/dramas/original_places.drama");
    let mut tested = 0;
    for scene in script.split("== ").skip(1) {
        let mut lines = scene.lines();
        let label = lines.next().unwrap();
        let Some((name, _)) = label.rsplit_once("_r") else {
            continue;
        };
        let Some(place) = p.places.get(name) else {
            continue;
        };
        let chapter = world
            .chapter
            .iter()
            .find(|ch| ch.file == place.file)
            .unwrap();
        let roads = world.map.iter().find(|m| m.id == chapter.map).unwrap();
        let area = Area {
            label: chapter.map.clone(),
            id: 0,
            scene: chapter.map.clone(),
            exit: None,
            walk: roads.roads.clone(),
        };
        let mut on_map = false;
        let mut actors = BTreeMap::new();
        for line in lines {
            let args: Vec<_> = line.split_whitespace().collect();
            match &args[..] {
                ["@map", kind, ..] => {
                    on_map = *kind == "campaign";
                    actors.clear();
                }
                ["@actor", who, _, x, y, _] if on_map => {
                    actors.insert(*who, [x.parse::<i32>().unwrap(), y.parse().unwrap()]);
                }
                ["@actor_move", who, x, y, _] if on_map => {
                    let to = [x.parse::<i32>().unwrap(), y.parse().unwrap()];
                    if let Some(from) = actors.insert(*who, to) {
                        let path = area
                            .path(from, to, &Default::default(), false)
                            .unwrap_or_else(|| panic!("{label} {who} {from:?} -> {to:?}"));
                        assert!(path.into_iter().all(|t| area.walkable(t)));
                        tested += 1;
                    }
                }
                _ => {}
            }
        }
    }
    eprintln!("已核对 {tested} 段剧本行军");
    assert!(tested > 10);
}

#[test]
fn crossing_two_lines_and_falling_back_keeps_only_those_zones_awake() {
    let p = pack();
    let mut s = start("c0_s0_b5", 2);
    let g = s.find_unit("guan_yu").unwrap();
    // Clear two consecutive tiles at the front of the formation.
    for (x, to) in [(13, Pos::new(16, 8)), (14, Pos::new(16, 9))] {
        let blocker = s.unit_at(Pos::new(x, 6)).unwrap();
        s.units[blocker].pos = to;
    }
    let origin = s.units[g].pos;
    s.units[g].pos = Pos::new(14, 6);
    s.apply(
        p,
        Action::Move {
            unit: g,
            to: Pos::new(13, 6),
        },
    )
    .unwrap();
    assert_eq!(
        s.sentries(),
        [(17, (true, 20)), (13, (true, 20)), (8, (false, 20))].into()
    );
    s.units[g].pos = origin;
    s.apply(p, Action::EndPhase).unwrap();
    s.run_ai_phase(p);
    assert!(s.sentries()[&13].0);
    assert!(!s.sentries()[&8].0);
}

// 单格隘口。用实战兵种、事件和随机数，只缩小地图可达范围。
fn pass_corridor(seed: u64) -> (BattleState, usize, [usize; 3]) {
    use hero_core::{battle::UnitState, battledef::AiMode};
    let mut s = start("c0_s0_b5", seed);
    let g = s.find_unit("guan_yu").unwrap();
    let guards: Vec<_> = s
        .units
        .iter()
        .filter(|u| u.class == "gate_picket")
        .map(|u| u.id)
        .take(3)
        .collect();
    s.phase = Side::Enemy;
    for u in &mut s.units {
        if u.side == Side::Enemy && !u.commander {
            u.state = UnitState::Hidden;
        }
    }
    for pos in s.map.positions().collect::<Vec<_>>() {
        s.map.set_terrain(pos, "wall");
    }
    for x in 8..=17 {
        s.map.set_terrain(Pos::new(x, 10), "plain");
    }
    s.units[g].pos = Pos::new(17, 10);
    for (i, &id) in guards.iter().enumerate() {
        let u = &mut s.units[id];
        u.ai = AiMode::Aggressive;
        u.state = UnitState::Active;
        u.pos = Pos::new(16 - i as i32, 10);
    }
    (s, g, guards.try_into().unwrap())
}

// Replay the simultaneous steps and sequential exchanges on a separate occupancy grid.
fn check_phase(s: &BattleState, events: &[BattleEvent]) {
    let mut positions: Vec<_> = s
        .units
        .iter()
        .map(|u| u.is_active().then_some(u.pos))
        .collect();
    let mut spent = vec![0; s.units.len()];
    let mut attacks = BTreeSet::new();
    let mut log = events.iter().peekable();
    while let Some(e) = log.next() {
        match e {
            BattleEvent::Moved { unit, path } => {
                let mut wave = vec![(*unit, path)];
                while let Some(BattleEvent::Moved { unit, path }) = log.peek() {
                    wave.push((*unit, path));
                    log.next();
                }
                for &(id, p) in &wave {
                    assert_eq!(p.first().copied(), positions[id]);
                    let u = &s.units[id];
                    assert!(!u.acted && !u.moved && u.ai != hero_core::battledef::AiMode::Hold);
                }
                for tick in 1..wave.iter().map(|(_, p)| p.len()).max().unwrap() {
                    let mut edges = BTreeSet::new();
                    for &(id, p) in &wave {
                        if tick >= p.len() || p[tick] == p[tick - 1] {
                            continue;
                        }
                        let (a, b) = (p[tick - 1], p[tick]);
                        assert_eq!(a.manhattan(b), 1);
                        assert!(!edges.contains(&(b, a)), "对穿");
                        edges.insert((a, b));
                        let ty = &pack().class(&s.units[id].class).unwrap().move_type;
                        spent[id] += s.terrain_at(pack(), b).unwrap().move_cost(ty).unwrap() as i32;
                        assert!(
                            spent[id] <= s.move_points(pack(), id),
                            "重复发放移动力 {id}"
                        );
                        positions[id] = Some(b);
                    }
                    let mut occupied = BTreeSet::new();
                    for pos in positions.iter().flatten() {
                        assert!(occupied.insert(*pos), "抢格 {pos:?}");
                    }
                }
            }
            BattleEvent::Strike {
                attacker,
                defender,
                counter,
                ..
            } => {
                let (a, b) = (positions[*attacker].unwrap(), positions[*defender].unwrap());
                if !counter {
                    assert!(attacks.insert(*attacker));
                    assert!(s.attack_tiles(pack(), *attacker, a).contains(&b));
                }
            }
            BattleEvent::PassCleave { caster, hits, .. } => {
                assert!(attacks.insert(*caster));
                for h in hits {
                    assert!(positions[h.unit].is_some());
                }
            }
            BattleEvent::Retreated { unit } => positions[*unit] = None,
            BattleEvent::PhaseStart { .. } => break,
            _ => {}
        }
    }
}

#[test]
fn two_counters_open_the_same_slot_twice() {
    let mut chained = 0;
    for seed in 1..=16 {
        let (mut s, g, [a, b, c]) = pass_corridor(seed);
        s.units[a].hp = 1;
        s.units[b].hp = 1;
        let before = s.clone();
        let events = s.run_ai_phase(pack());
        check_phase(&before, &events);
        let blows = events
            .iter()
            .filter_map(|e| {
                if let BattleEvent::Strike {
                    attacker,
                    defender,
                    counter: false,
                    ..
                } = e
                {
                    Some((*attacker, *defender))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        let mut expected = vec![(a, g)];
        if !s.units[a].is_active() {
            expected.push((b, g));
        }
        if !s.units[b].is_active() {
            chained += 1;
            expected.push((c, g));
            let mut replay: BattleState =
                serde_json::from_str(&serde_json::to_string(&before).unwrap()).unwrap();
            assert_eq!(replay.run_ai_phase(pack()), events);
            assert_eq!(s, replay);
        }
        assert_eq!(blows, expected);
        assert_eq!(s.units[expected.last().unwrap().0].pos, Pos::new(16, 10));
    }
    assert!(chained > 0);
}

#[test]
fn no_free_movement_or_inactive_replacements() {
    use hero_core::{battle::ActiveStatus, battledef::AiMode, data::StatusKind};
    for mode in 0..5 {
        let (mut s, _, [a, b, c]) = pass_corridor(1);
        s.units[a].pos = Pos::new(13, 10);
        s.units[b].pos = Pos::new(12, 10);
        s.units[c].pos = Pos::new(11, 10);
        s.units[a].hp = 1;
        match mode {
            0 => s.units[b].ai = AiMode::Hold,
            1 => s.units[b].moved = true,
            2 => s.units[b].acted = true,
            3 => s.units[b].statuses.push(ActiveStatus {
                status: StatusKind::Confused,
                turns: 2,
            }),
            _ => s.units[b].pos = Pos::new(10, 10),
        }
        let before = s.clone();
        let events = s.run_ai_phase(pack());
        check_phase(&before, &events);
        if mode < 4 {
            assert_eq!(s.units[b].pos, before.units[b].pos);
        }
        assert!(!events
            .iter()
            .any(|e| matches!(e,BattleEvent::Strike{attacker,..} if [b,c].contains(attacker))));
    }
}

#[test]
fn when_a_target_falls_its_attackers_retarget_and_move() {
    let (mut s, g, [a, b, c]) = pass_corridor(4);
    let z = s.find_unit("zhang_fei").unwrap();
    s.units[g].hp = 1;
    s.units[z].pos = Pos::new(19, 10);
    s.units[b].pos = Pos::new(17, 9);
    for x in 17..=19 {
        s.map.set_terrain(Pos::new(x, 9), "plain");
        s.map.set_terrain(Pos::new(x, 10), "plain");
    }
    s.units[c].acted = true;
    let before = s.clone();
    let events = s.run_ai_phase(pack());
    check_phase(&before, &events);
    let attacks = events
        .iter()
        .filter_map(|e| match e {
            BattleEvent::Strike {
                attacker,
                defender,
                counter: false,
                ..
            } => Some((*attacker, *defender)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(attacks, [(a, g), (b, z)]);
    let gone = events
        .iter()
        .position(|e| matches!(e,BattleEvent::Retreated{unit} if *unit==g))
        .unwrap();
    let moved = events
        .iter()
        .position(|e| matches!(e,BattleEvent::Moved{unit,..} if *unit==b))
        .unwrap();
    assert!(gone < moved);
}

#[test]
fn pass_boss_fires_on_the_best_axis_then_recharges() {
    use hero_core::battledef::AiMode;
    let p = pack();
    for (dx, dy) in [(1, 0), (-1, 0), (0, -1), (0, 1)] {
        let (mut s, g, guards) = pass_corridor(8);
        let hx = s.find_unit("hua_xiong").unwrap();
        let z = s.find_unit("zhang_fei").unwrap();
        let l = s.find_unit("liu_bei").unwrap();
        let o = Pos::new(10, 10);
        let along = |d: i32| o.offset(dx * d, dy * d);
        for pos in s.map.positions().collect::<Vec<_>>() {
            s.map.set_terrain(pos, "plain");
        }
        s.units[hx].pos = o;
        s.units[hx].ai = AiMode::Aggressive;
        for i in guards {
            s.units[i].ai = AiMode::Hold;
        }
        s.units[guards[0]].pos = along(1);
        s.units[guards[1]].pos = Pos::new(3, 9);
        s.units[guards[2]].pos = Pos::new(2, 9);
        s.units[z].pos = along(3);
        s.units[l].pos = along(5);
        s.units[g].pos = o.offset(4 * dy, 4 * dx);
        let before = s.clone();
        let ev = s.run_ai_phase(p);
        check_phase(&before, &ev);
        let (caster, end, hits) = ev
            .iter()
            .find_map(|e| match e {
                BattleEvent::PassCleave { caster, end, hits } => Some((*caster, *end, hits)),
                _ => None,
            })
            .unwrap();
        assert_eq!((caster, end), (hx, along(5)));
        assert_eq!(hits.len(), 2);
        for (h, (victim, pct)) in hits.iter().zip([(z, 100), (l, 65)]) {
            assert_eq!(h.unit, victim);
            assert_eq!(
                h.damage,
                (before.forecast_attack(p, hx, victim).damage * pct / 100).max(1)
            );
            assert!(h.morale <= -10);
        }
        assert_eq!(s.cleave_cooldown(), 1);
        let mut saved: BattleState =
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(saved.cleave_cooldown(), 1);
        // Keep the positions fixed to isolate cooldown from movement and physical attacks.
        for expected in [false, true] {
            saved.phase = Side::Enemy;
            saved.units[hx].moved = true;
            saved.units[hx].acted = false;
            let el = saved.run_ai_phase(p);
            assert_eq!(
                el.iter()
                    .any(|e| matches!(e, BattleEvent::PassCleave { .. })),
                expected
            );
        }
    }
}

#[test]
fn dormant_boss_cannot_cast_and_story_duel_has_priority() {
    use hero_core::battledef::AiMode;
    let (mut s, g, guards) = pass_corridor(9);
    for i in guards {
        s.units[i].ai = AiMode::Hold;
    }
    let hx = s.find_unit("hua_xiong").unwrap();
    s.units[hx].pos = Pos::new(12, 10);
    assert!(!s
        .run_ai_phase(pack())
        .iter()
        .any(|e| matches!(e, BattleEvent::PassCleave { .. })));
    s.phase = Side::Enemy;
    s.units[hx].ai = AiMode::Aggressive;
    s.units[hx].acted = false;
    s.units[g].pos = Pos::new(11, 10);
    let events = s.run_ai_phase(pack());
    assert!(!events
        .iter()
        .any(|e| matches!(e, BattleEvent::PassCleave { .. })));
    assert!(events.contains(&BattleEvent::Victory));
}

#[test]
fn check_all_pass_routes_step_by_step() {
    for route in ["c0_s0_b5", "c0_s0_b5_f0", "c0_s0_b5_f1", "c0_s0_b5_f0_f1"] {
        for seed in [1, 2, 3, 4] {
            let mut s = start(route, seed);
            let g = s.find_unit("guan_yu").unwrap();
            s.apply(
                pack(),
                Action::Move {
                    unit: g,
                    to: Pos::new(16, 10),
                },
            )
            .unwrap();
            s.apply(pack(), Action::EndPhase).unwrap();
            for _ in 0..90 {
                if s.outcome.is_some() {
                    break;
                }
                let before = s.clone();
                let events = s.run_ai_phase(pack());
                if before.phase == Side::Enemy {
                    check_phase(&before, &events);
                }
                assert!(s.phase != before.phase || s.outcome.is_some());
            }
            assert!(s.outcome.is_some());
        }
    }
}

#[test]
fn letter_arrow_respects_the_alarm_range_and_morale_before_damage() {
    use hero_core::{battle::UnitState, battledef::AiMode};
    let p = pack();
    for morale in [49, 50] {
        let mut s = start("c0_s0_b5", 1);
        let li = s.find_unit("li_su").unwrap();
        let player = s.find_unit("liu_bei").unwrap();
        let ally = s.find_unit("hua_xiong").unwrap();
        for u in &mut s.units {
            if ![li, player, ally].contains(&u.id) {
                u.state = UnitState::Hidden;
            }
            u.moved = true;
        }
        s.phase = Side::Enemy;
        let at = Pos::new(8, 10);
        let target = at.offset(1, 1);
        s.units[li].pos = at;
        s.units[ally].pos = at.offset(-2, 0);
        s.units[player].pos = target;
        s.units[player].morale = morale;
        let aims = |s: &BattleState| s.strategy_targets(p, li, "persuasion", at);
        assert!(aims(&s).is_empty());
        s.units[li].ai = AiMode::Aggressive;
        for d in [1, 3] {
            s.units[player].pos = at.offset(d, 0);
            assert!(aims(&s).is_empty());
        }
        s.units[player].pos = target;
        assert_eq!(aims(&s), [target]);
        let events = s.run_ai_phase(p);
        let hits = events
            .iter()
            .find_map(|e| match e {
                BattleEvent::StrategyUsed {
                    caster,
                    strategy,
                    hits,
                    ..
                } if *caster == li && strategy == "persuasion" => Some(hits),
                _ => None,
            })
            .expect("出动后应优先射出帛书");
        assert_eq!(hits.len(), 1);
        let hit = &hits[0];
        assert_eq!(hit.unit, player);
        assert!(hit.success && hit.damage > 0);
        let hp = s.units[player].max_hp;
        let natural = (hit.damage * p.rules.morale_loss_pct + hp - 1) / hp;
        assert_eq!(hit.morale, -natural - if morale == 49 { 10 } else { 5 });
        assert_eq!(s.signature_cooldown(li), 2);
    }
}
