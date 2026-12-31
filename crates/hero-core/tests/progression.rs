#![cfg(feature = "local-campaign")]

//! 以 dev/prepare.py 准备的实际中文主线为准，使用正式战斗、存档序列化和经营接口。
use hero_core::{
    battle::{Action, BattleEvent, BattleState},
    battledef::Side,
    campaign::CampaignState,
    data::ItemKind,
    gear,
    geom::Pos,
    pack::{DirSource, Pack},
};
use std::sync::OnceLock;

fn pack() -> &'static Pack {
    static MAIN: OnceLock<Pack> = OnceLock::new();
    MAIN.get_or_init(|| {
        Pack::load(&DirSource {
            root: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base"),
        })
        .expect("请先运行 ./dev.sh prepare")
    })
}
fn start() -> CampaignState {
    let mut c = CampaignState::new_game(pack());
    for (officer, item) in [
        ("guan_yu", "green_dragon_blade"),
        ("zhang_fei", "serpent_spear"),
        ("liu_bei", "twin_swords"),
    ] {
        assert_eq!(weapon(&c, officer), Some(item));
        assert_eq!(c.item_count(item), 0);
    }
    for item in ["camp_coat", "camp_charm"] {
        c.add_item(item, 1)
    }
    c
}
fn ready(c: &mut CampaignState) {
    c.flags.insert(gear::SOUL.into(), 10);
    c.flags.insert(gear::IRON.into(), 100);
    c.flags.insert(gear::STEEL.into(), 100);
    c.battles_won = (1..=14).map(|n| format!("test_{n}")).collect();
}
fn smith(name: &str) -> gear::Smithy {
    let w = pack().world.as_deref().unwrap();
    w.chapter
        .iter()
        .flat_map(|a| &a.city)
        .filter(|a| a.name == name)
        .find_map(|a| {
            assert!(gear::Smithy::visit(a, "town 0").is_none());
            a.doors
                .iter()
                .find_map(|d| gear::Smithy::visit(a, &format!("room {}", d.room)))
        })
        .unwrap()
}
fn forge(c: &mut CampaignState, id: &str, key: &str) -> Result<(), String> {
    let order = gear::upgrade(pack(), c, id, key).ok_or("没有穿戴")?;
    smith("成都").complete(pack(), c, &order)
}
fn field(c: &CampaignState) -> BattleState {
    let mut b = BattleState::new(pack(), "c0_s0_b5", c, 43).unwrap();
    b.begin(pack());
    b
}
fn weapon<'a>(c: &'a CampaignState, u: &str) -> Option<&'a str> {
    c.officer(u).unwrap().equip.weapon.as_deref()
}

