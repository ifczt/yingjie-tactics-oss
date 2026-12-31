//! 使用正式战场、行动和结算接口，只布置单项试炼所需的局面。
use super::*;
use hero_core::{
    battle::{DefeatReason, Outcome, UnitState},
    career::{Line, Trial},
};

fn setup(line: Line, tier: u8) -> (CampaignState, BattleState, usize, Trial) {
    let mut c = start();
    let hero = line.officer();
    let classes = match line {
        Line::Liu => [
            "benevolent_guard",
            "benevolent_guard_elite",
            "benevolent_guard_sage",
        ],
        Line::Guan => ["azure_dragon", "azure_dragon_elite", "azure_dragon_storm"],
        Line::Zhang => ["serpent_guard", "serpent_guard_elite", "serpent_guard_iron"],
    };
    let index = usize::from(tier) - 1;
    c.set_class(pack(), hero, classes[index]).unwrap();
    c.officer_mut(hero).unwrap().level = hero_core::career::RANKS[index];
    let mut b = field(&c);
    let unit = b.find_unit(hero).unwrap();
    b.units[unit].pos = Pos::new(13, 5);
    (c, b, unit, line.trial(tier).unwrap())
}

fn foe(b: &BattleState) -> usize {
    b.units
        .iter()
        .find(|u| u.pos == Pos::new(13, 6) && u.side == Side::Enemy)
        .unwrap()
        .id
}

fn cast(b: &mut BattleState, unit: usize, skill: &str, target: usize) {
    b.apply(
        pack(),
        Action::Strategy {
            unit,
            strategy: skill.into(),
            target: b.units[target].pos,
        },
    )
    .unwrap();
}

fn settle(c: &CampaignState, b: &BattleState, trial: Trial) -> [i64; 3] {
    let mut b = b.clone();
    b.outcome = Some(Outcome::Victory);
    let mut c = c.clone();
    c.apply_battle_result(pack(), &b);
    trial.tasks.map(|item| item.progress(&c))
}

#[test]
fn zhang_uses_only_lethal_counters_and_must_finish_all_three_before_activation() {
    let (mut c, mut b, z, trial) = setup(Line::Zhang, 1);
    c.battles_won = vec!["one".into(), "two".into()];
    let e = foe(&b);
    b.units[e].hp = 1;
    for action in [
        Action::Attack { unit: z, target: e },
        Action::Strategy {
            unit: z,
            strategy: "pierce".into(),
            target: b.units[e].pos,
        },
    ] {
        let mut wrong = b.clone();
        wrong.apply(pack(), action).unwrap();
        assert_eq!(wrong.units[e].hp, 0);
        assert_eq!(settle(&c, &wrong, trial), [0, 0, 1]);
    }
    // 使用真实的敌方攻击和蛇矛反击，不把普攻、未击杀或同伴的战绩算进去。
    b.phase = Side::Enemy;
    for _ in 0..60 {
        b.units[e].acted = false;
        let events = b
            .apply(pack(), Action::Attack { unit: e, target: z })
            .unwrap();
        if events.iter().any(
            |v| matches!(v, BattleEvent::Strike {attacker, counter:true, ..} if *attacker == z),
        ) {
            break;
        }
    }
    assert_eq!(b.units[e].hp, 0);
    let mut b: BattleState = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
    c.merge_battle_flags(&b);
    assert_eq!(trial.completed(&c), 0);
    assert!(c.trial_updates(pack(), &b).is_empty());
    c.flags.insert(trial.tasks[0].key.into(), 99);
    b.units[z].max_hp = 1000;
    b.units[z].hp = 100;
    let mut lost = c.clone();
    b.outcome = Some(Outcome::Defeat(DefeatReason::TurnLimit));
    lost.apply_battle_result(pack(), &b);
    assert_eq!(trial.tasks.map(|t| t.progress(&lost)), [99, 0, 0]);
    assert_eq!(lost.item_count("tiger_bronze"), 0);
    b.outcome = Some(Outcome::Victory);
    let report = c
        .trial_updates(pack(), &b)
        .into_iter()
        .find(|v| v.line == Line::Zhang)
        .unwrap();
    assert_eq!(report.after, [100, 1, 1]);
    c.apply_battle_result(pack(), &b);
    let mut c: CampaignState = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    assert!(trial.ready(&c));
    assert_eq!(c.officer("zhang_fei").unwrap().class, "serpent_guard");
    assert!(c.trial_updates(pack(), &b).is_empty());
    c.apply_battle_result(pack(), &b);
    c.gold = 0;
    c.train(pack(), "zhang_fei", "serpent_guard_elite").unwrap();
    assert_eq!(c.item_count("tiger_bronze"), 1);
    assert_eq!(Line::Zhang.trial(2).unwrap().completed(&c), 0);
}

