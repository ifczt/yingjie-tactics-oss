//! 名将演武验收。仅用于本机冒烟测试。固定阵位，调用主线策略判定、事件回放与分层绘制。
use super::*;
use crate::performance::Skill;
use hero_core::{battle::UnitState, campaign::CampaignState, geom::Dir};
use std::{fs::File, io::Write, path::Path};

const PASS: &str = "c0_s0_b7_f0_f1";
const CASTS: [(&str, &str, &str); 10] = [
    ("c1_s3_b1", "zhang_liao", "xiaoyao_roar"),
    ("c1_s0_b13", "zhang_he", "flank_strike"),
    ("c1_s1_b7", "cao_cao", "wei_command"),
    ("c1_s3_b4", "lu_bu", "peerless_dance"),
    (PASS, "wei_xu", "pincer"),
    (PASS, "song_xian", "double_shot"),
    ("c0_s0_b5", "li_su", "persuasion"),
    (PASS, "hou_cheng", "remount"),
    (PASS, "gongsun_zan", "white_riders"),
    (PASS, "tao_qian", "xuzhou_relief"),
];

fn scenario(
    pack: &Pack,
    (map, officer, id): (&str, &str, &str),
    rank: Option<usize>,
) -> (BattleState, BattleEvent) {
    let mut s = BattleState::new(pack, map, &CampaignState::new_game(pack), 1).unwrap();
    let caster = s.find_unit(officer).unwrap();
    assert_eq!(s.signature(pack, caster).unwrap().id, id);
    let o = Pos::new(7, 7);
    for at in s.map.positions().collect::<Vec<_>>() {
        s.map.set_terrain(at, "plain");
    }
    for u in &mut s.units {
        u.state = UnitState::Hidden;
        u.acted = false;
        if (map == PASS || id == "persuasion") && !u.is_hulao_boss() {
            u.ai = hero_core::battledef::AiMode::Aggressive;
        }
    }
    let (from, target, places) = match id {
        "pincer" => (o.offset(-1, 0), o, vec![(0, 0)]),
        "persuasion" => (o.offset(-1, 0), o.offset(1, 0), vec![(1, 0)]),
        "double_shot" => (o.offset(1, 0), o.offset(-1, 0), vec![(-1, 0)]),
        "remount" | "white_riders" => (o.offset(-1, 0), o.offset(1, 0), vec![]),
        "xuzhou_relief" => (o.offset(1, 0), o.offset(-1, 0), vec![(-1, 0)]),
        "xiaoyao_roar" => (o, o, vec![(-2, 0), (1, 1), (-1, 0)]),
        "flank_strike" => (o.offset(1, 0), o.offset(-2, 0), vec![(-2, 0)]),
        "peerless_dance" => (
            o.offset(-2, 0),
            o.offset(1, 0),
            vec![(1, 0), (0, 0), (2, 0)],
        ),
        "wei_command" => (
            o.offset(-2, 0),
            o.offset(1, 0),
            vec![(1, 0), (2, -1), (0, 0)],
        ),
        _ => unreachable!(),
    };
    for (who, (x, y)) in ["liu_bei", "zhang_fei", "guan_yu"].into_iter().zip(places) {
        let i = s.find_unit(who).unwrap();
        let u = &mut s.units[i];
        u.state = UnitState::Active;
        u.pos = o.offset(x, y);
        u.facing = Dir::towards(u.pos, from);
        if id == "persuasion" {
            u.morale = 42;
        }
        u.hp = 10000;
        u.max_hp = 10000;
    }
    if map == PASS {
        let partner = match id {
            "pincer" => Some((s.find_unit("song_xian").unwrap(), o.offset(1, 0))),
            "white_riders" => Some((s.find_unit("hou_cheng").unwrap(), target)),
            "remount" => Some((
                s.units
                    .iter()
                    .position(|u| u.class == "gate_elite")
                    .unwrap(),
                target,
            )),
            // 援军响应已出动的守军，守军留在演武取景范围外。
            "xuzhou_relief" => Some((s.find_unit("song_xian").unwrap(), Pos::new(0, 0))),
            _ => None,
        };
        if let Some((unit, at)) = partner {
            let u = &mut s.units[unit];
            u.state = UnitState::Active;
            u.pos = at;
            u.facing = Dir::towards(at, from);
            u.max_hp = 10000;
            u.hp = 10000;
        }
        if let Some(i) = s.unit_at(target) {
            s.units[i].hp = 7000;
            s.units[i].morale = 65;
        }
    }
    s.units[caster].state = UnitState::Active;
    s.units[caster].pos = from;
    s.units[caster].facing = if from.x > target.x || id == "xiaoyao_roar" {
        Dir::Left
    } else {
        Dir::Right
    };
    s.phase = s.units[caster].side;
    if let Some(r) = rank {
        review_rank(&mut s, caster, r);
    }
    let before = s.clone();
    let e = s
        .apply(
            pack,
            Action::Strategy {
                unit: caster,
                strategy: id.into(),
                target,
            },
        )
        .unwrap()
        .into_iter()
        .find(|e| matches!(e, BattleEvent::StrategyUsed { .. }))
        .unwrap();
    (before, e)
}

// 3a、3b、4a、4b 选择专精路线，保留无后缀时使用第一条的旧命令。
#[derive(Clone, Copy)]
struct Promotion {
    tier: u8,
    second: bool,
}
impl Promotion {
    fn parse(s: &str) -> Self {
        let s = s.trim();
        let (number, second) = match s.strip_suffix('b') {
            Some(tier) => (tier, true),
            None => (s.strip_suffix('a').unwrap_or(s), false),
        };
        let tier = number.parse().expect("兵阶为一至四");
        assert!((1..=4).contains(&tier) && (s == number || tier >= 3));
        Self { tier, second }
    }