#[test]
fn gear_is_a_single_inventory_object_after_swap_and_save() {
    let p = pack();
    let mut c = start();
    let g = "guan_yu";
    assert_eq!(gear::splash(weapon(&c, g)), 45);
    assert_eq!(gear::counter(weapon(&c, "zhang_fei")), Some(75));
    assert_eq!(gear::support(weapon(&c, "liu_bei")), Some(0));
    assert!(forge(&mut c, g, "green_dragon_blade").is_err());
    c.gold = 5000;
    ready(&mut c);
    for (i, (lv, cost)) in gear::STEPS.into_iter().enumerate() {
        let id = weapon(&c, g).unwrap().to_owned();
        let gold = c.gold;
        if lv > 1 {
            c.officer_mut(g).unwrap().level = lv - 1;
            assert!(forge(&mut c, g, &id).is_err());
            assert_eq!(gold, c.gold);
        }
        c.officer_mut(g).unwrap().level = lv;
        forge(&mut c, g, &id).unwrap();
        assert_eq!(c.gold, gold - cost);
        assert!(forge(&mut c, g, &id).is_err());
        assert_eq!(gear::splash(weapon(&c, g)), [65, 85, 105, 130][i]);
    }
    let id = weapon(&c, g).unwrap().to_owned();
    assert!(forge(&mut c, g, &id).is_err());
    c.unequip(g, ItemKind::Weapon).unwrap();
    assert_eq!(c.item_count(&id), 1);
    assert_eq!(gear::splash(weapon(&c, g)), 0);
    c.equip(p, "liu_bei", &id).unwrap();
    let c: CampaignState = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    assert!(gear::trial(&c, "guan_yu").is_none());
    assert_eq!(gear::splash(weapon(&c, "liu_bei")), 130);
    assert_eq!(c.item_count("twin_swords"), 1);
    assert_eq!(c.item_count(&id), 0);
    assert_eq!(c.item_count("green_dragon_blade"), 0);
    assert_eq!(weapon(&c, g), None);
}
#[test]
fn armor_and_accessories_are_independent_and_keep_upgrades() {
    let p = pack();
    let mut c = start();
    c.gold = 800;
    ready(&mut c);
    for id in ["liu_bei", "zhang_fei"] {
        c.officer_mut(id).unwrap().level = 10;
    }
    let z = "zhang_fei";
    let b = field(&c);
    let u = b.find_unit(z).unwrap();
    c.equip(p, z, "camp_coat").unwrap();
    forge(&mut c, z, "camp_coat").unwrap();
    c.equip(p, z, "camp_charm").unwrap();
    forge(&mut c, z, "camp_charm").unwrap();
    let better = field(&c);
    assert!(better.defense_power(p, u) > b.defense_power(p, u));
    assert_eq!(
        better.units[u].equip.accessory.as_deref(),
        Some("camp_charm_forge1")
    );
    assert_eq!(c.gold, 100);
    c.unequip(z, ItemKind::Armor).unwrap();
    assert_eq!(c.item_count("camp_coat_forge1"), 1);
    assert_eq!(gear::counter(weapon(&c, z)), Some(75));
}
#[test]
fn three_promotions_level_cap_and_equal_tier_respec() {
    let p = pack();
    for id in ["guan_yu", "liu_bei", "zhang_fei"] {
        for branch in [0, 1] {
            let mut c = start();
            c.gold = 5000;
            ready(&mut c);
            let mut count = 0;
            for lv in [30, 90, 120] {
                let options = c.courses(p, id);
                let e = &options[if lv == 90 { branch } else { 0 }];
                let target = e.target.clone();
                c.officer_mut(id).unwrap().level = lv - 1;
                assert!(c.train(p, id, &target).is_err());
                assert_eq!(e.level, lv);
                let old = c.officer(id).unwrap().class.clone();
                c.add_levels(p, id, 1).unwrap();
                let hero_core::career::Requirement::Trial(trial) = e.need else {
                    panic!("missing trial")
                };
                for item in trial.tasks {
                    c.flags.insert(item.key.into(), item.goal);
                }
                for item in trial.tasks {
                    c.flags.insert(item.key.into(), item.goal - 1);
                    assert_eq!(trial.completed(&c), 2);
                    assert!(c.train(p, id, &target).is_err());
                    c.flags.insert(item.key.into(), item.goal);
                }
                c.officer_mut(id).unwrap().level -= 1;
                assert!(c.train(p, id, &target).is_err());
                c.officer_mut(id).unwrap().level += 1;
                c.train(p, id, &target).unwrap();
                count += 1;
                assert_eq!(p.class(&target).unwrap().tier, count + 1);
                assert!(p.known_strategies(&target, lv).len() > p.known_strategies(&old, lv).len());
            }
            c.add_levels(p, id, 1000).unwrap();
            assert_eq!(c.officer(id).unwrap().level, 200);
            let options = c.courses(p, id);
            assert_eq!(options.len(), 1);
            let route = &options[0];
            assert_eq!(route.action, "切换专精");
            c.train(p, id, &route.target).unwrap();
            assert_eq!(p.class(&route.target).unwrap().tier, 4);
            assert_eq!(c.officer(id).unwrap().level, 200);
            assert_eq!(c.gold, 5000);
        }
    }
}
#[test]
fn only_requested_allies_join_and_boss_has_own_stats() {
    let p = pack();
    for (a, b, suffix) in [(0, 0, ""), (1, 0, "_f0"), (0, 1, "_f1"), (1, 1, "_f0_f1")] {
        let mut c = start();
        assert_eq!(c.flag("orig_f0") + c.flag("orig_f1"), 0);
        if a == 1 {
            c.flags.insert("orig_f0".into(), 1);
        }
        if b == 1 {
            c.flags.insert("orig_f1".into(), 1);
        }
        let key = format!("c0_s0_b5{suffix}");
        assert_eq!(c.jump(p, "c0_s0_b5_which").unwrap(), format!("{key}_camp"));
        let s = BattleState::new(p, &key, &c, 5).unwrap();
        assert_eq!(
            s.units.iter().filter(|u| u.side == Side::Ally).count(),
            a + b
        );
        assert_eq!(s.find_unit("tao_qian").is_some(), b > 0);
        assert_eq!(s.find_unit("gongsun_zan").is_some(), a > 0);
        assert_eq!(s.units.iter().filter(|u| u.side == Side::Enemy).count(), 60);
        let hua = &s.units[s.find_unit("hua_xiong").unwrap()];
        assert_eq!(hua.class, "pass_warlord");
        assert_eq!(hua.level, 12);
        assert_eq!(hua.max_hp, 1898);
    }
}
#[test]
fn ordinary_sweep_and_active_crescent_are_distinct() {
    let p = pack();
    let mut s = field(&start());
    let g = s.find_unit("guan_yu").unwrap();
    let e = s
        .units
        .iter()
        .find(|u| u.side == Side::Enemy && u.pos == Pos::new(13, 6))
        .unwrap()
        .id;
    s.units[g].pos = Pos::new(13, 5);
    let target = s.units[e].pos;
    let others = s.sweep_targets(g, e);
    assert!(!others.is_empty());
    let mut naked = s.clone();
    naked.units[g].equip.weapon = None;
    assert!(naked.sweep_targets(g, e).is_empty());
    let mp = s.units[g].mp;
    let ev = s.apply(p, Action::Attack { unit: g, target: e }).unwrap();
    assert_eq!(s.units[g].mp, mp);
    for u in &others {
        let base = field_damage(g, *u, p);
        assert!(ev.iter().any(|v|matches!(v,BattleEvent::Strike{defender,damage,counter:false,..} if defender==u&&*damage==(base*45/100).max(1))));
    }
    let expected = 1 + others
        .iter()
        .filter(|&&id| naked.units[id].pos.manhattan(target) == 1)
        .count();
    let cast = naked
        .apply(
            p,
            Action::Strategy {
                unit: g,
                strategy: "crescent".into(),
                target,
            },
        )
        .unwrap();
    let refill: i32 = cast
        .iter()
        .filter_map(|e| match e {
            BattleEvent::LevelUp { unit, mp_gain, .. } if *unit == g => Some(*mp_gain),
            _ => None,
        })
        .sum();
    assert_eq!(naked.units[g].mp, mp - 8 + refill);
    assert!(cast.iter().any(
        |v| matches!(v,BattleEvent::StrategyUsed{hits,..} if hits.len()==expected && hits[0].unit==e)
    ));
    fn field_damage(g: usize, u: usize, p: &Pack) -> i32 {
        let mut s = field(&start());
        s.units[g].pos = Pos::new(13, 5);
        s.forecast_attack(p, g, u).damage
    }
}
#[test]
fn counter_follows_spear_and_healing_follows_swords() {
    let p = pack();
    let mut c = start();
    c.gold = 800;
    ready(&mut c);
    for id in ["liu_bei", "zhang_fei"] {
        c.officer_mut(id).unwrap().level = 10;
    }
    let mut s = field(&c);
    let z = s.find_unit("zhang_fei").unwrap();
    let l = s.find_unit("liu_bei").unwrap();
    let e = s.units.iter().find(|u| u.side == Side::Enemy).unwrap().id;
    let pos = s.units[z].pos;
    s.units[e].pos = pos.offset(0, -1);
    assert_eq!(s.forecast_attack(p, e, z).counter.unwrap().chance, 25);
    s.units[z].equip.weapon = None;
    assert_eq!(s.forecast_attack(p, e, z).counter, None);
    let heal = |s: &BattleState| {
        -s.forecast_strategy(p, l, "kind_heal", s.units[l].pos)
            .iter()
            .find(|h| h.unit == l)
            .unwrap()
            .amount
    };
    s.units[l].hp = 1;
    let base = heal(&s);
    s.units[l].equip.weapon = None;
    assert!(heal(&s) < base);
    forge(&mut c, "liu_bei", "twin_swords").unwrap();
    forge(&mut c, "zhang_fei", "serpent_spear").unwrap();
    let mut s = field(&c);
    s.units[l].hp = 1;
    s.units[e].pos = pos.offset(0, -1);
    assert!(heal(&s) > base);
    assert_eq!(s.forecast_attack(p, e, z).counter.unwrap().chance, 40);
}

