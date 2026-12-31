//! Physical attacks and counters (RULES.md §4), experience and levels (§7), retreat (§11),
//! and the per-unit action validation shared by every command.

use super::stats::{max_hp, max_mp};
use super::{
    ActionError, AttackForecast, BattleEvent, BattleState, CounterForecast, UnitId, UnitState,
};
use crate::battledef::Side;
use crate::data::{GameRules, StatusKind};
use crate::geom::{Dir, Pos};
use crate::pack::Pack;
use crate::{career, gear};

/// Physical damage: `max(1, (ATK - DEF * affinity / 100 / 2) * (100 - terrain) / 100)`.
pub(super) fn hit_damage(atk: i32, def: i32, affinity: i32, terrain_defense: i32) -> i32 {
    let def_eff = def as i64 * affinity as i64 / 100;
    let raw = (atk as i64 - def_eff / 2) * (100 - terrain_defense as i64) / 100;
    raw.clamp(1, i32::MAX as i64) as i32
}

/// Joint attack bonus per joining unit and its cap, in percent (D25).
pub(super) const JOINT_ATTACK_STEP: i32 = 10;
pub(super) const JOINT_ATTACK_MAX: i32 = 30;

/// `damage` raised by `pct` percent (rounded down), at least 1.
pub(super) fn with_joint_attack(damage: i32, pct: i32) -> i32 {
    if pct <= 0 {
        return damage;
    }
    (damage as i64 * (100 + pct as i64) / 100).clamp(1, i32::MAX as i64) as i32
}

/// Morale lost when taking `damage`: `ceil(damage * pct / max_hp)`.
pub(super) fn morale_loss(rules: &GameRules, damage: i32, max_hp: i32) -> i32 {
    if damage <= 0 || rules.morale_loss_pct <= 0 {
        return 0;
    }
    let num = damage as i64 * rules.morale_loss_pct as i64;
    let den = max_hp.max(1) as i64;
    ((num + den - 1) / den).min(i32::MAX as i64) as i32
}

/// Counter chance in percent: `str * 100 / counter_divisor`, clamped to 0..=100.
pub(super) fn counter_chance(rules: &GameRules, strength: i32) -> i32 {
    if rules.counter_divisor <= 0 {
        return 0;
    }
    (strength as i64 * 100 / rules.counter_divisor as i64).clamp(0, 100) as i32
}

impl BattleState {
    pub(super) fn terrain_defense(&self, pack: &Pack, pos: Pos) -> i32 {
        self.terrain_at(pack, pos).map_or(0, |t| t.defense)
    }

    /// Defender DEF multiplier (percent) for this attacker/defender pair.
    pub(super) fn affinity(&self, pack: &Pack, attacker: UnitId, defender: UnitId) -> i32 {
        pack.rules.affinity_pct(
            &self.class_of(pack, attacker).family,
            &self.class_of(pack, defender).family,
        )
    }

    /// Damage of one strike with explicit morale values and defender tile.
    pub(super) fn strike_damage(
        &self,
        pack: &Pack,
        att: UnitId,
        att_morale: i32,
        def: UnitId,
        def_morale: i32,
        def_pos: Pos,
    ) -> i32 {
        hit_damage(
            self.attack_with_morale(pack, att, att_morale),
            self.defense_with_morale(pack, def, def_morale),
            self.affinity(pack, att, def),
            self.terrain_defense(pack, def_pos),
        )
    }

    /// Extended rules' joint attack (DECISIONS D25, RULES.md §4): percent added to the damage
    /// of `att`'s attack on `def`, 10 per other active unit of `att`'s side (players and
    /// allies are one side) orthogonally next to `def`, at most 30. Where `att` attacks from
    /// does not matter, so forecasts made before a move hold. 0 without extended rules.
    pub fn joint_attack_pct(&self, att: UnitId, def: UnitId) -> i32 {
        if !self.extended_rules {
            return 0;
        }
        let (side, at) = (self.units[att].side, self.units[def].pos);
        let joined = self
            .units
            .iter()
            .filter(|u| u.id != att && u.is_active() && !u.side.is_hostile(side))
            .filter(|u| u.pos.manhattan(at) == 1)
            .count() as i32;
        (joined * JOINT_ATTACK_STEP).min(JOINT_ATTACK_MAX)
    }

