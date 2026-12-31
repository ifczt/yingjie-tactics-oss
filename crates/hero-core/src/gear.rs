//! 强化物品沿用原装备槽和库存。每一件的真实品阶编码进物品 ID，不给武将写永久加成。
use crate::{
    battle::{BattleEvent, BattleState, UnitState},
    battledef::Side,
    walking::City,
};
use crate::{
    campaign::CampaignState,
    data::{Id, ItemDef, ItemKind},
    pack::Pack,
};
use std::collections::BTreeMap;
pub const STEPS: [(u32, i64); 4] = [(10, 350), (30, 650), (90, 1000), (120, 1500)];
pub const IRON: &str = "smith_iron";
pub const STEEL: &str = "smith_steel";
pub const SOUL: &str = "smith_souls";
const PENDING: &str = "battle_smith_";
const TRIALS: [(&str, &str, &str, i64); 3] = [
    ("guan_yu", "green_dragon_blade", "武圣断岳命中敌军", 3),
    ("zhang_fei", "serpent_spear", "破阵暴击或丈八破阵命中", 5),
    ("liu_bei", "twin_swords", "仁心或鼓舞为他人恢复兵力", 6),
];
/// 仅处理中文主线明确定义在初始武器槽中的三件名器。其他剧本沿用各自的规则。
pub(crate) fn starter_weapon<'a>(p: &'a Pack, hero: &str) -> Option<&'a str> {
    p.item("camp_coat")?;
    let key = p.officer(hero)?.equip.weapon.as_deref()?;
    (p.campaign.starting_officers.iter().any(|id| id == hero)
        && TRIALS
            .iter()
            .any(|&(id, item, ..)| id == hero && item == key)
        && p.item(key)?.kind == ItemKind::Weapon)
        .then_some(key)
}

impl crate::save::SaveGame {
    /// 旧主线把专武设为初铸奖励。仅在继续游戏时修复，不改存档文件或重算已结算的行动。
    pub fn restore_starter_weapons(&mut self, p: &Pack) {
        let c = &mut self.campaign;
        for (hero, _, ..) in TRIALS {
            let Some(key) = starter_weapon(p, hero) else {
                continue;
            };
            if c.owns_base(key) || c.flag(&format!("crafted_{key}")) > 0 {
                continue;
            }
            let Some(owner) = c.officer(hero) else {
                continue;
            };
            let live = self.battle.as_mut().filter(|_| !owner.away).and_then(|b| {
                b.units
                    .iter_mut()
                    .find(|u| u.side == Side::Player && u.officer.as_deref() == Some(hero))
            });
            if owner.equip.weapon.is_some()
                || live.as_ref().is_some_and(|u| u.equip.weapon.is_some())
            {
                // 尊重玩家已选择的武器。军团库存是战后保留的版本。
                c.add_item(key, 1);
                if let Some(b) = self.battle.as_mut() {
                    b.inventory.insert(key.into(), 1);
                }
            } else {
                c.officer_mut(hero).unwrap().equip.weapon = Some(key.into());
                // 战果会将我方武将的装备写回军团，战中读档时两个位置须同步。
                if let Some(u) = live {
                    u.equip.weapon = Some(key.into());
                }
            }
        }
    }
}

pub fn shop_wins(id: &str) -> usize {
    match id {
        "camp_bronze_sword" => 3,
        "camp_scale" => 4,
        "camp_courser" => 6,
        _ => 0,
    }
}
/// 军需铺使用同一份主线物品定义，不出售专武或成品强化装备。
pub fn stock(pack: &Pack) -> Vec<Id> {
    let mut items = pack
        .items
        .values()
        .filter(|i| {
            i.price > 0
                && ((i.id.starts_with("camp_") && i.kind != ItemKind::Consumable)
                    || crate::career::TIGERS.contains(&i.id.as_str())
                    || (pack.item(crate::career::TIGERS[0]).is_some()
                        && i.effects
                            .iter()
                            .any(|e| matches!(e, crate::data::Effect::ChangeClass { .. }))))
        })
        .collect::<Vec<_>>();
    items.sort_by_key(|i| {
        (
            match i.kind {
                ItemKind::Weapon => 0,
                ItemKind::Armor => 1,
                ItemKind::Accessory => 2,
                ItemKind::Consumable if crate::career::TIGERS.contains(&i.id.as_str()) => 3,
                ItemKind::Consumable => 4,
            },
            i.price,
        )
    });
    items.into_iter().map(|i| i.id.clone()).collect()
}
pub fn quality(id: &str) -> (&str, usize) {
    id.rsplit_once("_forge")
        .and_then(|(k, v)| {
            v.parse::<usize>()
                .ok()
                .filter(|n| (1..=STEPS.len()).contains(n))
                .map(|n| (k, n))
        })
        .unwrap_or((id, 0))
}
// 下标为物品品阶。攻击一栏是在武器原有攻击倍率上累计增加的百分点。
const ATTACK_BONUS: [i32; STEPS.len() + 1] = [0, 15, 35, 60, 90];
const SWEEP_PCT: [i32; STEPS.len() + 1] = [45, 65, 85, 105, 130];
// 回马从 +2 起必定触发，后两阶改为提高反击伤害。
const COUNTER_PCT: [i32; STEPS.len() + 1] = [75, 90, 100, 100, 100];
const COUNTER_BONUS: [i32; STEPS.len() + 1] = [0, 0, 0, 25, 50];