#[test]
fn manuals_hold_rank_and_respect_gates() {
    let p = pack();
    let mut c = start();
    let id = p
        .officers
        .values()
        .find(|u| !u.fixed_class && u.class == "short_infantry")
        .unwrap()
        .id
        .clone();
    c.join(p, &id).unwrap();
    c.add_item("archery_guide", 1);
    c.officer_mut(&id).unwrap().level = 29;
    assert!(c.use_item(p, &id, "archery_guide").is_err());
    assert_eq!(c.item_count("archery_guide"), 1);
    c.gold = 2000;
    c.add_levels(p, &id, 1).unwrap();
    assert!(c.train(p, &id, "long_infantry").is_err());
    c.add_item("long_spear", 1);
    c.train(p, &id, "long_infantry").unwrap();
    assert_eq!(c.item_count("long_spear"), 0);
    c.use_item(p, &id, "archery_guide").unwrap();
    assert_eq!(c.officer(&id).unwrap().class, "crossbow");
    c.add_levels(p, &id, 60).unwrap();
    c.add_item("tiger_silver", 1);
    c.train(p, &id, "catapult").unwrap();
    c.add_levels(p, &id, 30).unwrap();
    c.add_item("tiger_gold", 1);
    c.train(p, &id, "catapult_master").unwrap();
    assert_eq!(c.gold, 2000);
    assert_eq!(c.item_count("tiger_silver") + c.item_count("tiger_gold"), 0);
}

