//! 序章后军阶、进阶计策和战场军令。只从实际战役阶段推导，不按重试次数累积。
use super::{BattleEvent, BattleState, StrategyHit, Unit, UnitId};
use crate::{
    battledef::Side,
    career,
    data::{StatusKind, StrategyDef, Tactic},
    pack::Pack,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct Orders {
    attack_until: u32,
    ward_until: u32,
    breach_until: u32,
    #[serde(default)]
    pub(super) sundering_turn: Option<u32>,
}

impl StrategyDef {
    pub fn tactic(&self) -> Tactic {
        self.signature
            .as_ref()
            .map_or(Tactic::Standard, |a| a.tactic)
    }
}

// 仅剧情友军、敌军随战役升阶。我军必须在军帐消耗道具或激发试炼。
pub(super) fn evolve(pack: &Pack, u: &mut Unit, rank: u32) -> bool {
    let old = &pack.classes[&u.class];
    if u.side == Side::Player
        || career::Line::of(&u.class).is_some()
        || u.officer
            .as_deref()
            .and_then(|id| pack.officer(id))
            .is_some_and(|o| o.fixed_class)
    {
        return false;
    }
    let steps = match u.side {
        _ if u.commander => [7, 25, 43],
        _ if u.battle_officer(pack).is_some() => [10, 29, 46],
        _ => [13, 34, 50],
    };
    let target = 1 + steps.iter().take_while(|&&r| rank >= r).count();
    if target <= old.tier as usize {
        return false;
    }
    let key = if let Some(line) = career::REGULAR
        .iter()
        .find(|l| l.contains(&old.id.as_str()))
    {
        line[target - 1].to_string()
    } else {
        format!("{}_{target}", old.family)
    };
    if !pack.class(&key).is_some_and(|c| {
        c.family == old.family && c.move_type == old.move_type && c.tier as usize == target
    }) {
        return false;
    }
    u.class = key;
    true
}

impl BattleState {
    // 旧存档没有记录山寨次序，回退到该战役的基础序位。
    pub fn mastery(&self, pack: &Pack, id: UnitId) -> usize {
        if self.units[id].battle_officer(pack).is_none() {
            return 0;
        }
        let rank = self.front_rank.max(
            pack.battles
                .get(&self.battle_id)
                .and_then(|b| b.front)
                .map_or(0, |f| u32::from(f.rank)),
        );
        [13, 27, 42].iter().filter(|&&r| rank >= r).count()
            + usize::from(self.returning_officers.contains(&id))
    }

    pub fn skill_title(&self, pack: &Pack, id: UnitId, s: &StrategyDef) -> String {
        let rank = self.mastery(pack, id);
        if rank > 0
            && (s.signature.is_some()
                || matches!(
                    s.id.as_str(),
                    "crescent" | "pierce" | "kind_heal" | "rally_army"
                ))
        {
            format!("{}·{}", s.name, ["", "二", "三", "四", "五"][rank])
        } else {
            s.name.clone()
        }
    }

    /// 军阶传授的补充招式与兵种原有列表取并集，法师保留全部等级习得法术。
    pub fn field_strategies(&self, pack: &Pack, id: UnitId) -> Vec<String> {
        let u = &self.units[id];
        let mut known = pack.known_strategies(&u.class, u.level);
        let rank = self.mastery(pack, id);
        if rank == 0 {
            return known;
        }
        let extras = match self.class_of(pack, id).family.as_str() {
            "sorcerer" => ["aid", "resupply", "relief", "inspire"],
            "supply" => ["cheer", "cure", "great_cheer", "revive"],
            "band" => ["aid", "nurse", "great_aid", "cure"],
            "cavalry" => ["false_report", "cheer", "great_encourage", "great_cheer"],
            "archer" => ["harass", "great_whirlpool", "great_torrent", "false_troops"],
            "infantry" => ["provoke", "rockfall", "great_rockfall", "intimidate"],
            "bandit" => ["provoke", "scorch", "intimidate", "great_scorch"],
            "martial" => ["harass", "provoke", "great_encourage", "intimidate"],
            "beast" => ["aid", "rockfall", "great_rockfall", "landslide"],
            "tribe" => ["aid", "scorch", "great_scorch", "fire_dragon"],
            _ => return known,
        };
        for extra in &extras[..rank] {
            if pack.strategy(extra).is_some_and(|s| s.signature.is_none())
                && !known.iter().any(|s| s == extra)
            {
                known.push(extra.to_string());
            }
        }
        known
    }

    /// 预览、AI 估值和实际命中共用同一加成。计伤的基础值不替换智力、雨天或地形项。
    pub(super) fn field_power(
        &self,
        pack: &Pack,
        id: UnitId,
        s: &StrategyDef,
        target: UnitId,
        base: i32,
    ) -> i32 {
        use Tactic::*;
        let c = &self.units[id];
        let t = &self.units[target];
        let rank = self.mastery(pack, id) as i32;
        let terrain = |u: &Unit| self.terrain_at(pack, u.pos).map_or("", |v| v.id.as_str());
        let around = |u: &Unit| {
            self.units
                .iter()
                .filter(|v| {
                    v.is_active()
                        && v.id != u.id
                        && !v.side.is_hostile(u.side)
                        && v.pos.chebyshev(u.pos) <= 1
                })
                .count()
        };
        let family = &self.class_of(pack, target).family;
        let bonus = match s.tactic() {
            Doubt if t.morale < 70 => 25,
            Cavalry if family == "cavalry" => 25,
            Opener if t.hp == t.max_hp => 20,
            Flank
                if self.units.iter().any(|v| {
                    v.id != id
                        && v.is_active()
                        && !v.side.is_hostile(c.side)
                        && v.pos.chebyshev(t.pos) == 1
                }) =>
            {
                18
            }
            Rally if t.hp <= t.max_hp / 2 => 30,
            Wrath => ((c.max_hp - c.hp) as i64 * 45 / i64::from(c.max_hp.max(1))) as i32,
            Insight if t.int >= 80 => 30,
            Fire if matches!(terrain(t), "forest" | "grass") => 25,
            Cluster => (around(t).min(4) * 8) as i32,
            Steady if !c.moved => 20,
            Charge if c.moved => 20,
            Guard
                if self.units.iter().any(|v| {
                    v.is_active()
                        && v.id != c.id
                        && (v.commander || v.lord)
                        && !v.side.is_hostile(c.side)
                        && v.pos.chebyshev(c.pos) <= 2
                }) =>
            {
                25
            }
            Hunt if matches!(family.as_str(), "archer" | "supply" | "beast") => 22,
            River
                if [terrain(c), terrain(t)]
                    .iter()
                    .any(|v| matches!(*v, "river" | "bridge" | "flood")) =>
            {
                25
            }
            Lone if around(c) == 0 => 25,
            Siege
                if matches!(
                    terrain(t),
                    "gate" | "castle" | "fort" | "village" | "barracks"
                ) =>
            {
                22
            }
            Wounded if t.hp < t.max_hp => 18,
            Valor if t.strength >= 80 => 20,
            Forest if terrain(c) == "forest" || terrain(t) == "forest" => 24,
            Hill if terrain(c) == "mountain" || terrain(t) == "mountain" => 24,
            _ => 0,
        };
        (i64::from(base) * (100 + bonus + rank * 8) as i64 / 100).clamp(0, i32::MAX as i64) as i32
    }

    pub(super) fn ordered_power(&self, id: UnitId, base: i32, attack: bool) -> i32 {
        let Some(o) = self.orders.get(&id) else {
            return base;
        };
        let n = if attack {
            i64::from(o.attack_until >= self.turn)
        } else {
            i64::from(o.ward_until >= self.turn) - i64::from(o.breach_until >= self.turn)
        };
        (i64::from(base) * (100 + 15 * n) / 100).min(i32::MAX as i64) as i32
    }

    pub(super) fn order_value(&self, s: &StrategyDef, id: UnitId) -> i64 {
        use Tactic::*;
        let u = &self.units[id];
        match s.tactic() {
            Cleanse if u.has_status(StatusKind::Confused) => i64::from(u.max_hp / 3),
            Focus => i64::from((u.max_mp - u.mp).clamp(0, 8)) * 20,
            Ward | Inspire | March if u.hp < u.max_hp => i64::from(u.level) + 20,
            _ => 0,
        }
    }

    pub(super) fn issue_orders(
        &mut self,
        id: UnitId,
        s: &StrategyDef,
        hits: &[StrategyHit],
        ev: &mut Vec<BattleEvent>,
    ) {
        use Tactic::*;
        let mut fast = Vec::new();
        for h in hits.iter().filter(|h| h.success) {
            let i = h.unit;
            let u = &mut self.units[i];
            if s.tactic() == Swift {
                fast.push(id);
            }
            if u.hp == 0 {
                continue;
            }
            match s.tactic() {
                March => fast.push(i),
                Ward => self.orders.entry(i).or_default().ward_until = self.turn + 1,
                Breach => self.orders.entry(i).or_default().breach_until = self.turn + 1,
                Inspire => self.orders.entry(i).or_default().attack_until = self.turn + 1,
                Cleanse if u.has_status(StatusKind::Confused) => {
                    u.statuses.retain(|s| s.status != StatusKind::Confused);
                    ev.push(BattleEvent::StatusExpired {
                        unit: i,
                        status: StatusKind::Confused,
                    });
                }
                Focus if u.mp < u.max_mp => {
                    let mp = (u.max_mp - u.mp).min(8);
                    u.mp += mp;
                    ev.push(BattleEvent::Regenerated {
                        unit: i,
                        hp: 0,
                        mp,
                        morale: 0,
                    });
                }
                _ => {}
            }
        }
        if !fast.is_empty() {
            fast.dedup();
            for &i in &fast {
                self.fresh_horses.insert(i, self.turn + 1);
            }
            ev.push(BattleEvent::FreshHorses { units: fast });
        }
    }
}