    fn class<'a>(&self, pack: &'a Pack, officer: &str) -> &'a hero_core::data::ClassDef {
        let (base, first, second) = match officer {
            "guan_yu" => ("azure_dragon", "storm", "wall"),
            "zhang_fei" => ("serpent_guard", "fury", "iron"),
            "liu_bei" => ("benevolent_guard", "sage", "banner"),
            _ => panic!("兵阶演武只支持三英"),
        };
        let branch = if self.second { second } else { first };
        let id = match self.tier {
            1 => base.into(),
            2 => format!("{base}_elite"),
            3 => format!("{base}_{branch}"),
            4 => format!("{base}_{branch}_master"),
            _ => unreachable!(),
        };
        let class = pack.class(&id).unwrap();
        assert_eq!(class.tier, self.tier);
        class
    }
}

// 把待验收武将放入同一固定阵位，按真实兵种与施法门槛选目标。
// 法术传入计策编号，专属传入武将编号。演武本身不写入战役存档。
fn field_scenario(
    pack: &Pack,
    officer: &str,
    id: &str,
    rank: Option<usize>,
    promotion: Option<Promotion>,
) -> (BattleState, BattleEvent) {
    let (mut s, action) = field_setup(pack, officer, id, rank);
    if let Some(step) = promotion {
        let class = step.class(pack, officer);
        let actor = s.find_unit(officer).unwrap();
        s.units[actor].class = class.id.clone();
        // 让两条终阶路线都能看到完整收势，避免倒地动作遮挡锋线。
        if step.tier >= 3 {
            for u in s
                .units
                .iter_mut()
                .filter(|u| u.state == UnitState::Active && u.side != s.phase)
            {
                u.hp = 16000;
                u.max_hp = u.hp;
            }
        }
    }
    let before = s.clone();
    let events = s
        .apply(pack, action)
        .unwrap_or_else(|e| panic!("{officer} {id} {e:?}"));
    let event = events
        .into_iter()
        .find(|e| matches!(e, BattleEvent::StrategyUsed { .. }))
        .unwrap();
    (before, event)
}

fn field_setup(pack: &Pack, officer: &str, id: &str, rank: Option<usize>) -> (BattleState, Action) {
    use hero_core::data::{Area, TargetSide};
    let mut s = BattleState::new(pack, "c1_s0_b4", &CampaignState::new_game(pack), 1).unwrap();
    let caster = s
        .find_unit(officer)
        .unwrap_or_else(|| s.find_unit("feng_ji").unwrap());
    let def = &pack.strategies[id];
    let who = &pack.officers[officer];
    let ally = def.target == TargetSide::Ally;
    s.weather = hero_core::battle::Weather::Clear;
    let terrain = def.element.as_ref().map_or("plain", |e| {
        pack.terrain
            .iter()
            .find(|t| t.elements.contains(e))
            .unwrap()
            .id
            .as_str()
    });
    for at in s.map.positions().collect::<Vec<_>>() {
        s.map.set_terrain(at, terrain);
    }
    for u in &mut s.units {
        u.state = UnitState::Hidden;
        u.acted = false;
    }
    let distance = def
        .range
        .offsets()
        .unwrap()
        .into_iter()
        .filter(|v| v.y == 0 && v.x > 0)
        .map(|v| v.x)
        .max()
        .unwrap_or(1)
        .min(3);
    // 断岳五阶用反向站位和半兵目标，检查镜像落点与斩杀倍率。
    let reverse = id == "crescent" && rank == Some(4);
    let from = Pos::new(if reverse { 6 + distance } else { 6 }, 7);
    let centre = from.offset(if reverse { -distance } else { distance }, 0);
    // 横排三人，能同时看见每块落石从头顶直落。
    let from = if id == "great_rockfall" {
        centre.offset(-1, 1)
    } else {
        from
    };
    let u = &mut s.units[caster];
    u.pos = from;
    u.officer = Some(officer.into());
    u.name = who.name.clone();
    u.state = UnitState::Active;
    u.class = who.class.clone();
    u.level = 50;
    u.mp = 300;
    u.max_mp = 300;
    u.int = who.int;
    u.strength = who.strength;
    u.facing = if reverse { Dir::Left } else { Dir::Right };
    if id == "blast" {
        u.side = Side::Player;
    }
    s.phase = u.side;
    let mut places = vec![centre];
    if def.area != Area::Single && id != "crescent" {
        if id == "great_rockfall" {
            places.extend([centre.offset(-1, 0), centre.offset(1, 0)]);
        } else {
            places.extend([centre.offset(0, -1), centre.offset(0, 1)]);
        }
        if def.area == Area::AllInRange {
            places = vec![from.offset(1, 0), from.offset(0, -1), from.offset(0, 1)];
        }
    }
    let first = if id == "crescent" {
        "feng_ji"
    } else {
        "liu_bei"
    };
    for (key, pos) in [first, "guan_yu", "zhang_fei"]
        .into_iter()
        .filter(|&k| k != officer)
        .zip(places)
    {
        let i = s.find_unit(key).unwrap();
        let u = &mut s.units[i];
        u.state = UnitState::Active;
        u.side = if ally {
            s.phase
        } else if s.phase == Side::Player {
            Side::Enemy
        } else {
            Side::Player
        };
        u.pos = pos;
        u.morale = 54;
        u.int = 1;
        u.hp = if reverse { 5000 } else { 6400 };
        u.max_hp = 10000;
        u.facing = if reverse { Dir::Right } else { Dir::Left };
    }
    if id == "crescent" {
        guan_guards(&mut s, centre.neighbors4(), reverse);
    }
    let target = if def.area == Area::AllInRange {
        from
    } else {
        centre
    };
    if let Some(r) = rank {
        review_rank(&mut s, caster, r);
    }
    let action = if id == "blast" {
        s.inventory.insert("bomb".into(), 1);
        Action::UseItem {
            unit: caster,
            item: "bomb".into(),
            target: s.unit_at(centre).unwrap(),
        }
    } else {
        Action::Strategy {
            unit: caster,
            strategy: id.into(),
            target,
        }
    };
    (s, action)
}