pub fn splash(weapon: Option<&str>) -> i32 {
    match quality(weapon.unwrap_or("")) {
        ("green_dragon_blade", n) => SWEEP_PCT[n],
        _ => 0,
    }
}
pub fn counter(weapon: Option<&str>) -> Option<i32> {
    match quality(weapon.unwrap_or("")) {
        ("serpent_spear", n) => Some(COUNTER_PCT[n]),
        _ => None,
    }
}
pub fn counter_bonus(weapon: Option<&str>) -> i32 {
    match quality(weapon.unwrap_or("")) {
        ("serpent_spear", n) => COUNTER_BONUS[n],
        _ => 0,
    }
}
// 仁护。佩剑者向近旁部队提供续战能力，数值按剑阶决定。无治疗技能的武将也能使用光环。
pub fn support(weapon: Option<&str>) -> Option<i32> {
    match quality(weapon.unwrap_or("")) {
        ("twin_swords", n) => Some(n as i32),
        _ => None,
    }
}
/// 仁护光环与主动增益共用一份数值，当前佩戴者的兵种决定基础光环。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Benevolence {
    pub range: i32,
    pub regen_pct: i32,
    pub morale: i32,
    pub strategy: i32,
    pub healing_pct: i32,
    pub rally: i32,
}

pub fn benevolence(weapon: Option<&str>, class: &str) -> Option<Benevolence> {
    let n = support(weapon)?;
    let (range, h, m) = crate::career::aura(class).unwrap_or((2, 6, 8));
    Some(Benevolence {
        range,
        regen_pct: h + 3 * n,
        morale: m + 4 * n,
        strategy: 2 + n,
        healing_pct: 5 + n * 10,
        rally: 2 + n * 4,
    })
}