#[test]
fn only_signature_weapons_and_limited_starting_budget() {
    let p = pack();
    let mut c = CampaignState::new_game(p);
    let stock = gear::stock(p);
    assert_eq!(stock.iter().filter(|i| i.starts_with("camp_")).count(), 6);
    for key in hero_core::career::TIGERS {
        assert!(stock.iter().any(|i| i == key));
    }
    for id in ["liu_bei", "guan_yu", "zhang_fei"] {
        let eq = &c.officer(id).unwrap().equip;
        assert!(eq.weapon.is_some() && eq.armor.is_none() && eq.accessory.is_none());
        assert!(gear::trial(&c, id).is_none());
    }
    c.gold = 500;
    c.buy(p, "camp_ring_blade").unwrap();
    assert_eq!(c.gold, 80);
    assert!(c.buy(p, "camp_charm").is_err());
    c.gold = 10000;
    assert!(c.buy(p, "camp_courser").is_err());
    assert!(c.buy(p, "camp_ring_blade_forge1").is_err());
    assert!(c.buy(p, "twin_swords").is_err());
    ready(&mut c);
    c.buy(p, "camp_courser").unwrap();
}
#[test]
fn trials_and_city_limits_are_atomic() {
    let p = pack();
    let mut c = CampaignState::new_game(p);
    ready(&mut c);
    c.gold = 9000;
    let id = "liu_bei";
    let shop = smith("平原");
    assert_eq!(
        [
            shop.cap,
            smith("北平").cap,
            smith("徐州").cap,
            smith("成都").cap
        ],
        [1, 2, 3, 4]
    );
    // 兼容尚未获得名器的剧本，中文主线新档已经佩戴双剑。
    assert!(gear::trial(&c, id).is_none());
    c.officer_mut(id).unwrap().equip.weapon = None;
    let o = gear::trial(&c, id).unwrap();
    c.officer_mut(id).unwrap().level = 120;
    assert!(shop.complete(p, &mut c, &o).is_err());
    c.flags.insert("trial_liu_bei".into(), 6);
    c.flags.insert(gear::IRON.into(), 3);
    let before = c.clone();
    assert!(shop.complete(p, &mut c, &o).is_err());
    assert_eq!(before, c);
    ready(&mut c);
    shop.complete(p, &mut c, &o).unwrap();
    assert_eq!(c.gold, 8520);
    assert!(shop.complete(p, &mut c, &o).is_err());
    let next = gear::upgrade(p, &c, id, &o.target).unwrap();
    shop.complete(p, &mut c, &next).unwrap();
    let high = gear::upgrade(p, &c, id, &next.target).unwrap();
    let before = c.clone();
    assert!(shop.complete(p, &mut c, &high).is_err());
    assert!(shop.complete(p, &mut c, &next).is_err());
    assert_eq!(before, c);
    smith("北平").complete(p, &mut c, &high).unwrap();
    assert_eq!(c.gold, 7520);
    assert_eq!(c.flag(gear::STEEL), 99);
    assert_eq!(c.flag(gear::IRON), 85);
}
#[test]
fn first_victory_alone_settles_pending_trials() {
    use hero_core::battle::{DefeatReason, Outcome};
    let p = pack();
    let mut c = CampaignState::new_game(p);
    let mut s = field(&c);
    let g = s.find_unit("guan_yu").unwrap();
    s.units[g].pos = Pos::new(13, 5);
    s.apply(
        p,
        Action::Strategy {
            unit: g,
            strategy: "crescent".into(),
            target: Pos::new(13, 6),
        },
    )
    .unwrap();
    assert_eq!(s.flag("battle_smith_guan_yu"), 1);
    c.merge_battle_flags(&s);
    assert_eq!(c.flag("battle_smith_guan_yu"), 0);
    s.outcome = Some(Outcome::Defeat(DefeatReason::TurnLimit));
    c.apply_battle_result(p, &s);
    assert_eq!((c.flag(gear::IRON), c.flag("trial_guan_yu")), (0, 0));
    let mut s: BattleState = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    s.outcome = Some(Outcome::Victory);
    for _ in 0..2 {
        c.apply_battle_result(p, &s);
        assert_eq!((c.flag(gear::IRON), c.flag("trial_guan_yu")), (3, 1));
        assert_eq!(c.flag(gear::STEEL), 1);
    }
}