fn guan_guards(s: &mut BattleState, places: [Pos; 4], reverse: bool) {
    let guards = s
        .units
        .iter_mut()
        .filter(|u| u.side == Side::Enemy && u.officer.is_none());
    for (u, pos) in guards.zip(places) {
        u.state = UnitState::Active;
        u.class = "heavy_cavalry".into();
        u.facing = if reverse { Dir::Right } else { Dir::Left };
        u.pos = pos;
        u.hp = 10000;
        u.max_hp = u.hp;
        u.morale = 100;
    }
}

// 同一阵位下三名正向护卫都受击，斜角护卫只受武器横扫。
fn guan_comparison(
    pack: &Pack,
    sweep: bool,
    rank: Option<usize>,
) -> (BattleState, Vec<BattleEvent>) {
    let (mut s, _) = field_setup(pack, "guan_yu", "crescent", rank);
    let unit = s.find_unit("guan_yu").unwrap();
    let target = s.find_unit("feng_ji").unwrap();
    let centre = Pos::new(7, 7);
    let dir = if rank == Some(4) { -1 } else { 1 };
    s.units[unit].pos = centre.offset(-dir, 0);
    s.units[target].pos = centre;
    guan_guards(
        &mut s,
        [
            centre.offset(0, -1),
            centre.offset(0, 1),
            centre.offset(dir, 0),
            centre.offset(dir, 1),
        ],
        dir < 0,
    );
    assert_eq!(s.sweep_targets(unit, target).len(), 4);
    let action = if sweep {
        Action::Attack { unit, target }
    } else {
        Action::Strategy {
            unit,
            strategy: "crescent".into(),
            target: centre,
        }
    };
    let before = s.clone();
    let mut events = s.apply(pack, action).unwrap();
    events.retain(|e| {
        matches!(
            e,
            BattleEvent::Technique { .. }
                | BattleEvent::Strike { counter: false, .. }
                | BattleEvent::StrategyUsed { .. }
        )
    });
    (before, events)
}

// 只在开发演武临时战局中选择军阶，必须通过正式 mastery 计算。
fn review_rank(state: &mut BattleState, actor: UnitId, rank: usize) {
    state.front_rank = [0, 13, 27, 42, 42][rank];
    state.returning_officers.retain(|&id| id != actor);
    if rank == 4 {
        state.returning_officers.push(actor)
    }
}

fn spell_caster(pack: &Pack, key: &str) -> &'static str {
    match key {
        "crescent" => "guan_yu",
        "pierce" => "zhang_fei",
        "kind_heal" | "rally_army" => "liu_bei",
        "aid" | "resupply" | "relief" => "ma_liang",
        "cheer" | "inspire" | "encourage" => "xun_yu",
        "blast" => "zhuge_liang",
        _ if pack
            .known_strategies("sorcerer", 50)
            .iter()
            .any(|s| s == key) =>
        {
            "zhuge_liang"
        }
        _ => panic!("未知演武编号 {key}"),
    }
}

