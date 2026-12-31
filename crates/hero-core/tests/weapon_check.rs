#![cfg(feature = "local-campaign")]

//! 以 dev/prepare.py 准备的实际中文主线为准，使用正式战斗、存档序列化和经营接口。
use hero_core::{
    battle::{Action, BattleEvent, BattleState},
    battledef::Side,
    campaign::CampaignState,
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
fn field(c: &CampaignState) -> BattleState {
    let mut b = BattleState::new(pack(), "c0_s0_b5", c, 43).unwrap();
    b.begin(pack());
    b
}
// 汜水关。直接调用正式角色装备、建场与普攻结算。只改变站位、武器和试验用随机种子。
#[test]
fn verify_weapon_events() {
    let p = pack();
    for (stage, blade, spear, chance, splash) in [
        ("未装备", None, None, 0, 0),
        (
            "基础专武",
            Some("green_dragon_blade"),
            Some("serpent_spear"),
            75,
            45,
        ),
        (
            "强化一级",
            Some("green_dragon_blade_forge1"),
            Some("serpent_spear_forge1"),
            90,
            65,
        ),
        (
            "强化二级",
            Some("green_dragon_blade_forge2"),
            Some("serpent_spear_forge2"),
            100,
            85,
        ),
        (
            "强化三级",
            Some("green_dragon_blade_forge3"),
            Some("serpent_spear_forge3"),
            100,
            105,
        ),
        (
            "强化四级",
            Some("green_dragon_blade_forge4"),
            Some("serpent_spear_forge4"),
            100,
            130,
        ),
    ] {
        let mut c = CampaignState::new_game(p);
        for (who, w) in [("guan_yu", blade), ("zhang_fei", spear)] {
            let slot = &mut c.officer_mut(who).unwrap().equip.weapon;
            if stage == "基础专武" {
                assert_eq!(slot.as_deref(), w);
            } else {
                *slot = w.map(str::to_owned);
            }
        }
        let mut s = field(&c);
        let g = s.find_unit("guan_yu").unwrap();
        let z = s.find_unit("zhang_fei").unwrap();
        let target = s.unit_at(Pos::new(15, 9)).unwrap();
        s.units[g].pos = Pos::new(16, 9);
        s.units[z].pos = Pos::new(16, 8);
        let candidates = s
            .units
            .iter()
            .filter(|u| {
                u.id != target
                    && u.side == Side::Enemy
                    && u.pos.chebyshev(s.units[target].pos) == 1
                    && u.is_active()
            })
            .map(|u| u.id)
            .collect::<Vec<_>>();
        assert_eq!(candidates.len(), 5);
        // 保证满阶横扫也不会被剩余兵力截断。
        for &id in &candidates {
            s.units[id].hp = 10000;
            s.units[id].max_hp = 10000;
        }
        let mut swung = s.clone();
        let log = swung.apply(p, Action::Attack { unit: g, target }).unwrap();
        let mut hit = 0;
        for &id in &candidates {
            let actual = s.units[id].hp - swung.units[id].hp;
            let expect = s.forecast_attack(p, g, id).damage * splash / 100;
            assert_eq!(actual, expect);
            if actual > 0 {
                hit += 1;
                assert!(log.iter().any(|v|matches!(v,BattleEvent::Strike{defender,damage,..}if *defender==id&&*damage==actual)))
            }
        }
        // 横扫按命中的每支敌军给经验，一次出手只汇总一次。
        let mut expected_exp = 0;
        for victim in std::iter::once(&target).chain(candidates.iter().filter(|_| splash > 0)) {
            let u = &s.units[*victim];
            let diff = u.level as i32 - s.units[g].level as i32;
            let killed = swung.units[*victim].hp == 0;
            let table = if killed {
                &p.rules.exp_kill
            } else {
                &p.rules.exp_attack
            };
            expected_exp += hero_core::data::GameRules::exp_lookup(table, diff);
            if killed && u.commander {
                expected_exp += p.rules.exp_commander;
            }
        }
        let earned: Vec<_> = log
            .iter()
            .filter_map(|e| match e {
                BattleEvent::ExpGained { unit, amount } if *unit == g => Some(*amount),
                _ => None,
            })
            .collect();
        assert_eq!(earned, [expected_exp]);
        let mut b = field(&c);
        b.phase = Side::Enemy;
        // 同一名敌军近身普攻，基础蛇矛的回马就应比关羽的兵种反击更可靠。
        if spear.is_some() {
            b.units[target].pos = b.units[g].pos.offset(0, -1);
            let guan = b.forecast_attack(p, target, g).counter.unwrap();
            assert_eq!(guan.chance, 65);
            assert!(chance > guan.chance);
        }
        b.units[target].pos = b.units[z].pos.offset(0, -1);
        let counter = b.forecast_attack(p, target, z).counter;
        assert_eq!(counter.as_ref().map_or(0, |x| x.chance), chance);
        let mut times = 0;
        let samples = if matches!(chance, 0 | 100) { 1 } else { 10000 };
        for seed in 0..samples {
            let mut r = b.clone();
            r.rng = hero_core::rng::Rng::new(seed);
            let e = r
                .apply(
                    p,
                    Action::Attack {
                        unit: target,
                        target: z,
                    },
                )
                .unwrap();
            if let Some(damage) = e.iter().find_map(|event| match event {
                BattleEvent::Strike {
                    attacker,
                    defender,
                    counter: true,
                    damage,
                    ..
                } if *attacker == z && *defender == target => Some(*damage),
                _ => None,
            }) {
                assert_eq!(damage, counter.as_ref().unwrap().damage);
                assert!(r.units[target].hp < b.units[target].hp);
                times += 1;
            }
        }
        println!("{stage}　关羽普攻波及 {hit}/5，按各自伤害的 {splash}% 核算。张飞反击 {times}/{samples}，设定 {chance}%");
        if samples == 1 {
            assert_eq!(times * 100, chance);
        } else {
            assert!((chance * 100i32 - times).abs() < 180);
        }
    }
}

const STARTERS: [(&str, &str); 3] = [
    ("liu_bei", "twin_swords"),
    ("guan_yu", "green_dragon_blade"),
    ("zhang_fei", "serpent_spear"),
];

fn old_save() -> hero_core::save::SaveGame {
    let p = pack();
    let mut c = CampaignState::new_game(p);
    for (id, key) in STARTERS {
        assert_eq!(c.officer(id).unwrap().equip.weapon.as_deref(), Some(key));
        c.officer_mut(id).unwrap().equip.weapon = None;
    }
    hero_core::save::SaveGame {
        version: hero_core::save::PLAIN_SAVE_VERSION,
        pack_id: p.manifest.id.clone(),
        pack_version: p.manifest.version.clone(),
        label: "旧主线".into(),
        saved_at: 0,
        campaign: c,
        battle: None,
        scene: None,
        pending_scenes: vec![],
        battle_replay: None,
    }
}

#[test]
fn old_save_repairs_once_including_active_battle_and_result() {
    let p = pack();
    for mid_battle in [false, true] {
        let mut old = old_save();
        if mid_battle {
            old.battle = Some(field(&old.campaign));
        }
        let mut save =
            hero_core::save::SaveGame::from_json(&old.to_json(), &p.manifest.id).unwrap();
        save.restore_starter_weapons(p);
        let repaired = save.clone();
        save.restore_starter_weapons(p);
        assert_eq!(save, repaired);
        let b = save.battle.unwrap_or_else(|| field(&save.campaign));
        save.campaign.apply_battle_result(p, &b);
        for (hero, key) in STARTERS {
            assert_eq!(
                b.units[b.find_unit(hero).unwrap()].equip.weapon.as_deref(),
                Some(key)
            );
            assert_eq!(
                save.campaign.officer(hero).unwrap().equip.weapon.as_deref(),
                Some(key)
            );
            assert_eq!(save.campaign.item_count(key), 0);
        }
    }
}

#[test]
fn never_overwrite_existing_gear_or_duplicate_upgraded_and_stored_weapons() {
    let p = pack();
    let mut save = old_save();
    let c = &mut save.campaign;
    c.add_item("green_dragon_blade_forge3", 1);
    c.add_item("serpent_spear", 1);
    c.equip(p, "liu_bei", "serpent_spear").unwrap();
    save.battle = Some(field(c));
    save.restore_starter_weapons(p);
    let c = &mut save.campaign;
    assert_eq!(c.item_count("twin_swords"), 1);
    assert_eq!(save.battle.as_ref().unwrap().inventory["twin_swords"], 1);
    assert_eq!(
        c.officer("liu_bei").unwrap().equip.weapon.as_deref(),
        Some("serpent_spear")
    );
    for hero in ["guan_yu", "zhang_fei"] {
        assert!(c.officer(hero).unwrap().equip.weapon.is_none());
    }
    assert_eq!(c.item_count("green_dragon_blade_forge3"), 1);
    assert_eq!(c.item_count("green_dragon_blade"), 0);
    assert_eq!(c.item_count("serpent_spear"), 0);
    c.leave("guan_yu").unwrap();
    c.join(p, "guan_yu").unwrap();
    assert!(c.officer("guan_yu").unwrap().equip.weapon.is_none());
    assert_eq!(c.item_count("green_dragon_blade_forge3"), 1);
    let after = save.clone();
    save.restore_starter_weapons(p);
    assert_eq!(save, after);
}

#[test]
fn opening_swords_restore_troops_morale_and_strategy() {
    let p = pack();
    let original = CampaignState::new_game(p);
    let mut control = original.clone();
    control
        .unequip("liu_bei", hero_core::data::ItemKind::Weapon)
        .unwrap();
    let effects = |c: &CampaignState| {
        let mut b = BattleState::new(p, "c0_s0_b5", c, 43).unwrap();
        let l = b.find_unit("liu_bei").unwrap();
        let g = b.find_unit("guan_yu").unwrap();
        b.units[g].pos = b.units[l].pos.offset(0, 2);
        b.units[g].hp = 30;
        b.units[g].morale = 35;
        b.units[l].mp = 0;
        b.begin(p);
        (
            b.units[g].hp,
            b.units[g].morale,
            b.units[l].mp,
            b.units[g].max_hp,
        )
    };
    let (hp, morale, mp, max) = effects(&control);
    assert_eq!(
        effects(&original),
        (hp + max * 6 / 100, morale + 8, mp + 2, max)
    );
    println!(
        "开局雌雄双股剑　两格内关羽回兵 {}（6%），士气 +8，刘备自回 2 策。",
        max * 6 / 100
    );
}

#[test]
fn forged_weapons_keep_all_bonuses_in_combat() {
    use hero_core::gear::{self, Smithy};
    let p = pack();
    let shop = Smithy {
        name: "成都".into(),
        scale: "都城",
        cap: 4,
    };
    for (who, base) in STARTERS.into_iter().chain([
        ("guan_yu", "camp_bronze_sword"),
        ("guan_yu", "camp_ring_blade"),
    ]) {
        let mut c = CampaignState::new_game(p);
        if base.starts_with("camp_") {
            c.add_item(base, 1);
            c.equip(p, who, base).unwrap();
        }
        c.gold = 9000;
        c.flags.insert(gear::SOUL.into(), 10);
        c.flags.insert(gear::IRON.into(), 100);
        c.flags.insert(gear::STEEL.into(), 100);
        assert!(c.battles_won.is_empty());
        c.officer_mut(who).unwrap().level = 120;
        for n in 0..=4_i32 {
            if n > 0 {
                let key = c.officer(who).unwrap().equip.weapon.as_deref().unwrap();
                let order = gear::upgrade(p, &c, who, key).unwrap();
                assert_eq!(order.souls, n as i64);
                shop.complete(p, &mut c, &order).unwrap();
                assert_eq!(c.flag(gear::SOUL), 10 - i64::from(n * (n + 1) / 2));
            }
            let key = c.officer(who).unwrap().equip.weapon.as_deref().unwrap();
            let item = p.item(key).unwrap();
            assert_eq!(
                item.atk_pct,
                p.item(base).unwrap().atk_pct + [0, 15, 35, 60, 90][n as usize]
            );
            // 保持战斗等级一致，单独验证武器带来的差值。
            let mut same = c.clone();
            same.officer_mut(who).unwrap().level = 1;
            let mut b = BattleState::new(p, "c0_s0_b5", &same, 43).unwrap();
            let liu = b.find_unit("liu_bei").unwrap();
            let guan = b.find_unit("guan_yu").unwrap();
            let owner = b.find_unit(who).unwrap();
            assert_eq!(b.units[owner].equip.weapon.as_deref(), Some(key));
            b.units[guan].pos = b.units[liu].pos.offset(0, 2);
            b.units[guan].morale = 35;
            b.units[guan].hp = 30;
            b.units[liu].mp = 0;
            b.begin(p);
            let w = Some(key);
            match base {
                "twin_swords" => {
                    let g = &b.units[guan];
                    assert_eq!(
                        (g.hp, g.morale, b.units[liu].mp),
                        (30 + g.max_hp * (6 + 3 * n) / 100, 43 + 4 * n, 2 + n)
                    );
                    let forecast = b.forecast_strategy(p, liu, "kind_heal", g.pos);
                    assert_eq!(
                        forecast.iter().find(|f| f.unit == guan).unwrap().amount,
                        -(430 + 64 / 20) * (105 + 10 * n) / 100 * 130 / 100
                    );
                    // 先移开 100 士气上限，逐阶核对鼓舞的完整加成。
                    let mut low = i32::MAX;
                    for seed in 0..32 {
                        let mut r = b.clone();
                        r.units[liu].mp = r.units[liu].max_mp;
                        r.units[guan].morale = 35;
                        r.rng = hero_core::rng::Rng::new(seed);
                        r.apply(
                            p,
                            Action::Strategy {
                                unit: liu,
                                strategy: "rally_army".into(),
                                target: r.units[liu].pos,
                            },
                        )
                        .unwrap();
                        low = low.min(r.units[guan].morale - 35);
                    }
                    assert_eq!(low, 28 + 2 + n * 4);
                }
                "green_dragon_blade" => {
                    assert_eq!(gear::splash(w), [45, 65, 85, 105, 130][n as usize])
                }
                "serpent_spear" => {
                    assert_eq!(gear::counter(w), Some([75, 90, 100, 100, 100][n as usize]));
                    assert_eq!(gear::counter_bonus(w), [0, 0, 0, 25, 50][n as usize]);
                }
                "camp_bronze_sword" => assert_eq!(b.units[guan].morale, 35 + 8 + 5 + 4 * n),
                _ => assert_eq!(b.units[guan].morale, 35 + 8),
            }
            println!(
                "{} 攻击 +{}%　{}",
                item.name,
                item.atk_pct - 100,
                gear::trait_for(key, &b.units[owner].class)
                    .unwrap_or_else(|| format!("每回合额外士气 +{}", item.regen_morale))
            );
        }
    }
}

#[test]
fn named_enemy_souls_survive_sweep_save_merge_and_repeated_battles() {
    use hero_core::{
        battle::{DefeatReason, Outcome},
        gear::SOUL,
    };
    let p = pack();
    let mut c = CampaignState::new_game(p);
    c.flags.insert(SOUL.into(), 4);
    c.battles_won.push("c0_s0_b5".into());
    let mut s = field(&c);
    assert_eq!(s.units.iter().filter(|u| u.is_named_enemy()).count(), 4);
    let g = s.find_unit("guan_yu").unwrap();
    assert!(!s.units[g].is_named_enemy());
    let target = s.unit_at(Pos::new(15, 9)).unwrap();
    s.units[g].pos = Pos::new(16, 9);
    let pos = s.units[target].pos;
    let mut victims = s
        .units
        .iter()
        .filter(|u| u.side == Side::Enemy && u.is_active() && u.pos.chebyshev(pos) <= 1)
        .map(|u| u.id)
        .collect::<Vec<_>>();
    assert_eq!(victims.len(), 6);
    victims.retain(|i| *i != target);
    s.units[target].officer = Some("hu_zhen".into());
    s.units[victims[0]].name = "徐晃".into();
    s.units[victims[1]].name = "司马懿".into();
    s.units[victims[2]].name = "？？？".into();
    s.units[target].hp = 1;
    for &i in &victims {
        s.units[i].hp = 1;
    }
    s.apply(p, Action::Attack { unit: g, target }).unwrap();
    assert_eq!(s.souls_gained(), 3);
    let mut loaded: BattleState = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
    c.merge_battle_flags(&loaded);
    c.merge_battle_flags(&loaded);
    assert_eq!(c.flag(SOUL), 7);
    assert!(c.flags.keys().all(|k| !k.starts_with("battle_smith_soul_")));
    loaded.outcome = Some(Outcome::Defeat(DefeatReason::Condition));
    c.apply_battle_result(p, &loaded);
    assert_eq!(c.flag(SOUL), 7);
    assert_eq!(field(&c).souls_gained(), 0);
}

#[test]
fn counterkill_only_grants_a_soul_for_a_named_foe() {
    let p = pack();
    let mut b = field(&CampaignState::new_game(p));
    b.phase = Side::Enemy;
    let z = b.find_unit("zhang_fei").unwrap();
    let attacker = b.unit_at(Pos::new(15, 9)).unwrap();
    b.units[attacker].pos = b.units[z].pos.offset(0, -1);
    b.units[attacker].hp = 1;
    for seed in 0..100 {
        let mut r = b.clone();
        r.rng = hero_core::rng::Rng::new(seed);
        let atk = Action::Attack {
            unit: attacker,
            target: z,
        };
        r.apply(p, atk.clone()).unwrap();
        if r.units[attacker].hp == 0 {
            assert_eq!(r.souls_gained(), 0);
            b.units[attacker].officer = Some("li_su".into());
            b.rng = hero_core::rng::Rng::new(seed);
            b.apply(p, atk).unwrap();
            assert_eq!(b.souls_gained(), 1);
            return;
        }
    }
    panic!("没有触发反击");
}

#[test]
fn all_twelve_weapons_raise_attack_at_every_step() {
    use hero_core::{data::ItemKind, gear};
    let p = pack();
    let mut s = field(&CampaignState::new_game(p));
    let g = s.find_unit("guan_yu").unwrap();
    let mut weapons = 0;
    for base in p
        .items
        .values()
        .filter(|i| i.kind == ItemKind::Weapon && gear::quality(&i.id).1 == 0)
    {
        weapons += 1;
        let mut old = base;
        s.units[g].equip.weapon = Some(base.id.clone());
        for increase in [15, 20, 25, 30] {
            let before = s.attack_power(p, g);
            let new = gear::next(p, &old.id).unwrap().new;
            assert_eq!(new.atk_pct - old.atk_pct, increase, "{}", new.name);
            s.units[g].equip.weapon = Some(new.id.clone());
            assert!(s.attack_power(p, g) > before, "{}", new.name);
            old = new;
        }
        assert!(gear::next(p, &old.id).is_none());
    }
    assert_eq!(weapons, 12);
}