#[test]
fn transferred_swords_grant_only_one_aura_inside_the_correct_radius() {
    let p = pack();
    let mut c = start();
    c.gold = 5000;
    ready(&mut c);
    let mut w = "twin_swords".to_string();
    c.officer_mut("liu_bei").unwrap().level = 120;
    for _ in 0..4 {
        forge(&mut c, "liu_bei", &w).unwrap();
        w = weapon(&c, "liu_bei").unwrap().to_owned();
    }
    c.unequip("liu_bei", ItemKind::Weapon).unwrap();
    c.equip(p, "zhang_fei", &w).unwrap();
    let mut plain = c.clone();
    plain.unequip("zhang_fei", ItemKind::Weapon).unwrap();
    let check = |army: &CampaignState, distance: i32| {
        let mut s = BattleState::new(p, "c0_s0_b5", army, 123).unwrap();
        let g = s.find_unit("guan_yu").unwrap();
        let z = s.find_unit("zhang_fei").unwrap();
        s.units[z].pos = Pos::new(20, 9);
        s.units[g].pos = Pos::new(20, 9 + distance);
        s.units[g].hp = 10;
        s.units[g].morale = 40;
        s.units[z].mp = 0;
        s.begin(p);
        (
            s.units[g].hp,
            s.units[g].morale,
            s.units[z].mp,
            s.units[g].max_hp,
        )
    };
    let (base, m, mp, hp) = check(&plain, 2);
    assert_eq!(check(&c, 2), (base + hp * 18 / 100, m + 24, mp + 6, hp));
    let far = check(&plain, 3);
    assert_eq!(check(&c, 3).0, far.0);
    assert_eq!(check(&c, 3).1, far.1);
}

#[test]
fn first_wins_never_substitute_for_souls() {
    let p = pack();
    let mut c = CampaignState::new_game(p);
    ready(&mut c);
    c.gold = 9000;
    c.officer_mut("liu_bei").unwrap().level = 120;
    c.flags.remove(gear::SOUL);
    let order = gear::upgrade(p, &c, "liu_bei", "twin_swords").unwrap();
    let before = c.clone();
    let shop = smith("平原");
    let reason = shop.complete(p, &mut c, &order).unwrap_err();
    assert!(reason.contains("魂魄"));
    assert_eq!(before, c);
    c.battles_won.clear();
    c.flags.insert(gear::SOUL.into(), 1);
    shop.complete(p, &mut c, &order).unwrap();
    assert_eq!(c.flag(gear::SOUL), 0);
    let after = c.clone();
    assert!(shop.complete(p, &mut c, &order).is_err());
    assert_eq!(after, c);
}