    /// Damage of `att`'s attack on `def` where both stand now: one strike plus the joint
    /// attack bonus (counters get no bonus).
    pub(super) fn attack_damage(&self, pack: &Pack, att: UnitId, def: UnitId) -> i32 {
        let (a, d) = (&self.units[att], &self.units[def]);
        let dmg = self.strike_damage(pack, att, a.morale, def, d.morale, d.pos);
        d.limit_damage(with_joint_attack(dmg, self.joint_attack_pct(att, def)))
    }

    /// Counter damage: a normal strike by `counterer` times `counter_damage_pct`, at least 1.
    pub(super) fn counter_damage(
        &self,
        pack: &Pack,
        counterer: UnitId,
        counterer_morale: i32,
        victim: UnitId,
    ) -> i32 {
        let v = &self.units[victim];
        let dmg = self.strike_damage(pack, counterer, counterer_morale, victim, v.morale, v.pos);
        self.scale_counter_damage(pack, counterer, victim, dmg)
    }

    /// 战斗预览、实际反击和 AI 候选站位共用。蛇矛强化与兵种专精相乘。
    pub(super) fn scale_counter_damage(
        &self,
        pack: &Pack,
        counterer: UnitId,
        victim: UnitId,
        strike: i32,
    ) -> i32 {
        let unit = &self.units[counterer];
        let class_pct = match unit.class.as_str() {
            "azure_dragon_wall" | "azure_dragon_wall_master" => 150,
            "serpent_guard_iron" | "serpent_guard_iron_master" => 200,
            _ => 100,
        };
        let weapon_pct = 100 + gear::counter_bonus(unit.equip.weapon.as_deref());
        let base = i64::from(strike) * i64::from(pack.rules.counter_damage_pct) / 100;
        let damage = base.saturating_mul(i64::from(class_pct * weapon_pct)) / 10_000;
        self.units[victim].limit_damage(damage.clamp(1, i64::from(i32::MAX)) as i32)
    }

    /// Whether `def` would counter an attack from `att` standing on `att_pos` (all conditions
    /// of §4 except the survival of the defender and the chance roll).
    pub(super) fn counter_applies(
        &self,
        pack: &Pack,
        att: UnitId,
        att_pos: Pos,
        def: UnitId,
    ) -> bool {
        let pos = self.units[def].pos;
        let delta = Pos::new(att_pos.x - pos.x, att_pos.y - pos.y);
        att_pos.chebyshev(pos) == 1 && self.counter_offsets(pack, att, def).contains(&delta)
    }

    /// 敌军选位和实际结算使用相同的武器、兵种和状态判定。
    pub(super) fn counter_offsets(&self, pack: &Pack, att: UnitId, def: UnitId) -> Vec<Pos> {
        let d = &self.units[def];
        if !self.class_of(pack, att).provokes_counter
            || (super::strategy::original_formulas(pack) && d.has_status(StatusKind::Confused))
        {
            return vec![];
        }
        if gear::counter(d.equip.weapon.as_deref()).is_some() {
            return Pos::new(0, 0).neighbors8().to_vec();
        }
        let dc = self.class_of(pack, def);
        if dc.can_counter {
            dc.range.offsets().unwrap_or_default()
        } else {
            vec![]
        }
    }

    fn base_counter_pct(&self, pack: &Pack, def: UnitId) -> i32 {
        let d = &self.units[def];
        gear::counter(d.equip.weapon.as_deref())
            .unwrap_or_else(|| counter_chance(&pack.rules, d.strength))
    }

    /// Chance that `def` counters a blow that takes its morale from `before` to `after`: the
    /// counter chance, times the 40 % the blow leaves it unconfused under the original formulas
    /// when `after` is below 30 (a confused defender does not counter, `BattleState::morale_set`).
    pub(super) fn counter_odds(&self, pack: &Pack, def: UnitId, before: i32, after: i32) -> i32 {
        let chance = self.base_counter_pct(pack, def);
        if super::strategy::original_formulas(pack)
            && after < before
            && after < super::strategy::MORALE_DOWN_CONFUSES_BELOW
        {
            chance * (100 - super::strategy::MORALE_DOWN_CONFUSION) / 100
        } else {
            chance
        }
    }

    pub(super) fn attack_forecast(&self, pack: &Pack, att: UnitId, def: UnitId) -> AttackForecast {
        let (a, d) = (&self.units[att], &self.units[def]);
        let damage = self.attack_damage(pack, att, def);
        let affinity = self.affinity(pack, att, def);
        let mut counter = None;
        if damage < d.hp && self.counter_applies(pack, att, a.pos, def) {
            let d_morale = d.morale - morale_loss(&pack.rules, damage, d.max_hp).min(d.morale);
            let routed = d.has_status(StatusKind::Confused) && d_morale == 0;
            if !routed {
                counter = Some(CounterForecast {
                    damage: self.counter_damage(pack, def, d_morale, att),
                    chance: self.counter_odds(pack, def, d.morale, d_morale),
                });
            }
        }
        AttackForecast {
            damage,
            affinity,
            counter,
        }
    }