#[test]
fn survival_checks_exact_hp_before_victory_bonus_and_death_restarts_the_attempt() {
    let (mut c, mut b, z, t) = setup(Line::Zhang, 1);
    b.units[z].max_hp = 1000;
    for (hp, progress) in [(101, 0), (100, 1), (1, 1)] {
        b.units[z].hp = hp;
        assert_eq!(settle(&c, &b, t), [0, progress, 1]);
    }
    b.units[z].state = UnitState::Hidden;
    assert_eq!(settle(&c, &b, t), [0, 0, 0]);
    b.units[z].state = UnitState::Active;
    // 在发放任务奖励时升级，判定仍使用胜利瞬间的兵力。
    let mut bonus = b.clone();
    bonus.scripted_bonus = Some(pack().rules.exp_per_level);
    let hua = bonus.find_unit("hua_xiong").unwrap();
    bonus.units[hua].state = UnitState::Retreated;
    bonus.apply(pack(), Action::Wait { unit: z }).unwrap();
    assert_eq!(bonus.outcome, Some(Outcome::Victory));
    assert!(bonus.units[z].hp * 10 > bonus.units[z].max_hp);
    assert_eq!(settle(&c, &bonus, t), [0, 1, 1]);

    for item in t.tasks {
        c.flags.insert(item.key.into(), item.goal);
    }
    b.units[z].state = UnitState::Retreated;
    assert_eq!(settle(&c, &b, t), [100, 1, 1], "剧情离场不算阵亡");
    b.units[z].hp = 0;
    assert_eq!(settle(&c, &b, t), [0, 0, 0]);
    b.outcome = Some(Outcome::Defeat(DefeatReason::TurnLimit));
    c.apply_battle_result(pack(), &b);
    assert_eq!(t.tasks.map(|item| item.progress(&c)), [0, 0, 0]);
    assert!(c.train(pack(), "zhang_fei", "serpent_guard_elite").is_err());
    assert_eq!(settle(&c, &bonus, t), [0, 1, 1]);
}

#[test]
fn zhang_low_hp_kills_and_single_battle_requirements_are_distinct() {
    for tier in [2, 3] {
        let (c, mut b, z, t) = setup(Line::Zhang, tier);
        let e = foe(&b);
        b.units[e].hp = 1;
        b.units[z].max_hp = 1000;
        b.units[z].hp = 200;
        let mut normal = b.clone();
        normal
            .apply(pack(), Action::Attack { unit: z, target: e })
            .unwrap();
        let mut above = b.clone();
        above.units[z].hp += 1;
        cast(&mut above, z, "pierce", e);
        cast(&mut b, z, "pierce", e);
        if tier == 2 {
            assert_eq!(t.tasks.map(|task| task.goal), [60, 5, 16]);
            assert_eq!(settle(&c, &normal, t), [0, 0, 1]);
            assert_eq!(settle(&c, &b, t), [1, 0, 0]);
            b.flags.insert("battle_career_counter".into(), 6);
            b.flags.insert("battle_career_pierce".into(), 2);
            assert_eq!(settle(&c, &b, t), [2, 0, 0]);
            b.flags.insert("battle_career_pierce".into(), 3);
            assert_eq!(settle(&c, &b, t), [3, 1, 0]);
            b.flags.insert("battle_career_counter".into(), 5);
            assert_eq!(settle(&c, &b, t), [3, 0, 0]);
        } else {
            assert_eq!(t.tasks.map(|task| task.goal), [150, 24, 3]);
            assert_eq!(settle(&c, &above, t), [0, 0, 0]);
            assert_eq!(settle(&c, &normal, t), [0, 0, 0]);
            assert_eq!(settle(&c, &b, t), [0, 1, 0]);
        }
    }
}