// 在空地排出完整十字和一个斜角敌军，隔离原关卡的站位变化。
fn sundering_field() -> (BattleState, usize, Pos, Vec<usize>) {
    let mut s = field(&start());
    let g = s.find_unit("guan_yu").unwrap();
    let centre = s
        .map
        .positions()
        .find(|&p| {
            p.x >= 3
                && p.y >= 3
                && s.map.in_bounds(p.offset(2, 2))
                && s.units
                    .iter()
                    .all(|u| !u.is_active() || u.pos.chebyshev(p) > 2)
        })
        .unwrap();
    s.units[g].pos = centre.offset(0, -2);
    let foes: Vec<_> = s
        .units
        .iter()
        .filter(|u| u.is_active() && u.side == Side::Enemy && u.officer.is_none())
        .take(6)
        .map(|u| u.id)
        .collect();
    assert_eq!(foes.len(), 6);
    for (&id, pos) in foes.iter().zip(
        std::iter::once(centre)
            .chain(centre.neighbors4())
            .chain([centre.offset(1, -1)]),
    ) {
        s.units[id].pos = pos;
        s.units[id].hp = 10000;
        s.units[id].max_hp = 10000;
        s.units[id].morale = 100;
    }
    (s, g, centre, foes)
}

#[test]
fn sundering_hits_the_cross_once_and_spares_allies_and_diagonals() {
    let p = pack();
    let (mut s, g, target, foes) = sundering_field();
    for (id, name) in [(foes[0], "司马懿"), (foes[1], "贾诩")] {
        s.units[id].name = name.into();
        s.units[id].hp = 1;
    }
    let mut friendly = s.clone();
    friendly.units[foes[2]].side = Side::Ally;
    assert!(friendly
        .forecast_strategy(p, g, "crescent", friendly.units[foes[2]].pos)
        .is_empty());
    let preview = friendly.forecast_strategy(p, g, "crescent", target);
    assert_eq!(preview.len(), 4);
    assert!(preview.iter().all(|hit| hit.unit != foes[2]));
    let action = Action::Strategy {
        unit: g,
        strategy: "crescent".into(),
        target,
    };
    friendly.apply(p, action.clone()).unwrap();
    assert_eq!(friendly.units[foes[2]].hp, 10000);
    let preview = s.forecast_strategy(p, g, "crescent", target);
    assert_eq!(preview.len(), 5);
    let log = s.apply(p, action).unwrap();
    for &id in &foes[..5] {
        let expected = preview.iter().find(|h| h.unit == id).unwrap().amount;
        assert!(expected > 0);
        assert_eq!(
            s.units[id].hp,
            if id == foes[0] || id == foes[1] {
                0
            } else {
                10000 - expected
            }
        );
    }
    assert_eq!(s.units[foes[5]].hp, 10000);
    assert_eq!(s.souls_gained(), 2);
    assert_eq!(
        log.iter()
            .filter(|e| matches!(e,BattleEvent::ActAgain{unit} if *unit==g))
            .count(),
        1
    );
    assert!(!log.iter().any(|e| matches!(
        e,
        BattleEvent::Technique { .. } | BattleEvent::Strike { .. }
    )));
}

#[test]
fn sundering_checks_range_half_health_and_specialization_before_the_hit() {
    let p = pack();
    let (s, g, target, foes) = sundering_field();
    let e = foes[0];
    let ally = s.find_unit("liu_bei").unwrap();
    for (class, normal, wounded) in [
        ("azure_dragon", 200, 300),
        ("azure_dragon_wall", 200, 300),
        ("azure_dragon_storm", 240, 360),
        ("azure_dragon_storm_master", 240, 360),
    ] {
        let mut s = s.clone();
        s.units[g].class = class.into();
        s.units[g].pos = target.offset(0, -3);
        assert!(s.forecast_strategy(p, g, "crescent", target).is_empty());
        s.units[g].pos = target.offset(0, -2);
        s.units[ally].pos = target.offset(1, -2);
        assert!(s
            .forecast_strategy(p, g, "crescent", s.units[ally].pos)
            .is_empty());
        assert_eq!(s.joint_attack_pct(g, e), 0);
        let text = s.skill_description(g, p.strategy("crescent").unwrap());
        assert!(text.contains(&format!("{normal}%")) && text.contains(&format!("{wounded}%")));
        for (hp, pct) in [(5001, normal), (5000, wounded), (4999, wounded)] {
            let mut b = s.clone();
            b.units[e].max_hp = 10000;
            b.units[e].hp = hp;
            let expected = b.forecast_attack(p, g, e).damage * pct / 100;
            let forecast = b.forecast_strategy(p, g, "crescent", target);
            assert_eq!(forecast.len(), 5);
            assert_eq!(forecast[0].unit, e);
            assert_eq!(forecast[0].amount, expected);
            let log = b
                .apply(
                    p,
                    Action::Strategy {
                        unit: g,
                        strategy: "crescent".into(),
                        target,
                    },
                )
                .unwrap();
            assert_eq!(hp - b.units[e].hp, expected);
            assert!(!b.can_act(g));
            assert!(!log
                .iter()
                .any(|v| matches!(v, BattleEvent::ActAgain { .. })));
            assert!(!log.iter().any(|v| matches!(
                v,
                BattleEvent::Strike { .. } | BattleEvent::Technique { .. }
            )));
        }
    }
}