pub(crate) async fn capture(ctx: &mut Ctx, out: &Path, mut raw: Option<&mut File>) {
    let pack = ctx.pack.clone().unwrap();
    let selected = std::env::var("SHIN_DEV_OFFICER").ok();
    let include = |id: &str| {
        selected
            .as_ref()
            .is_none_or(|list| list.split(',').any(|s| s.trim() == id))
    };
    let mut list = CASTS
        .into_iter()
        .enumerate()
        .filter(|(_, v)| include(v.1))
        .collect::<Vec<_>>();
    if let Some(keys) = &selected {
        for key in keys.split(',').map(str::trim) {
            if CASTS.iter().any(|v| v.1 == key) {
                continue;
            }
            if key == "blade_sweep" {
                list.push((CASTS.len(), ("compare", "guan_yu", key)));
            } else if key == "guan_compare" {
                for skill in ["blade_sweep", "crescent"] {
                    list.push((CASTS.len(), ("compare", "guan_yu", skill)));
                }
            } else if key == "guan_yu" {
                list.push((CASTS.len(), ("", key, "crescent")));
            } else if let Some(s) = pack
                .strategies
                .values()
                .find(|v| v.signature.as_ref().is_some_and(|a| a.officer == key))
            {
                list.push((CASTS.len(), ("", key, s.id.as_str())));
            } else {
                list.push((CASTS.len(), ("", spell_caster(&pack, key), key)));
            }
        }
    }
    let mut sheets = vec![crate::performance::brush::FIELD_SEALS.into()];
    let sundering = list
        .iter()
        .any(|(_, entry)| matches!(entry.2, "crescent" | "blade_sweep"));
    if sundering {
        officers::Officer::find(Some("feng_ji"))
            .unwrap()
            .preload(&mut sheets);
    }
    if include("hou_cheng") || sundering {
        sheets.push(troops::sheet("heavy_cavalry", Side::Enemy).unwrap());
    }
    for (actor, partner) in [("wei_xu", "song_xian"), ("gongsun_zan", "hou_cheng")] {
        if include(actor) && !include(partner) {
            officers::Officer::find(Some(partner))
                .unwrap()
                .preload(&mut sheets);
        }
    }
    for id in ["liu_bei", "zhang_fei", "guan_yu"].into_iter() {
        officers::Officer::find(Some(id))
            .unwrap()
            .preload(&mut sheets);
    }
    ctx.media.preload_textures(&sheets);
    while ctx.media.pending() != 0 {
        next_frame().await;
        ctx.media.pump();
    }
    assert!(sheets.iter().all(|k| ctx.media.texture(k).is_some()));
    let ranks = std::env::var("SHIN_DEV_RANKS").ok().map(|s| {
        s.split(',')
            .map(|v| {
                let rank = v.trim().parse::<usize>().expect("演武阶数为一至五");
                assert!((1..=5).contains(&rank));
                rank - 1
            })
            .collect::<Vec<_>>()
    });
    let contact_sheet = std::env::var_os("SHIN_DEV_CONTACTS").is_some();
    let mut frame = 0;
    let mut number = 0;
    // 兵阶对照保持同一军阶，在正式判定前切换职业和对应整身原画。
    let steps: Vec<(Option<usize>, Option<Promotion>)> =
        if let Ok(tiers) = std::env::var("SHIN_DEV_CLASS_TIERS") {
            assert!(
                ranks.is_none()
                    && list.iter().all(|(_, v)| matches!(
                        v.2,
                        "crescent" | "pierce" | "kind_heal" | "rally_army"
                    ) && v.0.is_empty())
            );
            tiers
                .split(',')
                .map(|v| (None, Some(Promotion::parse(v))))
                .collect()
        } else if let Some(ranks) = ranks {
            ranks.into_iter().map(|r| (Some(r), None)).collect()
        } else {
            vec![(None, None)]
        };
    for ((index, mut entry), &(rank, promotion)) in list
        .into_iter()
        .flat_map(|e| steps.iter().map(move |r| (e, r)))
    {
        let mut current = sheets.clone();
        if let Some(skill) = Skill::strategy(entry.2) {
            skill.preload_cast(promotion.map(|p| p.class(&pack, entry.1)), &mut current);
        }
        let officer = officers::Officer::find(Some(entry.1)).unwrap();
        officer.preload_tier(promotion.map_or(1, |p| p.tier), &mut current);
        ctx.media.keep_battle_sheets(&current);
        ctx.media.preload_textures(&current);
        while ctx.media.pending() != 0 {
            next_frame().await;
            ctx.media.pump();
        }
        assert!(current.iter().all(|key| ctx.media.texture(key).is_some()));
        number += 1;
        if entry.1 == "zhang_liao" && include("wei_xu") {
            entry.0 = PASS;
        }
        let sweep = entry.2 == "blade_sweep";
        let (state, events) = if entry.0 == "compare" {
            guan_comparison(&pack, sweep, rank)
        } else {
            let (state, event) = if entry.0.is_empty() {
                field_scenario(&pack, entry.1, entry.2, rank, promotion)
            } else {
                scenario(&pack, entry, rank)
            };
            (state, vec![event])
        };
        let actor = match events[0] {
            BattleEvent::StrategyUsed { caster, .. } => caster,
            BattleEvent::Technique { unit, .. } => unit,
            _ => unreachable!(),
        };
        if let Some(rank) = rank {
            assert_eq!(state.mastery(&pack, actor), rank);
        }
        let skill = if sweep {
            Skill::Sweep
        } else {
            Skill::strategy(entry.2).unwrap()
        };
        // 三英的兵种技沿用策略编号归档，兼容离线分镜与试听索引。
        let clip_id = if skill.general().is_some() && !skill.is_sundering() {
            entry.1
        } else {
            entry.2
        };
        let impact = skill.contact();
        let (wind, release, recover) = skill
            .general()
            .map_or((impact * 0.32, skill.launch(), impact + 0.41), |g| {
                (g.wind, g.release, g.recover)
            });
        let mut screen = BattleScreen::new(pack.clone(), state, true, ctx.gfx.size());
        let tile = [54., 76., 64., 66., 79., 82., 76., 76., 79., 77.]
            .get(index)
            .copied()
            .unwrap_or(if skill.is_rockfall() {
                57.
            } else if skill.is_sundering() || sweep {
                64.
            } else {
                67.
            });
        let tile = if promotion.is_some_and(|p| p.tier >= 3) {
            59.
        } else {
            tile
        };
        screen.map.tile = tile;
        screen.camera = Camera::new(Rect::new(0., 0., 640., 360.), Vec2::splat(tile * 15.), tile);
        screen.camera.snap_to(Pos::new(7, 7));
        if skill.is_rockfall() {
            screen.camera.pan(vec2(-tile * 0.35, -tile * 0.46));
        }
        if index == 1 {
            screen.camera.pan(vec2(-tile * 0.5, 0.));
        }
        screen.scene.enhanced = true;
        let fx = BTreeMap::new();
        let mut cues = Vec::new();
        let mut title = if sweep {
            "青龙偃月刀   ·   横扫".to_string()
        } else {
            format!(
                "{}   ·   {}",
                screen.state.units[actor].name, pack.strategies[entry.2].name
            )
        };
        let suffix = if let Some(Promotion { tier, second }) = promotion {
            title.push_str(["   一阶", "   二阶", "   三阶", "   四阶"][tier as usize - 1]);
            format!("-t{tier}{}", if second { "b" } else { "" })
        } else if let Some(rank) = rank {
            title.push_str(["   一阶", "   二阶", "   三阶", "   四阶", "   五阶"][rank]);
            format!("-r{}", rank + 1)
        } else {
            String::new()
        };
        let mut shots = 0;
        let mut preview_frames = Vec::new();
        let mut preview_sounds = Vec::new();
        let sound_preview = contact_sheet && raw.is_none();
        let marks = if contact_sheet && sweep {
            vec![impact - 0.052, impact + 0.15, impact + 0.34, impact + 0.56]
        } else if contact_sheet && promotion.is_some_and(|p| p.tier >= 3) {
            vec![
                release * 0.57,
                impact - 0.074,
                impact + 0.039,
                impact + 0.18,
            ]
        } else if contact_sheet && skill.is_rising_dragon() {
            vec![
                impact - 0.115,
                impact + 0.056,
                impact + 0.31,
                impact + 0.514,
            ]
        } else if contact_sheet && skill.is_flying_dragon() {
            vec![
                impact - 0.19,
                impact - 0.079,
                impact + 0.036,
                impact + 0.218,
            ]
        } else if contact_sheet && entry.2 == "rally_army" {
            vec![impact - 0.22, impact - 0.013, impact + 0.186, impact + 0.37]
        } else if contact_sheet && entry.2 == "art_orig_p150" {
            vec![
                impact - 0.11,
                impact + 0.068,
                impact + 0.246,
                impact + 0.448,
            ]
        } else if contact_sheet && entry.2 == "art_zhou_yu" {
            vec![
                impact - 0.239,
                impact - 0.119,
                impact + 0.049,
                impact + 0.244,
            ]
        } else if contact_sheet && skill.is_hellfire() {
            vec![impact - 0.115, impact + 0.07, impact + 0.182, impact + 0.30]
        } else if contact_sheet && skill.is_disguise() {
            vec![impact - 0.31, impact - 0.117, impact + 0.054, impact + 0.26]
        } else if contact_sheet && skill.is_rockfall() {
            vec![
                impact - 0.18,
                impact - 0.053,
                impact + 0.054,
                impact + 0.184,
            ]
        } else if contact_sheet && skill.is_sundering() {
            // 取瞳光最亮处和落刃途中，出刀瞬间的墨痕已经退去。
            vec![
                0.56,
                release + (impact - release) * 0.8,
                impact + 0.055,
                impact + 0.18,
            ]
        } else if contact_sheet {
            vec![wind, release, impact + 0.054, impact + 0.184]
        } else {
            vec![wind, release, impact + 0.044]
        };
        let mut ids = screen
            .scene
            .views
            .iter()
            .enumerate()
            .filter(|(_, v)| v.visible && v.tile().y > 0)
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        ids.sort_by_key(|&i| screen.scene.views[i].tile().y);
        for n in 0..(skill.life() * 60.).ceil() as usize + 80 {
            if n == 36 {
                screen
                    .events
                    .push(anim::plan(&events, &screen.state, &pack, &fx));
            }
            let dt = screen.scene.motion_dt(1. / 60.);
            screen.scene.breathe(dt);
            screen.scene.tick(dt);
            screen
                .events
                .update(dt, false, &mut screen.scene, &fx, &mut cues);
            for cue in cues.drain(..) {
                if let Cue::Sfx(k) = cue {
                    if sound_preview {
                        preview_sounds.push(format!("{}={k}", n.saturating_sub(36)));
                    } else {
                        eprintln!("录音点 {frame} {k}");
                    }
                }
            }
            screen.camera.set_shake(screen.scene.shake_offset());
            let t = screen.scene.techniques.first().map_or(0., |e| e.age);
            ctx.time += 1. / 60.;
            let snapshot = shots < marks.len() && t >= marks[shots];
            // 分镜只保留四张画面。试听时间仍逐帧推进，命中停顿期间保持同一动作格。
            if sound_preview {
                if n >= 36 && !screen.events.is_idle() {
                    preview_frames
                        .push(officer.cast_frame(skill, screen.scene.views[actor].pose_time));
                }
                if !snapshot {
                    continue;
                }
            }
            ctx.gfx.canvas.begin();
            let gold = Color::from_hex(0xe8bf77);
            let ivory = Color::from_hex(0xffe7b6);
            clear_background(Color::from_hex(0x0e191e));
            for row in 0..180 {
                let v = (row as f32 - 92.) / 90.;
                let strength = (1. - v * v).max(0.);
                draw_rectangle(
                    0.,
                    row as f32 * 2.,
                    640.,
                    2.,
                    Color::new(
                        0.038 + 0.065 * strength,
                        0.07 + 0.149 * strength,
                        0.094 + 0.147 * strength,
                        1.,
                    ),
                );
            }
            for j in 0..15 {
                let at = screen.camera.tile_screen(Pos::new(j, j));
                let line = Color::new(0.62, 0.79, 0.74, 0.085);
                draw_line(at.x, 49., at.x, 307., 0.55, line);
                if (49.0..307.).contains(&at.y) {
                    draw_line(0., at.y, 640., at.y, 0.55, line);
                }
            }
            for y in [45., 310.] {
                draw_line(23., y, 617., y, 0.68, gold);
                for x in [23., 617.] {
                    draw_poly(x, y, 4, 2.6, 0., gold);
                }
            }
            let label = |text: &str, x: f32, y: f32, style: TextStyle| {
                ctx.gfx
                    .text_aligned(text, x - 115., y, 230., Align::Center, style.shadow(BLACK));
            };
            label(&title, 320., 14., TextStyle::main(ivory));
            label(
                &if promotion.is_some() {
                    "三英转职演武".to_string()
                } else {
                    format!("名将演武   /   {number:02}")
                },
                100.,
                18.,
                TextStyle::small(gold),
            );
            label(
                if promotion.is_some() {
                    &pack.class(&screen.state.units[actor].class).unwrap().name
                } else {
                    [
                        "环形剑气",
                        "两翼夹击",
                        "九宫军令",
                        "十字戟阵",
                        "两面夹击",
                        "双箭追击",
                        "飞书劝降",
                        "换马驰援",
                        "骑兵突击",
                        "救治伤兵",
                    ]
                    .get(index)
                    .copied()
                    .unwrap_or(if sweep {
                        "普攻溅射"
                    } else if skill.is_sundering() {
                        "十字群伤"
                    } else if skill.general().is_some() {
                        "武将专属"
                    } else {
                        "奇门计策"
                    })
                },
                556.,
                18.,
                TextStyle::small(gold),
            );
            screen.prepare_lights(ctx);
            screen.draw_casts(ctx, true);
            for &i in &ids {
                let v = &screen.scene.views[i];
                let pos = screen
                    .camera
                    .map_to_screen(v.pos + v.offset - Vec2::Y * v.lift);
                draw_ellipse(
                    pos.x + tile * 0.5,
                    pos.y + tile,
                    tile * 0.4,
                    5.,
                    0.,
                    Color::new(0., 0., 0., 0.4),
                );
                if !screen.native_officer(i).is_some_and(|h| {
                    let tier = if i == actor {
                        promotion.map_or(1, |p| p.tier)
                    } else {
                        1
                    };
                    screen.draw_officer(ctx, i, h, tier, pos, WHITE, screen.faces_left(v), 0.)
                }) {
                    let tex = ctx
                        .media
                        .texture(&troops::sheet("heavy_cavalry", Side::Enemy).unwrap())
                        .unwrap();
                    let horse = troops::Soldier {
                        view: v,
                        feet: pos + vec2(tile * 0.5, tile),
                        tile,
                        tint: WHITE,
                        id: i,
                        promoted: true,
                        lean: 0.,
                        left: screen.faces_left(v),
                    };
                    assert!(horse.draw("heavy_cavalry", &tex, ctx.gfx.unit_light.as_ref()));
                }
            }
            // 出手点从演武当前兵阶的整身原画取样。
            screen.draw_casts_for(ctx, false, |i| {
                screen.native_officer(i).and_then(|h| screen.cast_tip(i, h))
            });
            for f in &screen.scene.floats {
                hud::draw_float(&ctx.gfx, screen.float_screen(f), tile, f);
            }
            let stage = if n < 36 {
                0
            } else if t == 0. || t >= recover {
                4
            } else if t >= impact {
                3
            } else if t >= release {
                2
            } else {
                1
            };
            for (i, name) in ["列阵", "蓄势", "出手", "命中", "收招"].iter().enumerate() {
                let x = 108. + i as f32 * 106.;
                label(
                    name,
                    x,
                    327.,
                    TextStyle::small(if i == stage {
                        ivory
                    } else {
                        Color::from_hex(0x87a29f)
                    }),
                );
                if stage == i {
                    draw_line(x - 17., 346., x + 17., 346., 1.35, gold);
                }
            }
            ctx.gfx.canvas.present(BLACK);

            if raw.is_some() || snapshot {
                let im = get_screen_data();
                if frame == 0 {
                    eprintln!("画幅 {}x{}", im.width, im.height);
                }
                if let Some(f) = raw.as_mut() {
                    f.write_all(&im.bytes).unwrap();
                }
                if snapshot {
                    let small;
                    let im = if contact_sheet {
                        let (w, h) = (im.width as usize, im.height as usize);
                        let mut bytes = Vec::with_capacity(640 * 360 * 4);
                        for y in 0..360 {
                            for x in 0..640 {
                                // 四个象限各取一个样本，保留细剑、弓弦和飘字的边缘。
                                let mut sum = [0u16; 4];
                                for dy in [1, 3] {
                                    for dx in [1, 3] {
                                        let j = (((4 * y + dy) * h / 1440) * w
                                            + (4 * x + dx) * w / 2560)
                                            * 4;
                                        for (s, v) in sum.iter_mut().zip(&im.bytes[j..j + 4]) {
                                            *s += u16::from(*v);
                                        }
                                    }
                                }
                                bytes.extend(sum.map(|s| ((s + 2) / 4) as u8));
                            }
                        }
                        small = macroquad::texture::Image {
                            bytes,
                            width: 640,
                            height: 360,
                        };
                        &small
                    } else {
                        &im
                    };
                    im.export_png(
                        out.join(format!("{}{suffix}-{}.png", clip_id, shots))
                            .to_str()
                            .unwrap(),
                    );
                    shots += 1;
                }
            }
            frame += 1;
            next_frame().await;
        }
        if sound_preview {
            let key = clip_id;
            eprintln!(
                "试听 {key}{suffix} {} {preview_frames:?}",
                preview_sounds.join(",")
            );
        }
        assert!(screen.events.is_idle() && shots == marks.len());
    }
    eprintln!("名将演武完成 {frame} 帧");
}