#[test]
fn zhang_must_counter_three_in_one_turn_and_finish_the_battle_at_low_hp() {
    let (c, mut b, z, t) = setup(Line::Zhang, 3);
    b.phase = Side::Enemy;
    b.units[z].equip.weapon = Some("serpent_spear_forge2".into());
    b.flags.insert("battle_career_zhang_kills".into(), 12);
    let attackers: Vec<_> = b
        .units
        .iter()
        .filter(|u| u.side == Side::Enemy && u.class == "gate_picket")
        .take(3)
        .map(|u| u.id)
        .collect();
    let attack = |b: &mut BattleState, i: usize| {
        let unit = attackers[i];
        b.units[unit].pos = [Pos::new(12, 5), Pos::new(13, 4), Pos::new(14, 5)][i];
        b.units[unit].hp = 1;
        b.apply(pack(), Action::Attack { unit, target: z }).unwrap();
        assert_eq!(b.units[unit].hp, 0);
    };
    attack(&mut b, 0);
    attack(&mut b, 1);
    let mut b: BattleState = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
    let mut split = b.clone();
    split.turn += 1;
    attack(&mut split, 2);
    split.units[z].hp = 1;
    assert_eq!(settle(&c, &split, t), [3, 0, 0]);

    attack(&mut b, 2);
    b.turn += 1;
    b.units[z].max_hp = 1000;
    b.units[z].hp = 101;
    assert_eq!(settle(&c, &b, t), [3, 0, 0]);
    b.units[z].hp = 100;
    assert_eq!(settle(&c, &b, t), [3, 0, 1]);
    b.flags.insert("battle_career_zhang_kills".into(), 14);
    assert_eq!(settle(&c, &b, t), [3, 0, 0]);
}

#[test]
fn guan_distinguishes_sweeps_named_kills_and_surviving_victories() {
    for tier in 1..=3 {
        let (c, mut b, g, t) = setup(Line::Guan, tier);
        let e = foe(&b);
        let mut targets = b.sweep_targets(g, e);
        targets.push(e);
        assert!(targets.len() >= 3);
        for id in &targets {
            b.units[*id].hp = 1;
        }
        let cross = targets
            .iter()
            .filter(|&&id| b.units[id].pos.manhattan(b.units[e].pos) <= 1)
            .count() as i64;
        let mut cut = b.clone();
        cast(&mut cut, g, "crescent", e);
        let mut named = b.clone();
        named.units[e].name = "于禁".into();
        cast(&mut named, g, "crescent", e);
        b.apply(pack(), Action::Attack { unit: g, target: e })
            .unwrap();
        match tier {
            1 => {
                assert_eq!(t.tasks.map(|task| task.goal), [100, 15, 5]);
                assert_eq!(settle(&c, &cut, t), [cross, 0, 0]);
                b.units[g].max_hp = 1000;
                b.units[g].hp = 800;
                b.flags.insert("battle_career_guan_kills".into(), 9);
                assert_eq!(settle(&c, &b, t), [0, 1, 0]);
                b.flags.insert("battle_career_guan_kills".into(), 10);
                assert_eq!(settle(&c, &b, t), [0, 1, 1]);
                b.units[g].hp = 799;
                assert_eq!(settle(&c, &b, t), [0, 1, 0]);
            }
            2 => {
                assert_eq!(t.tasks.map(|task| task.goal), [120, 15, 5]);
                assert_eq!(settle(&c, &cut, t), [0, 0, 0]);
                assert_eq!(settle(&c, &named, t), [0, 1, 0]);
                assert_eq!(settle(&c, &b, t), [targets.len() as i64, 0, 0]);
                b.flags.insert("battle_career_crescent".into(), 3);
                assert_eq!(settle(&c, &b, t)[2], 0);
            }
            _ => {
                assert_eq!(t.tasks.map(|task| task.goal), [150, 24, 3]);
                assert_eq!(settle(&c, &named, t), [cross, 0, 0]);
                assert_eq!(settle(&c, &b, t), [0, 1, 0]);
                b.flags.insert("battle_career_guan_kills".into(), 20);
                assert_eq!(settle(&c, &b, t), [0, 1, 0]);
            }
        }
    }
}