    /// Validate that `unit` may act now.
    pub(super) fn check_actor(&self, unit: UnitId) -> Result<(), ActionError> {
        let u = self
            .units
            .get(unit)
            .filter(|u| u.is_active())
            .ok_or(ActionError::NoSuchUnit(unit))?;
        if u.side != self.phase {
            return Err(ActionError::NotYourTurn(unit));
        }
        if u.acted {
            return Err(ActionError::AlreadyActed(unit));
        }
        if u.has_status(StatusKind::Confused) {
            return Err(ActionError::Confused(unit));
        }
        Ok(())
    }

    pub(super) fn act_move(
        &mut self,
        pack: &Pack,
        unit: UnitId,
        to: Pos,
        ev: &mut Vec<BattleEvent>,
    ) -> Result<(), ActionError> {
        self.check_actor(unit)?;
        if self.units[unit].moved {
            return Err(ActionError::AlreadyMoved(unit));
        }
        let path = self
            .movement_range(pack, unit)
            .path_to(to)
            .ok_or(ActionError::Unreachable)?;
        let u = &mut self.units[unit];
        if let [.., before, _] = path.as_slice() {
            u.facing = Dir::towards(*before, to);
        }
        u.pos = to;
        u.moved = true;
        let side = u.side;
        if side == Side::Player {
            self.alert_pass(&path);
        }
        ev.push(BattleEvent::Moved { unit, path });
        if side == Side::Player {
            self.take_treasure(pack, unit, ev);
            self.hulao_on_move(pack, unit, ev);
        }
        Ok(())
    }

    /// Give every untaken treasure on the unit's tile to the player (§10).
    fn take_treasure(&mut self, pack: &Pack, unit: UnitId, ev: &mut Vec<BattleEvent>) {
        let pos = self.units[unit].pos;
        let def = self.def(pack);
        if self.treasures_taken.len() < def.treasures.len() {
            self.treasures_taken.resize(def.treasures.len(), false);
        }
        for (i, t) in def.treasures.iter().enumerate() {
            if t.pos != pos || self.treasures_taken[i] {
                continue;
            }
            self.treasures_taken[i] = true;
            if let Some(item) = &t.item {
                self.items_found.push(item.clone());
            }
            self.gold_found = self.gold_found.saturating_add(t.gold);
            ev.push(BattleEvent::TreasureFound {
                unit,
                item: t.item.clone(),
                gold: t.gold,
            });
        }
    }

    pub(super) fn act_attack(
        &mut self,
        pack: &Pack,
        unit: UnitId,
        target: UnitId,
        ev: &mut Vec<BattleEvent>,
    ) -> Result<(), ActionError> {
        self.check_actor(unit)?;
        let t = self
            .units
            .get(target)
            .filter(|t| t.is_active())
            .ok_or(ActionError::NoSuchUnit(target))?;
        if !t.side.is_hostile(self.units[unit].side) {
            return Err(ActionError::InvalidTarget);
        }
        if !self
            .attack_tiles(pack, unit, self.units[unit].pos)
            .contains(&t.pos)
        {
            return Err(ActionError::OutOfRange);
        }
        self.do_attack(pack, unit, target, ev);
        Ok(())
    }

    /// Secondary targets are computed before striking. Only foes of the
    /// wielder are eligible, and a secondary hit never triggers another sweep.
    pub fn sweep_targets(&self, att: UnitId, def: UnitId) -> Vec<UnitId> {
        let a = &self.units[att];
        let d = &self.units[def];
        if gear::splash(a.equip.weapon.as_deref()) == 0 {
            return vec![];
        }
        self.units
            .iter()
            .filter(|u| {
                u.id != def
                    && u.is_active()
                    && a.side.is_hostile(u.side)
                    && d.pos.chebyshev(u.pos) <= 1
            })
            .map(|u| u.id)
            .collect()
    }
    /// 横扫按每名副目标自己的防御、地形和合击加成计算。与自动选招共用。
    pub(super) fn sweep_damage(&self, pack: &Pack, att: UnitId, other: UnitId, pct: i32) -> i32 {
        let raw = i64::from(self.attack_damage(pack, att, other)) * i64::from(pct) / 100;
        self.units[other].limit_damage(raw.max(1) as i32)
    }

