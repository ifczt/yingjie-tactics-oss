//! 华雄的裂关斩。刀气只穿过同一直线，前排承受重击，后排衰减，友军不挡刀气。
use super::{BattleEvent, BattleState, StrategyHit, UnitId};
use crate::{
    battledef::Side,
    geom::{Dir, Pos},
    pack::Pack,
};

pub(super) const REACH: i32 = 5;
const AXES: [(i32, i32); 4] = [(1, 0), (0, -1), (0, 1), (-1, 0)];

impl BattleState {
    pub fn is_pass_boss(&self, id: UnitId) -> bool {
        let u = &self.units[id];
        u.side == Side::Enemy
            && u.commander
            && u.officer.as_deref() == Some("hua_xiong")
            && self.is_pass_battle()
    }

    pub fn cleave_cooldown(&self) -> u32 {
        self.pass_cleave_ready
            .unwrap_or(0)
            .saturating_sub(self.turn)
    }

    pub(super) fn cleave_ready(&self, id: UnitId) -> bool {
        self.is_pass_boss(id)
            && self.cleave_cooldown() == 0
            && !self.waiting_for_signal(id)
            && self.check_actor(id).is_ok()
    }

    // 同样多的目标时优先能击倒更多人的方向。主目标和后排均按自己的地形、防御计算。
    fn cleave_damage(&self, pack: &Pack, caster: UnitId, id: UnitId, first: bool) -> i32 {
        let a = &self.units[caster];
        let d = &self.units[id];
        let raw = self.strike_damage(pack, caster, a.morale, id, d.morale, d.pos);
        if first {
            raw
        } else {
            (raw.saturating_mul(65) / 100).max(1)
        }
    }

    pub(super) fn cleave_line(&self, pack: &Pack, id: UnitId) -> Option<(Pos, Vec<UnitId>)> {
        if !self.cleave_ready(id) {
            return None;
        }
        let p = self.units[id].pos;
        AXES.into_iter()
            .filter_map(|(dx, dy)| {
                let mut targets = vec![];
                let mut end = p;
                for i in 1..=REACH {
                    let at = p.offset(i * dx, i * dy);
                    if !self.map.in_bounds(at) {
                        break;
                    }
                    end = at;
                    if let Some(victim) = self
                        .unit_at(at)
                        .filter(|&u| self.units[u].side != Side::Enemy)
                    {
                        targets.push(victim);
                    }
                }
                (!targets.is_empty()).then_some((end, targets))
            })
            .max_by_key(|(_, targets)| {
                let mut kills = 0;
                let mut harm = 0i64;
                for (j, &u) in targets.iter().enumerate() {
                    let hp = self.units[u].hp;
                    let hit = self.cleave_damage(pack, id, u, j == 0);
                    kills += usize::from(hit >= hp);
                    harm += hit.min(hp) as i64;
                }
                (targets.len(), kills, harm)
            })
    }

    pub(super) fn cast_cleave(
        &mut self,
        pack: &Pack,
        caster: UnitId,
        end: Pos,
        targets: &[UnitId],
        events: &mut Vec<BattleEvent>,
    ) {
        let from = self.units[caster].pos;
        self.units[caster].acted = true;
        self.units[caster].facing = Dir::towards(from, end);
        self.pass_cleave_ready = Some(self.turn.saturating_add(2));
        let mut hits = Vec::with_capacity(targets.len());
        let mut after = vec![];
        for (i, &id) in targets.iter().enumerate() {
            let damage = self.cleave_damage(pack, caster, id, i == 0);
            let before = self.units[id].morale;
            self.take_damage(pack, id, damage);
            let u = &mut self.units[id];
            u.morale = (u.morale - 10).max(0);
            u.facing = Dir::towards(u.pos, from);
            hits.push(StrategyHit {
                unit: id,
                success: true,
                damage,
                healed: 0,
                morale: u.morale - before,
                status: None,
            });
            let change = self.morale_set(pack, id, before);
            after.extend(Self::morale_set_event(id, change));
            self.retreat_if_beaten(id, &mut after);
        }
        events.push(BattleEvent::PassCleave { caster, end, hits });
        events.extend(after);
        self.settle(pack, events);
    }
}