#[test]
fn guan_follow_up_requires_a_sweep_on_the_actual_extra_action() {
    for tier in [2, 3] {
        let (c, mut b, g, t) = setup(Line::Guan, tier);
        b.units[g].pos = Pos::new(13, 2);
        // 每次摆出一名单骑供断岳击杀，另一侧留两队或三队给再动普攻。
        let enemies: Vec<_> = b
            .units
            .iter()
            .filter(|u| u.side == Side::Enemy && u.officer.is_none())
            .take(9)
            .map(|u| u.id)
            .collect();
        let place = |b: &mut BattleState, group: &[usize]| {
            for (&id, (x, y)) in group.iter().zip([(13, 1), (14, 2), (15, 2), (15, 3)]) {
                b.units[id].pos = Pos::new(x, y);
                b.units[id].hp = 1;
            }
        };
        let attack = |b: &mut BattleState, target| {
            b.apply(pack(), Action::Attack { unit: g, target }).unwrap();
        };
        place(&mut b, &enemies[..3]);
        if tier == 3 {
            let mut pair = b.clone();
            pair.flags.insert("battle_career_guan_kills".into(), 17);
            pair.units[enemies[0]].name = "于禁".into();
            cast(&mut pair, g, "crescent", enemies[0]);
            attack(&mut pair, enemies[1]);
            assert_eq!(settle(&c, &pair, t), [1, 0, 0]);
            place(&mut b, &enemies[..4]);
            b.flags.insert("battle_career_guan_kills".into(), 16);
        }
        let mut ordinary = b.clone();
        cast(&mut ordinary, g, "crescent", enemies[0]);
        attack(&mut ordinary, enemies[1]);
        assert_eq!(settle(&c, &ordinary, t)[2], 0);

        b.units[enemies[0]].name = "于禁".into();
        cast(&mut b, g, "crescent", enemies[0]);
        let mut b: BattleState = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
        let mut late = b.clone();
        late.turn += 1;
        attack(&mut late, enemies[1]);
        assert_eq!(settle(&c, &late, t)[2], 0);
        attack(&mut b, enemies[1]);
        if tier == 2 {
            assert_eq!(settle(&c, &b, t), [2, 1, 0]);
            for group in enemies[3..].chunks_exact(3) {
                assert_eq!(settle(&c, &b, t)[2], 0);
                for field in [&mut b, &mut late] {
                    field.turn += 1;
                    field.units[g].acted = false;
                    place(field, group);
                    cast(field, g, "crescent", group[0]);
                    attack(field, group[1]);
                }
            }
            assert_eq!(settle(&c, &late, t), [6, 1, 0]);
            assert_eq!(settle(&c, &b, t), [6, 1, 1]);
        } else {
            assert_eq!(settle(&c, &b, t), [1, 1, 1]);
            b.flags.insert("battle_career_guan_kills".into(), 19);
            assert_eq!(settle(&c, &b, t)[2], 0);
        }
    }
}