    /// Resolve a validated physical attack including the counter and EXP.
    fn do_attack(&mut self, pack: &Pack, att: UnitId, def: UnitId, ev: &mut Vec<BattleEvent>) {
        let (a_pos, d_pos) = (self.units[att].pos, self.units[def].pos);
        self.units[att].facing = Dir::towards(a_pos, d_pos);
        self.units[def].facing = Dir::towards(d_pos, a_pos);
        self.units[att].acted = true;

        let mut damage = self.attack_damage(pack, att, def);
        let sweep = self.sweep_targets(att, def);
        let pct = gear::splash(self.units[att].equip.weapon.as_deref());
        let crit = career::critical(&self.units[att].class);
        let critical = crit > 0 && self.rng.chance(crit);
        if critical {
            damage = self.units[def].limit_damage(damage.saturating_mul(2));
        }
        if critical && sweep.is_empty() {
            ev.push(BattleEvent::Technique {
                unit: att,
                sweep: false,
                title: "破阵 · 暴击".into(),
            });
        } else if !sweep.is_empty() {
            ev.push(BattleEvent::Technique {
                unit: att,
                sweep: true,
                title: format!(
                    "{}横扫 · 波及{}人 · {}%",
                    if critical { "暴击 · " } else { "" },
                    sweep.len(),
                    pct
                ),
            });
        }
        let before = self.units[def].morale;
        let loss = self.take_damage(pack, def, damage);
        ev.push(BattleEvent::Strike {
            attacker: att,
            defender: def,
            damage,
            morale_loss: loss,
            counter: false,
        });
        let set = self.morale_set(pack, def, before);
        ev.extend(Self::morale_set_event(def, set));
        let def_killed = self.units[def].hp == 0;
        self.retreat_if_beaten(def, ev);

        // 横扫与范围策略一样，按实际造成伤害的敌军结算经验。
        let mut sweep_exp = 0u32;
        for other in sweep {
            let damage = self.sweep_damage(pack, att, other, pct);
            let before = self.units[other].morale;
            let morale_loss = self.take_damage(pack, other, damage);
            self.units[other].facing = Dir::towards(self.units[other].pos, a_pos);
            ev.push(BattleEvent::Strike {
                attacker: att,
                defender: other,
                damage,
                morale_loss,
                counter: false,
            });
            let set = self.morale_set(pack, other, before);
            ev.extend(Self::morale_set_event(other, set));
            if damage > 0 {
                sweep_exp = sweep_exp.saturating_add(self.combat_exp(
                    pack,
                    att,
                    other,
                    self.units[other].hp == 0,
                ));
            }
            self.retreat_if_beaten(other, ev);
        }
        let mut att_killed = false;
        let mut countered = false;
        if self.units[def].is_active() && self.counter_applies(pack, att, a_pos, def) {
            let chance = self.base_counter_pct(pack, def);
            if self.rng.chance(chance) {
                countered = true;
                let damage = self.counter_damage(pack, def, self.units[def].morale, att);
                let before = self.units[att].morale;
                let loss = self.take_damage(pack, att, damage);
                ev.push(BattleEvent::Strike {
                    attacker: def,
                    defender: att,
                    damage,
                    morale_loss: loss,
                    counter: true,
                });
                let set = self.morale_set(pack, att, before);
                ev.extend(Self::morale_set_event(att, set));
                att_killed = self.units[att].hp == 0;
                self.retreat_if_beaten(att, ev);
            }
        }

        career::record(self, ev);
        // EXP amounts use the levels from before any level up of this exchange.
        let att_exp = self
            .combat_exp(pack, att, def, def_killed)
            .saturating_add(sweep_exp);
        let def_exp = if countered {
            self.combat_exp(pack, def, att, att_killed)
        } else {
            0
        };
        self.gain_exp(pack, att, att_exp, ev);
        self.gain_exp(pack, def, def_exp, ev);
    }

    /// Apply HP damage and the resulting morale loss; returns the morale actually lost.
    pub(super) fn take_damage(&mut self, pack: &Pack, id: UnitId, damage: i32) -> i32 {
        let loss = morale_loss(&pack.rules, damage, self.units[id].max_hp);
        let u = &mut self.units[id];
        u.hp = (u.hp - damage.max(0)).max(0);
        let loss = loss.min(u.morale).max(0);
        u.morale -= loss;
        loss
    }

