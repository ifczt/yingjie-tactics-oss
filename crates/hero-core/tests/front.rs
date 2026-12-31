#![cfg(feature = "local-campaign")]

//! Tests use the campaign the Chinese launcher actually opens.
use hero_core::{
    battle::{Action, ActionError, BattleEvent, BattleState, Outcome, UnitState},
    battledef::{AiMode, Side},
    campaign::{CampaignState, Difficulty},
    geom::Pos,
    pack::{DirSource, Pack},
};
use std::{collections::BTreeSet, sync::OnceLock};

fn pack() -> &'static Pack {
    static FULL: OnceLock<Pack> = OnceLock::new();
    FULL.get_or_init(|| {
        Pack::load(&DirSource {
            root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base"),
        })
        .expect("请先通过 ./dev.sh prepare 组装中文资源")
    })
}

fn start(id: &str) -> BattleState {
    BattleState::new(pack(), id, &CampaignState::new_game(pack()), 1).unwrap()
}
fn reload(s: &BattleState) -> BattleState {
    serde_json::from_slice(&serde_json::to_vec(s).unwrap()).unwrap()
}

#[test]
fn routes_have_consistent_ranks_and_real_deployments() {
    let p = pack();
    let mut n = 0;
    let mut bases = BTreeSet::new();
    let mut ranks = BTreeSet::new();
    for (id, def) in &p.battles {
        if !id.starts_with('c') || id.starts_with("c0_") {
            assert!(def.front.is_none());
            continue;
        }
        let f = def.front.unwrap();
        let base = id.split("_f").next().unwrap();
        assert_eq!(p.battles[base].front, def.front);
        bases.insert(base);
        ranks.insert(f.rank);
        n += 1;
        let mut s = start(id);
        let first = s
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && u.is_active())
            .count();
        let total = s.units.iter().filter(|u| u.side == Side::Enemy).count();
        let original = def.units.iter().filter(|u| u.side == Side::Enemy).count();
        if f.pursuit.is_some() {
            assert_eq!(
                (id.as_str(), original, first, total),
                ("c3_s4_b0", 16, 17, 116)
            );
        } else {
            assert_eq!(
                total,
                original
                    + (80 + f.rank as usize)
                        .saturating_sub(original)
                        .min(f.reserve_limit.unwrap_or(999))
            );
        }
        let floor = 6 + 2 * u32::from(f.rank);
        assert!(s
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy)
            .all(|u| u.level >= floor && u.level <= p.rules.level_cap));
        assert!(s
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && u.commander)
            .all(|u| u.level >= floor + 6));
        let mut deployed = 0;
        let mut seen = BTreeSet::new();
        s.begin(p);
        while !s.is_over() && s.turn <= 13 {
            let mut occupied = BTreeSet::new();
            for u in s.units.iter().filter(|u| u.is_active()) {
                assert!(occupied.insert(u.pos), "{id} 重叠 {:?}", u.pos);
                if !u.group.as_deref().is_some_and(|g| g.starts_with("front_")) {
                    continue;
                }
                if !seen.insert(u.id) {
                    continue;
                }
                deployed += 1;
                let terrain = s.terrain_at(p, u.pos).unwrap();
                assert!(terrain.move_cost(&p.classes[&u.class].move_type).is_some());
                assert!(!def.deploy.slots.contains(&u.pos));
                assert!(!def.treasures.iter().any(|t| t.pos == u.pos));
                assert!(!def.units.iter().any(|v| v.pos == u.pos));
                assert!(!s
                    .units
                    .iter()
                    .any(|v| v.side != Side::Enemy && v.is_active() && v.pos.manhattan(u.pos) < 5));
            }
            if s.turn == 3 && s.phase == Side::Enemy {
                let mut saved = reload(&s);
                assert_eq!(
                    s.apply(p, Action::EndPhase),
                    saved.apply(p, Action::EndPhase)
                );
                assert_eq!(s, saved);
            } else {
                s.apply(p, Action::EndPhase).unwrap();
            }
        }
        if f.pursuit.is_some() {
            assert_eq!(deployed, 100, "{id}");
        } else if f.formation.is_some() {
            assert_eq!(f.reserve_limit, Some(0), "{id}");
            assert_eq!(deployed, 0, "{id}");
            assert_eq!(first, [84, 96, 120][f.rank as usize - 1], "{id}");
        } else {
            assert!(deployed > 0, "{id}");
        }
        let active_reserves = s
            .units
            .iter()
            .filter(|u| {
                u.is_active() && u.group.as_deref().is_some_and(|g| g.starts_with("front_"))
            })
            .count();
        if f.pursuit.is_some() {
            assert_eq!(active_reserves, 100, "{id}");
        } else {
            assert!(
                active_reserves
                    <= (24 + usize::from(f.rank) * 3 / 5).min(14 + 3 * def.deploy.max as usize)
            );
        }
        assert!(s.is_over() || s.next_reserves().is_none());
        println!(
            "{:02} {id} {} 首发{first} 原军{original} 预备{} 静态入场{deployed}",
            f.rank,
            def.name,
            total - original
        );
    }
    assert_eq!((n, bases.len(), ranks.len()), (70, 62, 53));
}