#[cfg(test)]
mod tests {
    use super::*;
    use hero_core::pack::DirSource;
    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn guan_yu_sundering_hits_the_cross_and_sweep_also_hits_the_diagonal() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let pack = Pack::load(&DirSource { root }).unwrap();
        for rank in [Some(0), Some(4)] {
            let (before, sweep) = guan_comparison(&pack, true, rank);
            let (same, strike) = guan_comparison(&pack, false, rank);
            assert_eq!(before, same);
            let target = before.find_unit("feng_ji").unwrap();
            assert!(matches!(
                sweep[0],
                BattleEvent::Technique { sweep: true, .. }
            ));
            assert_eq!(sweep.len(), 6);
            assert!(sweep[1..]
                .iter()
                .all(|e| matches!(e, BattleEvent::Strike { damage, .. } if *damage > 0)));
            assert!(
                matches!(&strike[..], [BattleEvent::StrategyUsed { hits, .. }]
                if hits.len() == 4 && hits[0].unit == target
                && hits.iter().all(|h| h.damage > 0 && before.units[h.unit].pos.manhattan(before.units[target].pos) <= 1))
            );
        }
    }

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn every_field_officer_and_learned_spell_plays_a_real_cast() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let pack = Pack::load(&DirSource { root: root.clone() }).unwrap();
        let mut count = 0;
        for a in pack.officers.values().filter(|a| a.name != "？？？") {
            let mut sheets = vec![];
            officers::Officer::find(Some(&a.id))
                .unwrap_or_else(|| panic!("{}", a.name))
                .preload(&mut sheets);
            assert!(
                sheets
                    .iter()
                    .all(|k| root.join(format!("gfx/{k}.png")).is_file()),
                "{}",
                a.name
            );
        }
        for s in pack.strategies.values() {
            let who = if let Some(a) = &s.signature {
                if CASTS.iter().any(|v| v.1 == a.officer) {
                    continue;
                }
                let g = Skill::strategy(&s.id).unwrap().general().unwrap();
                assert_eq!(g.officer, a.officer);
                for k in g.sounds {
                    assert!(root.join(format!("sfx/{k}.wav")).is_file());
                }
                &a.officer
            } else {
                spell_caster(&pack, &s.id)
            };
            let (state, e) = field_scenario(&pack, who, &s.id, Some(4), None);
            let BattleEvent::StrategyUsed { caster, hits, .. } = &e else {
                unreachable!()
            };
            assert!(!hits.is_empty());
            let fx = BTreeMap::new();
            for dt in [1. / 60., 4.] {
                let mut scene = Scene::new(&state);
                let mut player = EventPlayer::default();
                player.push(anim::plan(std::slice::from_ref(&e), &state, &pack, &fx));
                let mut cues = vec![];
                for n in 0..200 {
                    scene.tick(dt);
                    player.update(dt, false, &mut scene, &fx, &mut cues);
                    if n == 0 && dt < 1. {
                        assert_eq!(scene.views[*caster].special, Skill::strategy(&s.id));
                    }
                    if player.is_idle() {
                        break;
                    }
                }
                assert!(
                    player.is_idle() && scene.views[*caster].special.is_none(),
                    "{}",
                    s.name
                );
                for h in hits {
                    assert_eq!(
                        scene.views[h.unit].hp as i32,
                        (state.units[h.unit].hp + h.healed - h.damage)
                            .clamp(0, state.units[h.unit].max_hp),
                        "{}",
                        s.name
                    );
                }
            }
            count += 1;
        }
        assert_eq!(count + CASTS.len(), pack.strategies.len());
    }
    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn spell_audio_follows_release_and_effective_contact_once_even_on_fast_forward() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let pack = Pack::load(&DirSource { root: root.clone() }).unwrap();
        for s in pack.strategies.values() {
            let skill = Skill::strategy(&s.id).unwrap();
            let g = skill.general();
            let Some(keys) = skill.spell_sounds().or_else(|| g.map(|v| v.sounds)) else {
                assert!(matches!(skill, Skill::Sweep | Skill::Spear));
                continue;
            };
            for key in keys {
                assert!(root.join(format!("sfx/{key}.wav")).is_file(), "{key}");
            }
            let (state, event) = if let Some(entry) = CASTS.iter().find(|row| row.2 == s.id) {
                scenario(&pack, *entry, None)
            } else {
                let officer = g.map_or_else(|| spell_caster(&pack, &s.id), |v| v.officer);
                field_scenario(&pack, officer, &s.id, Some(4), None)
            };
            let release = g.map_or(skill.contact() * 0.52, |v| v.sound_start());
            let recover = g.map_or(skill.life() - 0.31, |v| v.recover);
            let fx = BTreeMap::new();
            for (dt, miss) in [(1. / 60., false), (4., false), (4., true)] {
                let mut e = event.clone();
                let BattleEvent::StrategyUsed { hits, target, .. } = &mut e else {
                    unreachable!()
                };
                if miss {
                    for h in hits.iter_mut() {
                        h.success = false;
                    }
                }
                let mut scene = Scene::new(&state);
                // 范围治疗中心可能满兵。无数值变化的格子仅在附带军令时有命中声。
                use hero_core::data::Tactic;
                let command = matches!(s.tactic(), Tactic::Ward | Tactic::Breach | Tactic::Inspire)
                    || s.id == "remount";
                let arrival = hits
                    .iter()
                    .filter(|h| {
                        h.success
                            && (h.damage > 0
                                || h.healed > 0
                                || h.morale != 0
                                || h.status.is_some()
                                || command)
                    })
                    .map(|h| {
                        g.map_or(skill.contact(), |v| {
                            v.arrival(
                                scene.views[h.unit]
                                    .pos
                                    .distance(vec2(target.x as f32, target.y as f32)),
                            )
                        })
                    })
                    .fold(f32::INFINITY, f32::min);
                let mut player = EventPlayer::default();
                player.push(anim::plan(&[e], &state, &pack, &fx));
                let mut actual = vec![];
                let mut time = 0.;
                for _ in 0..240 {
                    let step = scene.motion_dt(dt);
                    time += step;
                    scene.tick(step);
                    let mut cues = vec![];
                    player.update(step, false, &mut scene, &fx, &mut cues);
                    for cue in cues {
                        if let Cue::Sfx(key) = cue {
                            if key != "armor_fall" {
                                actual.push((key, time));
                            }
                        }
                    }
                    if player.is_idle() {
                        break;
                    }
                }
                let expected = [0., release, arrival, recover]
                    .into_iter()
                    .zip(keys)
                    .filter(|(t, _)| t.is_finite())
                    .collect::<Vec<_>>();
                assert_eq!(
                    actual.len(),
                    expected.len(),
                    "{} {actual:?} {expected:?}",
                    s.id
                );
                for ((key, at), (t, want)) in actual.into_iter().zip(expected) {
                    assert_eq!(key, want, "{}", s.id);
                    assert!(
                        at >= t - 0.0001 && at <= t + dt + 0.0001,
                        "{} {key} {at} {t}",
                        s.id
                    );
                }
            }
        }
    }

    #[test]
    fn tactic_sounds_distinguish_weapons_elements_and_support() {
        for (id, cast, hit) in [
            ("art_zhuge_liang", "array_open", "array_heal"),
            ("art_huang_zhong", "arrow_loose", "arrow_bite"),
            ("art_zhao_yun", "dragon_thrust", "dragon_strike"),
            ("art_zhou_yu", "fire_spark", "fire_roar"),
            ("art_pang_tong", "hex_cast", "chain_bind"),
            ("art_sima_yi", "hex_cast", "hex_bind"),
            ("rockfall", "stone_drop", "stone_crush"),
            ("landslide", "stone_drop", "rock_slide"),
            ("scorch", "fire_spark", "fire_burst"),
            ("whirlpool", "wave_surge", "whirlpool"),
            ("kind_heal", "seal_cast", "restore"),
        ] {
            let skill = Skill::strategy(id).unwrap();
            let keys = skill
                .spell_sounds()
                .unwrap_or_else(|| skill.general().unwrap().sounds);
            assert_eq!(keys[1..3], [cast, hit], "{id}");
        }
    }

    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn general_timeline_matches_actual_combat_in_both_directions_and_on_fast_forward() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.dev/play/base");
        let pack = Pack::load(&DirSource { root: root.clone() }).unwrap();
        let fx = BTreeMap::new();
        for entry in CASTS {
            let (s, e) = scenario(&pack, entry, None);
            let BattleEvent::StrategyUsed {
                caster,
                target,
                hits,
                ..
            } = &e
            else {
                unreachable!()
            };
            assert_eq!(
                hits.len(),
                if matches!(entry.1, "zhang_he" | "li_su") || entry.0 == PASS {
                    1
                } else {
                    3
                }
            );
            let skill = Skill::strategy(entry.2).unwrap();
            let g = skill.general().unwrap();
            assert_eq!(g.officer, entry.1);
            for key in g.sounds {
                assert!(root.join(format!("sfx/{key}.wav")).is_file());
            }
            for dt in [1. / 60., 0.19, 1.17, 3.5] {
                let mut scene = Scene::new(&s);
                let initial = scene.clone();
                let mut events = EventPlayer::default();
                events.push(anim::plan(std::slice::from_ref(&e), &s, &pack, &fx));
                let mut cues = Vec::new();
                let mut t = 0.;
                let mut frames = 0;
                let mut numbers = 0;
                while !events.is_idle() {
                    let step = scene.motion_dt(dt);
                    t += step;
                    scene.tick(step);
                    let old = scene.floats.len();
                    events.update(step, false, &mut scene, &fx, &mut cues);
                    numbers += scene.floats.len() - old;
                    assert_eq!(scene.techniques.len(), usize::from(t < g.life));
                    let cast = &scene.views[*caster];
                    if t < g.life {
                        assert_eq!(cast.special, Some(skill));
                        assert!((cast.pose_time - t).abs() < 1e-4);
                        assert!((scene.techniques[0].age - t).abs() < 1e-4);
                    }
                    for hit in hits {
                        let unit = &scene.views[hit.unit];
                        let start = &initial.views[hit.unit];
                        let d = start.pos.distance(vec2(target.x as f32, target.y as f32));
                        let at = g.arrival(d);
                        assert!(hit.damage + hit.healed > 0 && hit.success);
                        let hp = start.hp
                            + (hit.healed - hit.damage) as f32 * ((t - at) / 0.4).clamp(0., 1.);
                        assert!(
                            (unit.hp - hp).abs() < 0.01,
                            "{} t={t} hp={} expected={hp}",
                            entry.2,
                            unit.hp
                        );
                        let delta = if t >= at { hit.morale } else { 0 };
                        assert_eq!(unit.morale, (start.morale + delta).clamp(0, 100));
                    }
                    frames += 1;
                    assert!(frames < 200);
                }
                assert_eq!(scene.views[*caster].special, None);
                assert_eq!(scene.views[*caster].offset, Vec2::ZERO);
                assert_eq!(
                    numbers,
                    hits.len() + hits.iter().filter(|h| h.morale != 0).count()
                );
                let audio = cues
                    .iter()
                    .filter_map(|c| if let Cue::Sfx(k) = c { Some(*k) } else { None })
                    .collect::<Vec<_>>();
                assert_eq!(audio, g.sounds);
            }
            let mut miss = e.clone();
            if let BattleEvent::StrategyUsed { hits, .. } = &mut miss {
                if entry.2 == hero_core::battle::PEERLESS_DANCE {
                    // 虎牢关可以在预警后撤出全部目标，保留动作，跳过受击与重音。
                    hits.clear();
                }
                for h in hits {
                    h.success = false;
                    h.healed = 0;
                    h.damage = 0;
                    h.morale = 0;
                }
            }
            let mut scene = Scene::new(&s);
            let mut events = EventPlayer::default();
            events.push(anim::plan(&[miss], &s, &pack, &fx));
            let mut cues = vec![];
            events.update(3., false, &mut scene, &fx, &mut cues);
            assert!(!cues.contains(&Cue::Sfx(g.sounds[2])));
            assert!(scene.views.iter().all(|v| v.reaction.is_none()));
            if entry.2 == hero_core::battle::PEERLESS_DANCE {
                assert!(scene.floats.is_empty());
                assert!(cues.contains(&Cue::Sfx(g.sounds[3])));
                assert!(scene.caption.as_ref().unwrap().text.ends_with("落空"));
            }
        }
    }
}