pub fn trait_text(id: &str) -> Option<String> {
    trait_for(id, "")
}
pub fn trait_for(id: &str, class: &str) -> Option<String> {
    if let Some(a) = benevolence(Some(id), class) {
        return Some(format!(
            "仁护　{} 格回兵 {}% · 士气 +{} · 自回 {} 策 · 治疗 +{}% · 鼓舞 +{}",
            a.range, a.regen_pct, a.morale, a.strategy, a.healing_pct, a.rally
        ));
    }
    if let Some(p) = counter(Some(id)) {
        let mut text = format!("回马　近身普攻反击率 {p}%");
        let bonus = counter_bonus(Some(id));
        if bonus > 0 {
            text.push_str(&format!(" · 反击伤害 +{bonus}%"));
        }
        return Some(text);
    }
    let p = splash(Some(id));
    (p > 0).then(|| format!("横扫　普攻向目标周围八格溅射 {p}%"))
}
pub(crate) fn expand(items: &mut BTreeMap<Id, ItemDef>) {
    let original: Vec<_> = items
        .values()
        .filter(|i| i.kind != ItemKind::Consumable && quality(&i.id).1 == 0)
        .cloned()
        .collect();
    for item in original {
        for step in 1..=STEPS.len() {
            let mut upgraded = item.clone();
            upgraded.id = format!("{}_forge{step}", item.id);
            upgraded.name = format!("{} +{step}", item.name);
            upgraded.price = 0;
            let n = step as i32;
            match item.kind {
                ItemKind::Weapon => {
                    upgraded.atk_pct = item.atk_pct.max(100).saturating_add(ATTACK_BONUS[step]);
                    // 虎纹剑等自带士气回复的武器随强化成长，普通刀剑不凭空获得此效果。
                    if item.regen_morale > 0 {
                        upgraded.regen_morale = item.regen_morale.saturating_add(4 * n);
                    }
                }
                ItemKind::Armor => upgraded.def_pct = item.def_pct.max(100) + n * 3,
                ItemKind::Accessory => {
                    upgraded.regen_morale += n * 2;
                    upgraded.regen_hp += n / 2;
                }
                _ => continue,
            }
            upgraded.desc = trait_text(&upgraded.id).unwrap_or_else(|| {
                format!("由{}强化至 +{step}，卸下后仍保留强化等级。", item.name)
            });
            items.entry(upgraded.id.clone()).or_insert(upgraded);
        }
    }
}
pub struct Forge<'a> {
    pub old: &'a ItemDef,
    pub new: &'a ItemDef,
    pub cost: i64,
    pub level: u32,
}
pub fn next<'a>(pack: &'a Pack, id: &str) -> Option<Forge<'a>> {
    let (base, n) = quality(id);
    let (level, cost) = *STEPS.get(n)?;
    let old = pack.item(id)?;
    let new = pack.item(&format!("{base}_forge{}", n + 1))?;
    (old.kind == new.kind && old.kind != ItemKind::Consumable).then_some(Forge {
        old,
        new,
        cost,
        level,
    })
}
impl CampaignState {
    pub fn owns_base(&self, key: &str) -> bool {
        self.roster
            .iter()
            .any(|o| o.equip.iter().any(|i| quality(i).0 == key))
            || self
                .inventory
                .iter()
                .any(|(i, n)| *n > 0 && quality(i).0 == key)
    }
    pub(crate) fn grant_smith_rewards(&mut self, p: &Pack, b: &BattleState) {
        if p.item("camp_coat").is_none() {
            return;
        }
        let loot = salvage(b, self.battles_won.len() + 1);
        self.add_gold(p, loot.gold);
        *self.flags.entry(IRON.into()).or_default() += loot.iron;
        *self.flags.entry(STEEL.into()).or_default() += loot.steel;
        for (hero, _, _, goal) in TRIALS {
            let amount = b
                .flags
                .get(&format!("{PENDING}{hero}"))
                .copied()
                .unwrap_or(0);
            if amount > 0 {
                let f = self.flags.entry(format!("trial_{hero}")).or_default();
                *f = (*f + amount).min(goal);
            }
        }
    }
}
pub(crate) fn pending(key: &str) -> bool {
    key.starts_with(PENDING)
}
/// 进度只暂存在战场存档。每役每人最多记三次，退场、重读和剧情同步不把它写进军团。
pub(crate) fn record(state: &mut BattleState, p: &Pack, events: &[BattleEvent]) {
    if p.item("camp_coat").is_none() {
        return;
    }
    for ev in events {
        let (id, hero) = match ev {
            BattleEvent::StrategyUsed {
                caster,
                strategy,
                hits,
                ..
            } => match strategy.as_str() {
                "crescent" if hits.iter().any(|h| h.damage > 0) => (*caster, "guan_yu"),
                "pierce" if hits.iter().any(|h| h.damage > 0) => (*caster, "zhang_fei"),
                "kind_heal" | "rally_army"
                    if hits.iter().any(|h| h.healed > 0 && h.unit != *caster) =>
                {
                    (*caster, "liu_bei")
                }
                _ => continue,
            },
            BattleEvent::Technique {
                unit, sweep: false, ..
            } => (*unit, "zhang_fei"),
            _ => continue,
        };
        let u = &state.units[id];
        if u.side == Side::Player && u.officer.as_deref() == Some(hero) {
            let n = state.flags.entry(format!("{PENDING}{hero}")).or_default();
            *n = (*n + 1).min(3);
        }
    }
}
pub struct Salvage {
    pub gold: i64,
    pub iron: i64,
    pub steel: i64,
}
pub fn salvage(b: &BattleState, win: usize) -> Salvage {
    let intact = !b
        .units
        .iter()
        .any(|u| u.side == Side::Player && u.state == UnitState::Retreated);
    let swift = b.turn_limit > 0 && b.turn.saturating_mul(2) <= b.turn_limit;
    Salvage {
        gold: 180,
        iron: 2 + i64::from(intact),
        steel: i64::from(win % 3 == 0) + i64::from(intact && swift),
    }
}
#[derive(Clone, Debug)]
pub struct Smithy {
    pub name: String,
    pub scale: &'static str,
    pub cap: usize,
}
pub fn scale(city: &str) -> (&'static str, usize) {
    match city {
        "洛阳" | "许昌" | "成都" | "邺城" => ("都城", 4),
        "襄阳" | "徐州" | "江陵" | "长沙" | "下邳" | "宛城" => ("大城", 3),
        "北平" | "北海" | "陈留" | "汝南" | "江夏" | "信都" | "西陵" | "白帝" => {
            ("郡城", 2)
        }
        _ => ("小城", 1),
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub officer: Id,
    pub previous: Option<Id>,
    pub target: Id,
    pub level: u32,
    pub souls: i64,
    pub iron: i64,
    pub steel: i64,
    pub gold: i64,
    pub tier: usize,
    pub trial: Option<(&'static str, i64)>,
}
impl Order {
    pub fn progress(&self, c: &CampaignState) -> i64 {
        c.flag(&format!("trial_{}", self.officer))
    }
    pub fn missing(&self, c: &CampaignState, smith: &Smithy) -> Option<String> {
        let Some(u) = c.officer(&self.officer).filter(|u| !u.away) else {
            return Some("武将暂时离队".into());
        };
        if self.tier > smith.cap {
            return Some(format!(
                "本城最高 +{}，需前往{}",
                smith.cap,
                match self.tier {
                    4 => "成都、许昌等都城",
                    3 => "徐州、襄阳等大城",
                    _ => "北平、北海等郡城",
                }
            ));
        }
        if let Some((_, required)) = self.trial {
            if self.progress(c) < required {
                return Some(format!("名器试炼尚差 {} 次", required - self.progress(c)));
            }
        }
        if c.flag(SOUL) < self.souls {
            return Some(format!(
                "还差 {} 个魂魄，斩将或完成第三至五关可得",
                self.souls - c.flag(SOUL)
            ));
        }
        if u.level < self.level {
            return Some(format!(
                "{} 级可锻造，还差 {} 级",
                self.level,
                self.level - u.level
            ));
        }
        if c.flag(IRON) < self.iron {
            return Some(format!("镔铁还差 {} 份", self.iron - c.flag(IRON)));
        }
        if c.flag(STEEL) < self.steel {
            return Some(format!("百炼钢还差 {} 份", self.steel - c.flag(STEEL)));
        }
        if c.gold < self.gold {
            return Some(format!("还差 {} 金", self.gold - c.gold));
        }
        None
    }
    /// 只改武将副本供面板对比，不改库存与进度。
    pub fn preview(
        &self,
        p: &Pack,
        u: &crate::campaign::OfficerState,
    ) -> crate::campaign::OfficerState {
        let mut v = u.clone();
        if let Some(i) = p.item(&self.target) {
            match i.kind {
                ItemKind::Weapon => v.equip.weapon = Some(i.id.clone()),
                ItemKind::Armor => v.equip.armor = Some(i.id.clone()),
                ItemKind::Accessory => v.equip.accessory = Some(i.id.clone()),
                _ => (),
            }
        }
        v
    }
}
pub fn trial(c: &CampaignState, officer: &str) -> Option<Order> {
    let &(_, key, label, goal) = TRIALS.iter().find(|(hero, ..)| *hero == officer)?;
    if c.owns_base(key) || c.flag(&format!("crafted_{key}")) > 0 {
        return None;
    }
    Some(Order {
        officer: officer.into(),
        previous: None,
        target: key.into(),
        level: 1,
        souls: 1,
        iron: 4,
        steel: 0,
        gold: 480,
        tier: 1,
        trial: Some((label, goal)),
    })
}
pub fn upgrade(p: &Pack, c: &CampaignState, officer: &str, expected: &str) -> Option<Order> {
    let u = c.officer(officer)?;
    if !u.equip.iter().any(|k| k == expected) {
        return None;
    }
    let step = next(p, expected)?;
    let n = quality(expected).1;
    Some(Order {
        officer: officer.into(),
        previous: Some(expected.into()),
        target: step.new.id.clone(),
        level: step.level,
        souls: [1, 2, 3, 4][n],
        iron: [4, 7, 11, 15][n],
        steel: [0, 1, 2, 3][n],
        gold: step.cost,
        tier: n + 1,
        trial: None,
    })
}
impl Smithy {
    pub fn visit(city: &City, room: &str) -> Option<Self> {
        if !matches!(room, "room 10" | "room 11")
            || !city
                .doors
                .iter()
                .any(|d| room == format!("room {}", d.room))
        {
            return None;
        }
        let (scale, cap) = scale(&city.name);
        Some(Self {
            name: city.name.clone(),
            scale,
            cap,
        })
    }
    /// 重新核对军资、兵器和当前城池，整笔成功后再替换军团状态。
    pub fn complete(&self, p: &Pack, c: &mut CampaignState, order: &Order) -> Result<(), String> {
        let id = &order.officer;
        let current = match &order.previous {
            None => trial(c, id),
            Some(old) => upgrade(p, c, id, old),
        };
        if current.as_ref() != Some(order) {
            return Err("装备或任务已经变动，请重新选择".into());
        }
        if let Some(msg) = order.missing(c, self) {
            return Err(msg);
        }
        let mut next = c.clone();
        next.add_item(&order.target, 1);
        next.equip(p, id, &order.target)
            .map_err(|_| "该武将无法使用此装备")?;
        if let Some(old) = &order.previous {
            next.remove_item(old).map_err(|_| "原装备已变更")?;
        } else {
            next.flags.insert(format!("crafted_{}", order.target), 1);
        }
        next.add_gold(p, -order.gold);
        *next.flags.entry(SOUL.into()).or_default() -= order.souls;
        *next.flags.entry(IRON.into()).or_default() -= order.iron;
        *next.flags.entry(STEEL.into()).or_default() -= order.steel;
        *c = next;
        Ok(())
    }
}