#[test]
fn circuit_and_difficulty_follow_campaign_not_filenames() {
    let p = pack();
    let mut c = CampaignState::new_game(p);
    let min_level = |c: &CampaignState, id: &str| {
        BattleState::new(p, id, c, 1)
            .unwrap()
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy)
            .map(|u| u.level)
            .min()
            .unwrap()
    };
    let a = min_level(&c, "c1_s2_b5");
    c.battles_won.push("c1_s2_b5".into());
    assert_eq!(min_level(&c, "c1_s2_b3"), a + 2);
    c.battles_won.push("c1_s2_b3".into());
    assert_eq!(min_level(&c, "c1_s2_b4"), a + 4);
    assert!(min_level(&c, "c1_s2_b12") > a + 4);
    let at = min_level(&c, "c4_s2_b4");
    c.difficulty = Difficulty::Easy;
    assert!(min_level(&c, "c4_s2_b4") < at);
    c.difficulty = Difficulty::Hard;
    assert!(min_level(&c, "c4_s2_b4") > at);
}

#[test]
#[ignore = "用随关卡成长的测试队伍测量难度，需 release 模式"]
fn field_trials() {
    let p = pack();
    let mut ids: Vec<_> = p
        .battles
        .values()
        .filter(|b| b.front.is_some() && !b.id.contains("_f"))
        .collect();
    ids.sort_by_key(|b| b.front.unwrap().rank);
    let mut wins = 0;
    let maps = ids.len() as u64;
    let seeds = std::env::var("FRONT_SEEDS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(1)
        .max(1);
    let level_bonus = std::env::var("FRONT_BONUS")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    println!("测试队伍按增援先遣队等级加 {level_bonus} 级，补足出战人数，自动升阶，逐地图重置");
    for b in ids {
        let mut c = CampaignState::new_game(p);
        let rank = u32::from(b.front.unwrap().rank);
        let level = ((6 + rank * 2).saturating_add(level_bonus)).min(200);
        for id in [
            "jian_yong",
            "zhao_yun",
            "guan_ping",
            "zhou_cang",
            "zhuge_liang",
            "huang_zhong",
            "ma_chao",
            "wei_yan",
            "ma_dai",
            "jiang_wei",
            "zhang_bao",
            "guan_xing",
            "sun_qian",
        ] {
            if !b
                .units
                .iter()
                .any(|u| u.side == Side::Enemy && u.officer.as_deref() == Some(id))
            {
                c.join(p, id).unwrap();
            }
        }
        for id in b.deploy.required.iter().chain(
            b.units
                .iter()
                .filter(|u| u.side == Side::Player)
                .filter_map(|u| u.officer.as_ref()),
        ) {
            c.join(p, id).unwrap();
        }
        for u in &mut c.roster {
            u.level = level;
        }
        for id in c.roster.iter().map(|u| u.id.clone()).collect::<Vec<_>>() {
            while let Some(course) = c
                .courses(p, &id)
                .into_iter()
                .find(|k| matches!(k.action, "激发" | "升阶") && k.level <= level)
            {
                use hero_core::career::Requirement;
                match &course.need {
                    Requirement::Item(key) => c.add_item(key, 1),
                    Requirement::Trial(t) => {
                        for item in t.tasks {
                            c.flags.insert(item.key.into(), item.goal);
                        }
                    }
                    Requirement::Unlocked => unreachable!(),
                }
                c.train(p, &id, &course.target).unwrap();
            }
        }
        for seed in 1..=seeds {
            let mut s = BattleState::new(p, &b.id, &c, seed).unwrap();
            let players = s.units.iter().filter(|u| u.side == Side::Player).count();
            s.begin(p);
            let mut skills = Vec::new();
            while !s.is_over() {
                for e in s.run_ai_phase(p) {
                    if let BattleEvent::StrategyUsed { strategy, .. } = e {
                        if p.strategies[&strategy].signature.is_some() {
                            skills.push(strategy)
                        }
                    }
                }
            }
            if s.outcome == Some(Outcome::Victory) {
                wins += 1;
            }
            println!(
                "{} {} 种子{seed} Lv{level} 我军{players} 第{}回合 {:?} {}",
                b.id,
                b.name,
                s.turn,
                s.outcome.unwrap(),
                skills.join(" ")
            );
        }
    }
    println!("胜出 {wins}/{}", maps * seeds);
}

#[test]
fn named_enemies_can_cast_once_then_recover_in_their_own_time() {
    let p = pack();
    for (id, officer, skill, interval, count, morale, damage) in [
        ("c1_s0_b4", "feng_ji", "sow_doubt", 3, 1, 8, 0),
        ("c1_s0_b13", "zhang_he", "flank_strike", 2, 1, 12, 185),
        ("c1_s3_b1", "zhang_liao", "xiaoyao_roar", 3, 2, 15, 145),
        ("c1_s1_b7", "cao_cao", "wei_command", 3, 3, 18, 155),
        ("c1_s3_b4", "lu_bu", "peerless_dance", 3, 1, 15, 175),
    ] {
        let mut s = start(id);
        let caster = s.find_unit(officer).unwrap();
        assert_eq!(s.signature(p, caster).unwrap().id, skill);
        let friendly = s
            .units
            .iter()
            .find(|u| u.side == Side::Enemy && u.officer.is_none())
            .unwrap()
            .id;
        let o = Pos::new(6, 6);
        for at in s.map.positions().collect::<Vec<_>>() {
            s.map.set_terrain(at, "plain");
        }
        for u in &mut s.units {
            u.state = UnitState::Hidden;
            u.acted = false;
        }
        for (who, at) in [
            ("liu_bei", o.offset(2, 0)),
            ("zhang_fei", o.offset(1, 1)),
            ("guan_yu", o.offset(3, 1)),
        ] {
            let i = s.units.iter().position(|u| u.matches(who)).unwrap();
            s.units[i].state = UnitState::Active;
            s.units[i].pos = at;
            s.units[i].hp = 10000;
            s.units[i].max_hp = 10000;
        }
        s.units[caster].state = UnitState::Active;
        s.units[caster].pos = o;
        s.units[caster].ai = AiMode::Hold;
        s.units[caster].mp = 0;
        s.units[friendly].state = UnitState::Active;
        s.units[friendly].pos = o.offset(2, 1);
        s.phase = Side::Enemy;
        let target = if skill == "xiaoyao_roar" {
            o
        } else {
            o.offset(2, 0)
        };
        let cast = |unit, target| Action::Strategy {
            unit,
            strategy: skill.into(),
            target,
        };
        assert!(s.usable_strategies(p, caster).contains(&skill.to_owned()));
        assert!(!s.usable_strategies(p, friendly).contains(&skill.to_owned()));
        assert!(s
            .strategy_targets(p, friendly, skill, s.units[friendly].pos)
            .is_empty());
        let before = s.clone();
        assert_eq!(
            s.apply(p, cast(friendly, target)),
            Err(ActionError::UnknownStrategy(skill.into()))
        );
        assert_eq!(
            s.apply(p, cast(caster, o.offset(5, 0))),
            Err(ActionError::OutOfRange)
        );
        assert_eq!(s, before);
        assert!(
            s.ai_actions(p, caster)
                .iter()
                .any(|a| matches!(a,Action::Strategy{strategy,..} if strategy==skill)),
            "{officer}"
        );
        let forecast = s.forecast_strategy(p, caster, skill, target);
        assert_eq!(forecast.len(), count);
        let events = s.apply(p, cast(caster, target)).unwrap();
        let hits = events
            .iter()
            .find_map(|e| match e {
                BattleEvent::StrategyUsed { hits, strategy, .. } if strategy == skill => Some(hits),
                _ => None,
            })
            .unwrap();
        assert_eq!(hits.len(), count);
        for (preview, h) in forecast.iter().zip(hits) {
            assert_eq!(preview.unit, h.unit);
            assert_ne!(h.unit, friendly);
            assert!(
                h.success && h.morale <= -morale && h.damage > 0,
                "{officer} {h:?}"
            );
            if damage > 0 {
                let normal = before.forecast_attack(p, caster, h.unit).damage;
                assert_eq!(h.damage, normal * damage / 100);
                assert_eq!(preview.amount, h.damage);
            }
        }
        assert!(s.units[caster].acted);
        assert_eq!(s.signature_cooldown(caster), interval);
        let mut saved = reload(&s);
        assert_eq!(saved, s);
        saved.turn += interval - 1;
        saved.units[caster].acted = false;
        saved.phase = Side::Enemy;
        assert!(!saved
            .usable_strategies(p, caster)
            .contains(&skill.to_owned()));
        assert_eq!(
            saved.apply(p, cast(caster, target)),
            Err(ActionError::CoolingDown)
        );
        saved.turn += 1;
        assert!(saved
            .usable_strategies(p, caster)
            .contains(&skill.to_owned()));
        assert_eq!(saved.signature_cooldown(friendly), 0);
        saved.units[caster].side = Side::Ally;
        assert!(saved.signature(p, caster).is_none());
    }
}

#[test]
fn gate_reinforcement_rules_and_saves_are_independent_of_signatures() {
    let p = pack();
    for (id, n) in [("c0_s0_b5", 60), ("c0_s0_b7", 80)] {
        let s = start(id);
        assert!(s.is_pass_battle());
        assert_eq!(s.units.iter().filter(|u| u.side == Side::Enemy).count(), n);
        assert!(s.next_reserves().is_none());
        assert_eq!(
            s.units
                .iter()
                .filter(|u| s.signature(p, u.id).is_some())
                .count(),
            if n == 60 { 3 } else { 4 }
        );
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("signature_ready"));
        assert_eq!(s, reload(&s));
    }
}