    /// Retreat a unit at 0 HP (defeated) or confused at 0 morale (routed, §6). Both drop the
    /// unit's `drop` item. Returns whether the unit retreated.
    pub(super) fn retreat_if_beaten(&mut self, id: UnitId, ev: &mut Vec<BattleEvent>) -> bool {
        let u = &self.units[id];
        let beaten = u.is_active()
            && !u.is_hulao_boss()
            && (u.hp == 0 || (u.morale == 0 && u.has_status(StatusKind::Confused)));
        if beaten {
            if u.hp == 0 {
                self.earn_soul(id);
            }
            self.retreat(id, true, ev);
        }
        beaten
    }

    /// Remove a unit from the map (§11). `drop` gives its drop item to the player.
    pub(super) fn retreat(&mut self, id: UnitId, drop: bool, ev: &mut Vec<BattleEvent>) {
        let u = &mut self.units[id];
        if !u.is_active() {
            return;
        }
        u.state = UnitState::Retreated;
        ev.push(BattleEvent::Retreated { unit: id });
        if let (true, Some(item)) = (drop, u.drop.clone()) {
            self.items_found.push(item.clone());
            ev.push(BattleEvent::ItemDropped { unit: id, item });
        }
    }

    /// EXP for damaging (or defeating) `target` (§7.1).
    pub(super) fn combat_exp(
        &self,
        pack: &Pack,
        earner: UnitId,
        target: UnitId,
        defeated: bool,
    ) -> u32 {
        let rules = &pack.rules;
        let t = &self.units[target];
        let diff = t.level as i64 - self.units[earner].level as i64;
        let diff = diff.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        if defeated {
            let bonus = if t.commander { rules.exp_commander } else { 0 };
            GameRules::exp_lookup(&rules.exp_kill, diff).saturating_add(bonus)
        } else {
            GameRules::exp_lookup(&rules.exp_attack, diff)
        }
    }

    /// Add EXP and level up while enough is collected (§7.2). Only the player's army keeps
    /// progress between battles, so only player units gain EXP *(design)*.
    pub(super) fn gain_exp(
        &mut self,
        pack: &Pack,
        id: UnitId,
        amount: u32,
        ev: &mut Vec<BattleEvent>,
    ) {
        if amount == 0 || self.units[id].side != Side::Player {
            return;
        }
        ev.push(BattleEvent::ExpGained { unit: id, amount });
        let rules = &pack.rules;
        let per = rules.exp_per_level;
        let u = &mut self.units[id];
        u.exp = u.exp.saturating_add(amount);
        if per == 0 {
            return;
        }
        while self.units[id].exp >= per {
            if self.units[id].level >= rules.level_cap {
                self.units[id].exp = per - 1;
                break;
            }
            self.units[id].exp -= per;
            self.level_up(pack, id, ev);
        }
    }

    /// Grant whole levels (duel rewards); EXP is kept. Stops at the level cap.
    pub(super) fn gain_levels(
        &mut self,
        pack: &Pack,
        id: UnitId,
        levels: u32,
        ev: &mut Vec<BattleEvent>,
    ) {
        for _ in 0..levels {
            if self.units[id].level >= pack.rules.level_cap {
                break;
            }
            self.level_up(pack, id, ev);
        }
    }

    /// One level: max HP by `hp_growth` (current HP too), max MP recomputed (current MP by
    /// the difference), `LevelUp` plus `Learned` for each newly known strategy.
    fn level_up(&mut self, pack: &Pack, id: UnitId, ev: &mut Vec<BattleEvent>) {
        let class = self.class_of(pack, id);
        let u = &mut self.units[id];
        let known_before = pack.known_strategies(&u.class, u.level);
        u.level += 1;
        let new_max_hp = u.battle_stat(max_hp(class, u.level));
        let hp_gain = new_max_hp - u.max_hp;
        let new_max_mp = max_mp(&pack.rules, u.level, u.int);
        let mp_gain = new_max_mp - u.max_mp;
        u.max_hp = new_max_hp;
        u.max_mp = new_max_mp;
        if u.is_active() {
            u.hp = (u.hp + hp_gain).clamp(0, new_max_hp);
            u.mp = (u.mp + mp_gain).clamp(0, new_max_mp);
        }
        let level = u.level;
        ev.push(BattleEvent::LevelUp {
            unit: id,
            level,
            hp_gain,
            mp_gain,
        });
        for s in pack.known_strategies(&class.id, level) {
            if !known_before.contains(&s) {
                ev.push(BattleEvent::Learned {
                    unit: id,
                    strategy: s,
                });
            }
        }
    }
}