#[test]
fn liu_counts_only_real_healing_and_checks_pre_heal_hp_and_casualties() {
    for tier in 1..=3 {
        let (c, mut b, l, t) = setup(Line::Liu, tier);
        let z = b.find_unit("zhang_fei").unwrap();
        b.units[l].hp -= 100;
        let mut self_heal = b.clone();
        cast(&mut self_heal, l, "kind_heal", l);
        assert_eq!(settle(&c, &self_heal, t), [0, 0, 0]);
        let mut friends = Vec::new();
        for pos in [
            Pos::new(12, 5),
            Pos::new(14, 5),
            Pos::new(13, 4),
            Pos::new(13, 3),
            Pos::new(12, 4),
        ] {
            let mut friend = b.units[z].clone();
            friend.id = b.units.len();
            friend.officer = None;
            friend.pos = pos;
            friend.max_hp = 1000;
            friend.hp = 250;
            friends.push(friend.id);
            b.units.push(friend);
        }
        let mut rally = b.clone();
        rally.units[friends[4]].hp = 1000;
        cast(&mut rally, l, "rally_army", l);
        let mut above = b.clone();
        above.units[friends[0]].hp += 1;
        cast(&mut above, l, "kind_heal", friends[0]);
        cast(&mut b, l, "kind_heal", friends[0]);
        let heal_again = |field: &mut BattleState, who: usize, hp| {
            field.turn += 1;
            field.units[l].acted = false;
            field.units[who].hp = hp;
            cast(field, l, "kind_heal", who);
        };
        match tier {
            1 => {
                assert_eq!(t.tasks.map(|task| task.goal), [100, 12, 5]);
                assert_eq!(settle(&c, &b, t), [1, 0, 0]);
                assert_eq!(settle(&c, &rally, t), [0, 1, 0]);
                heal_again(&mut b, friends[0], 500);
                assert_eq!(settle(&c, &b, t), [2, 0, 0]);
                heal_again(&mut b, friends[1], 501);
                assert_eq!(settle(&c, &b, t), [3, 0, 0]);
                heal_again(&mut b, friends[1], 500);
                assert_eq!(settle(&c, &b, t), [4, 0, 1]);
            }
            2 => {
                assert_eq!(t.tasks.map(|task| task.goal), [150, 20, 5]);
                assert_eq!(settle(&c, &b, t), [0, 1, 0]);
                assert_eq!(settle(&c, &above, t), [0, 0, 0]);
                assert_eq!(settle(&c, &rally, t), [4, 0, 0]);
                rally.flags.insert("battle_career_rally".into(), 12);
                heal_again(&mut rally, friends[0], 250);
                heal_again(&mut rally, friends[0], 250);
                assert_eq!(settle(&c, &rally, t), [12, 2, 0]);
                heal_again(&mut rally, friends[1], 250);
                assert_eq!(settle(&c, &rally, t), [12, 3, 1]);
                rally.flags.insert("battle_career_rally".into(), 11);
                assert_eq!(settle(&c, &rally, t)[2], 0);
                continue;
            }
            _ => {
                assert_eq!(t.tasks.map(|task| task.goal), [240, 24, 3]);
                assert_eq!(settle(&c, &b, t), [1, 0, 0]);
                assert_eq!(settle(&c, &rally, t), [4, 1, 0]);
                for &id in &friends[..3] {
                    heal_again(&mut rally, id, 250);
                }
                assert_eq!(settle(&c, &rally, t), [7, 1, 0], "一次鼓舞只救了四队");
                heal_again(&mut b, friends[1], 250);
                b = serde_json::from_slice(&serde_json::to_vec(&b).unwrap()).unwrap();
                heal_again(&mut b, friends[2], 251);
                for &id in &friends {
                    b.units[id].hp = 500;
                }
                b.turn += 1;
                b.units[l].acted = false;
                cast(&mut b, l, "rally_army", l);
                assert_eq!(settle(&c, &b, t), [8, 1, 0]);
                heal_again(&mut b, friends[2], 250);
                assert_eq!(settle(&c, &b, t), [9, 1, 1]);
            }
        }
        b.units[z].hp = 0;
        b.units[z].state = UnitState::Retreated;
        assert_eq!(settle(&c, &b, t)[2], 0);
    }
}