#[test]
fn roster_has_one_signature_or_a_dedicated_hero_rule() {
    let p = pack();
    let mut skills = BTreeSet::new();
    for s in p.strategies.values() {
        if let Some(a) = &s.signature {
            assert!(p.officer(&a.officer).is_some());
            assert!(skills.insert(a.officer.as_str()), "{}", a.officer);
            assert!(a.interval >= 2);
        }
    }
    assert_eq!(skills.len(), 203);
    skills.extend(["liu_bei", "guan_yu", "zhang_fei", "hua_xiong"]);
    let named = p
        .officers
        .values()
        .filter(|o| o.name != "？？？")
        .map(|o| o.id.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(skills, named);
    // 旧版仅署名的剧本将领也要进入同一索引，含伏兵、分支和序章。
    for b in p.battles.values().filter(|b| b.id.starts_with('c')) {
        let state = start(&b.id);
        for u in &state.units {
            if let Some(o) = p
                .officers
                .values()
                .find(|o| o.name == u.name && named.contains(o.id.as_str()))
            {
                assert_eq!(
                    u.battle_officer(p),
                    Some(o.id.as_str()),
                    "{} {}",
                    b.id,
                    u.name
                );
                let has_field = p.strategies.values().any(|s| {
                    s.signature.as_ref().is_some_and(|a| {
                        a.officer == o.id && a.scope == hero_core::data::SignatureScope::Field
                    })
                });
                if has_field {
                    assert!(state.signature(p, u.id).is_some(), "{} {}", b.id, u.name);
                }
            }
        }
    }
}

#[test]
fn sorcerer_spells_survive_every_promotion_and_keep_their_weather_rules() {
    let p = pack();
    let legacy = "scorch whirlpool rockfall false_report harass nurse fire_dragon torrent landslide false_troops provoke cure hellfire tsunami mudflow disguise intimidate revive great_encourage great_aid great_scorch great_whirlpool great_rockfall great_cheer great_resupply great_fire_dragon great_torrent great_landslide great_inspire great_relief"
        .split_whitespace().collect::<Vec<_>>();
    assert_eq!(p.known_strategies("sorcerer", 50), legacy);
    for tier in ["sorcerer", "sorcerer_2", "sorcerer_3", "sorcerer_4"] {
        for level in 1..=50 {
            let known = p.known_strategies(tier, level);
            assert!(p
                .known_strategies("sorcerer", level)
                .iter()
                .all(|id| known.contains(id)));
        }
    }
    let mut s = start("c4_s2_b4");
    for key in ["sima_yi", "xun_yu"] {
        let id = s.find_unit(key).unwrap();
        assert_eq!(s.units[id].class, "sorcerer_4");
        let known = s.field_strategies(p, id);
        assert!(legacy.iter().all(|&id| known.iter().any(|v| v == id)));
        assert_eq!(known.len(), known.iter().collect::<BTreeSet<_>>().len());
        assert!(s.signature(p, id).is_some());
    }
    let id = s.find_unit("sima_yi").unwrap();
    let target = s.find_unit("liu_bei").unwrap();
    let from = Pos::new(7, 7);
    let aim = from.offset(1, 0);
    for u in &mut s.units {
        u.state = UnitState::Hidden;
    }
    for (i, at) in [(id, from), (target, aim)] {
        s.units[i].state = UnitState::Active;
        s.units[i].pos = at;
        s.map.set_terrain(at, "plain");
    }
    s.phase = Side::Enemy;
    s.weather = hero_core::battle::Weather::Rain;
    assert!(s.strategy_targets(p, id, "scorch", from).is_empty());
    s.weather = hero_core::battle::Weather::Clear;
    assert!(s.strategy_targets(p, id, "scorch", from).contains(&aim));
    let mp = s.units[id].mp;
    s.apply(
        p,
        Action::Strategy {
            unit: id,
            strategy: "scorch".into(),
            target: aim,
        },
    )
    .unwrap();
    assert_eq!(s.units[id].mp, mp - p.strategies["scorch"].mp);
    assert_eq!(s.signature_cooldown(id), 0);
}

#[test]
fn repeat_battles_and_chapters_add_techniques_without_farming_retries() {
    let p = pack();
    let mut c = CampaignState::new_game(p);
    let battle = "c1_s0_b13";
    c.battles_won.push(battle.into());
    let first = BattleState::new(p, battle, &c, 1).unwrap();
    let i = first.find_unit("feng_ji").unwrap();
    assert_eq!(first.mastery(p, i), 0);
    c.battles_won.extend(["c1_s0_b4".into(), "c1_s0_b4".into()]);
    let mut later = BattleState::new(p, battle, &c, 1).unwrap();
    assert_eq!(later.mastery(p, i), 1);
    assert_eq!(
        later.skill_title(p, i, later.signature(p, i).unwrap()),
        "离间书·二"
    );
    assert_eq!(
        later.field_strategies(p, i).len(),
        first.field_strategies(p, i).len() + 1
    );
    assert_eq!(later, reload(&later));
    let mut old = serde_json::to_value(&later).unwrap();
    for key in ["orders", "returning_officers", "front_rank"] {
        old.as_object_mut().unwrap().remove(key);
    }
    let legacy: BattleState = serde_json::from_value(old).unwrap();
    assert_eq!(legacy.mastery(p, i), 0);
    later.units[i].class = "sorcerer".into();
    // 巨鹿的逢纪随坡下中军出动，待命时不得施法。
    assert!(!later
        .usable_strategies(p, i)
        .contains(&"sow_doubt".to_string()));
    later.units[i].ai = AiMode::Aggressive;
    later.units[i].level = 50;
    let victim = later.find_unit("liu_bei").unwrap();
    for u in &mut later.units {
        u.state = UnitState::Hidden;
    }
    for (unit, at) in [(i, Pos::new(5, 5)), (victim, Pos::new(6, 5))] {
        later.units[unit].state = UnitState::Active;
        later.units[unit].pos = at;
        later.map.set_terrain(at, "plain");
    }
    let mut last = 0;
    for (rank, tier) in [(12, 1), (13, 2), (27, 3), (42, 4), (55, 4)] {
        later.front_rank = rank;
        assert_eq!(later.mastery(p, i), tier);
        assert_eq!(later.field_strategies(p, i).len(), 30 + tier);
        let hit = &later.forecast_strategy(p, i, "sow_doubt", Pos::new(6, 5))[0];
        if rank == 55 {
            assert_eq!(hit.amount, last);
        } else {
            assert!(hit.amount > last);
        }
        last = hit.amount;
    }
}

#[test]
fn field_entry_never_spends_items_or_promotes_players() {
    let p = pack();
    for level in [29, 30, 90, 120, 200] {
        let mut c = CampaignState::new_game(p);
        c.join(p, "zhuge_liang").unwrap();
        c.officer_mut("zhuge_liang").unwrap().level = level;
        c.add_item("tiger_bronze", 1);
        c.officer_mut("guan_yu").unwrap().level = 150;
        c.officer_mut("guan_yu").unwrap().class = "azure_dragon_wall".into();
        let s = BattleState::new(p, "c4_s2_b4", &c, 1).unwrap();
        assert_eq!(s.units[s.find_unit("zhuge_liang").unwrap()].class, "sorcerer");
        assert_eq!(s.inventory["tiger_bronze"], 1);
        assert_eq!(
            s.units[s.find_unit("guan_yu").unwrap()].class,
            "azure_dragon_wall"
        );
    }
}

#[test]
fn eight_trigrams_uses_real_allied_targets_and_ward_expires_after_the_next_turn() {
    let p = pack();
    let mut s = start("c4_s2_b4");
    let caster = s.find_unit("zhuge_liang").unwrap();
    let ally = s.find_unit("liu_bei").unwrap();
    let foe = s.find_unit("sima_yi").unwrap();
    for u in &mut s.units {
        u.state = UnitState::Hidden;
    }
    let aim = Pos::new(7, 7);
    for (id, pos) in [
        (caster, aim.offset(-2, 0)),
        (ally, aim),
        (foe, aim.offset(0, 1)),
    ] {
        let u = &mut s.units[id];
        u.pos = pos;
        u.state = UnitState::Active;
        u.max_hp = 9000;
        u.hp = 4000;
        u.morale = 100;
        s.map.set_terrain(pos, "plain");
    }
    s.phase = s.units[caster].side;
    let skill = s.signature(p, caster).unwrap();
    assert_eq!(skill.id, "art_zhuge_liang");
    let hits = s.forecast_strategy(p, caster, &skill.id, aim);
    assert_eq!(hits.len(), 1);
    assert!(hits[0].unit == ally && hits[0].amount < 0);
    let defense = s.defense_power(p, ally);
    s.apply(
        p,
        Action::Strategy {
            unit: caster,
            strategy: skill.id.clone(),
            target: aim,
        },
    )
    .unwrap();
    assert_eq!(s.units[foe].hp, 4000);
    assert!(s.units[ally].hp >= 4000 - hits[0].amount);
    assert_eq!(s.signature_cooldown(caster), 4);
    let mut saved = reload(&s);
    assert_eq!(saved.defense_power(p, ally), defense * 115 / 100);
    saved.turn += 1;
    assert_eq!(saved.defense_power(p, ally), defense * 115 / 100);
    saved.turn += 1;
    assert_eq!(saved.defense_power(p, ally), defense);
}

#[test]
fn namesakes_share_art_and_skills_but_never_share_story_tags_or_cooldowns() {
    let p = pack();
    for (battle, who, tag, stats) in [
        ("c2_s0_b16", "yu_jin", "person_170", [82, 35, 73]),
        ("c3_s0_b9", "gong_zhi", "person_232", [42, 60, 45]),
    ] {
        let mut s = start(battle);
        let one = s.find_unit(who).unwrap();
        let two = s.find_unit(tag).unwrap();
        assert_ne!(one, two);
        assert!(!s.units[two].matches(who));
        let other = &s.units[two];
        assert_eq!([other.strength, other.int, other.lead], stats);
        assert_eq!(
            s.signature(p, one).unwrap().id,
            s.signature(p, two).unwrap().id
        );
        s.signature_ready.insert(one, s.turn + 3);
        assert_eq!(s.signature_cooldown(two), 0);
    }
}