#[test]
fn sundering_grants_one_fresh_action_per_turn_even_across_a_save() {
    let p = pack();
    let (mut s, g, _, foes) = sundering_field();
    let (first, second) = (foes[0], foes[5]);
    s.units[g].moved = true;
    s.units[g].max_mp = 32;
    s.units[g].mp = 32;
    let skill = p.strategy("crescent").unwrap();
    for (victim, again) in [(first, true), (second, false)] {
        s.units[victim].hp = 1;
        let target = s.units[victim].pos;
        let log = s
            .apply(
                p,
                Action::Strategy {
                    unit: g,
                    strategy: skill.id.clone(),
                    target,
                },
            )
            .unwrap();
        assert_eq!(s.units[victim].hp, 0);
        assert_eq!(
            log.iter()
                .filter(|e| matches!(e,BattleEvent::ActAgain { unit } if *unit == g))
                .count(),
            usize::from(again)
        );
        s = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(s.can_act(g), again);
        assert!(!s.units[g].moved);
        assert!(s.skill_description(g, skill).contains("再动已用"));
    }
    let turn = s.turn;
    while s.turn == turn {
        s.apply(p, Action::EndPhase).unwrap();
    }
    assert!(s.skill_description(g, skill).contains("击退再动"));
}

#[test]
fn every_ordinary_line_requires_the_correct_consumable_at_each_tier() {
    use hero_core::career::{Requirement, RANKS, TIGERS};
    let p = pack();
    for start_class in [
        "short_infantry",
        "light_cavalry",
        "archer",
        "bandit",
        "beast",
        "tribe",
        "martial",
        "band",
        "supply",
        "sorcerer",
    ] {
        let mut c = start();
        let id = "zhao_yun";
        c.join(p, id).unwrap();
        c.set_class(p, id, start_class).unwrap();
        for (i, key) in TIGERS.into_iter().enumerate() {
            c.officer_mut(id).unwrap().level = RANKS[i] - 1;
            c.add_item(key, 1);
            c.add_item(TIGERS[(i + 1) % 3], 1);
            let copy = c.clone();
            assert!(c.use_item(p, id, key).is_err());
            assert_eq!(c, copy);
            c.officer_mut(id).unwrap().level += 1;
            c.officer_mut(id).unwrap().exp = 42;
            let copy = c.clone();
            assert!(c.use_item(p, id, TIGERS[(i + 1) % 3]).is_err());
            assert!(c.use_item(p, "liu_bei", key).is_err());
            assert_eq!(c, copy);
            let rows = c.courses(p, id);
            assert_eq!(rows.len(), 10, "{start_class} {i}");
            assert_eq!(rows[0].need, Requirement::Item(key.into()));
            let before = c.item_count(key);
            c.use_item(p, id, key).unwrap();
            let o = c.officer(id).unwrap();
            assert_eq!(o.class, rows[0].target);
            assert_eq!((o.level, o.exp), (RANKS[i], 42));
            assert_eq!(c.item_count(key), before - 1);
            assert_eq!(p.class(&o.class).unwrap().tier, i as u8 + 2);
            assert_eq!(
                p.class(&o.class).unwrap().family,
                p.class(start_class).unwrap().family
            );
        }
        for row in c.courses(p, id) {
            let Requirement::Item(book) = row.need else {
                panic!()
            };
            let mut copy = c.clone();
            copy.gold = 1000;
            copy.buy(p, &book).unwrap();
            assert!(!p.item(&book).unwrap().is_battle_item());
            copy.train(p, id, &row.target).unwrap();
            assert_eq!(copy.item_count(&book), 0);
            assert_eq!(copy.officer(id).unwrap().class, row.target);
            assert_eq!(p.class(&row.target).unwrap().tier, 4);
        }
    }
}

#[path = "progression/trials.rs"]
mod class_trials;
