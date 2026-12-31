//! 虎牢关。张飞主动贴身时立即决斗，骂阵引来的吕布则在敌军阶段挑将。
use super::{BattleEvent, BattleState, StrategyHit, Unit, UnitId};
use crate::{
    battledef::{AiMode, BattleDef, Side},
    geom::Pos,
    pack::Pack,
};

const TAG: &str = "hulao_lu_bu";
const TAUNT: &str = "orig_c0_s0_b7_4";
const ZHANG_DEFEAT: &str = "hulao_vs_zhang_fei";
pub const PEERLESS_DANCE: &str = "peerless_dance";
const REACH: i32 = 7;

impl BattleDef {
    fn has_hulao_boss(&self) -> bool {
        self.units.iter().any(|u| u.tag.as_deref() == Some(TAG))
    }

    /// These scenes are called by the move handler rather than an event in the battle file.
    pub(crate) fn movement_scenes(&self) -> &'static [&'static str] {
        if self.has_hulao_boss() {
            &[TAUNT, ZHANG_DEFEAT]
        } else {
            &[]
        }
    }
}

impl Unit {
    /// Only the tagged commander at Hulao has these rules. Later appearances use normal stats.
    pub fn is_hulao_boss(&self) -> bool {
        self.tag.as_deref() == Some(TAG) && self.side == Side::Enemy && self.commander
    }

    pub(super) fn battle_stat(&self, value: i32) -> i32 {
        if self.is_hulao_boss() {
            value.saturating_mul(10)
        } else {
            value
        }
    }

    /// Only the scripted duel can drive Lu Bu off the pass.
    pub(super) fn limit_damage(&self, damage: i32) -> i32 {
        if self.is_hulao_boss() {
            damage.min((self.hp - 1).max(0))
        } else {
            damage
        }
    }

    pub fn taunt_tile(&self) -> Option<Pos> {
        if !self.is_hulao_boss() || !self.is_active() || self.ai != AiMode::Hold {
            return None;
        }
        let (dx, dy) = self.facing.delta();
        Some(self.pos.offset(dx * 2, dy * 2))
    }
}

impl BattleState {
    /// 七人旧档保留原来的部队和坐标。补上主将标记，保留兵力比例，
    /// 避免换用新版胜利条件后，吕布被普攻清走而无法再合围。
    pub fn resume_hulao(&mut self, pack: &Pack) {
        if self.is_over()
            || !pack
                .battles
                .get(&self.battle_id)
                .is_some_and(BattleDef::has_hulao_boss)
        {
            return;
        }
        let Some(lu) = self.units.iter_mut().find(|u| {
            u.commander
                && u.tag.is_none()
                && u.side == Side::Enemy
                && u.officer.as_deref() == Some("lu_bu")
        }) else {
            return;
        };
        lu.tag = Some(TAG.into());
        lu.hp = lu.battle_stat(lu.hp);
        lu.max_hp = lu.battle_stat(lu.max_hp);
        // 原第三个事件是第十八回合出击，现在同一序号为张飞败退。
        self.fired.truncate(2);
    }

    pub fn brothers_beside(&self, boss: UnitId) -> usize {
        let commander = &self.units[boss];
        ["liu_bei", "guan_yu", "zhang_fei"]
            .iter()
            .filter_map(|name| self.find_unit(name))
            .filter(|&id| {
                let u = &self.units[id];
                u.is_active()
                    && u.side.is_hostile(commander.side)
                    && u.pos.manhattan(commander.pos) == 1
            })
            .count()
    }

    pub(super) fn hulao_on_move(&mut self, pack: &Pack, unit: UnitId, ev: &mut Vec<BattleEvent>) {
        let actor = &self.units[unit];
        if actor.officer.as_deref() != Some("zhang_fei") {
            return;
        }
        let Some(lu) = self
            .units
            .iter()
            .find(|u| u.is_hulao_boss() && u.is_active())
        else {
            return;
        };
        let id = lu.id;
        if actor.pos.manhattan(lu.pos) == 1 {
            // 合围成功由剧本统一结算，保留升级、撤退、旗标和主线过场。
            if self.brothers_beside(id) < 3 {
                ev.push(self.drama_event(pack, ZHANG_DEFEAT));
                self.retreat(unit, false, ev);
            }
            return;
        }
        if lu.taunt_tile() != Some(actor.pos) {
            return;
        }
        let from = lu.pos;
        let (dx, dy) = lu.facing.delta();
        let to = from.offset(dx, dy);
        let free = self.movement_range(pack, id).tiles.contains_key(&to);
        self.halberd_mark = None;
        self.units[id].ai = AiMode::Aggressive;
        ev.push(self.drama_event(pack, TAUNT));
        // 只冲向张飞，不跨越挡路的部队。受阻时留待敌军阶段寻路。
        if free {
            self.units[id].pos = to;
            ev.push(BattleEvent::Moved {
                unit: id,
                path: vec![from, to],
            });
        }
    }

    /// 预警范围与命中使用同一组坐标。近身单挑与骂阵均不受此范围影响。
    pub fn halberd_tiles(&self) -> impl Iterator<Item = Pos> + '_ {
        self.halberd_mark
            .into_iter()
            .flat_map(|p| std::iter::once(p).chain(p.neighbors4()))
            .filter(|&p| self.map.in_bounds(p))
    }

    pub(super) fn hulao_enemy_start(&mut self, pack: &Pack, ev: &mut Vec<BattleEvent>) {
        let Some(lu) = self.units.iter().find(|u| u.is_hulao_boss()) else {
            return;
        };
        let id = lu.id;
        if lu.ai != AiMode::Hold || self.check_actor(id).is_err() {
            self.halberd_mark = None;
            return;
        }
        if let Some(target) = self.halberd_mark {
            let victims: Vec<_> = self
                .halberd_tiles()
                .filter_map(|p| self.unit_at(p))
                .filter(|&v| self.units[v].side.is_hostile(lu.side))
                .collect();
            self.halberd_mark = None;
            self.units[id].acted = true;
            let mut hits = Vec::new();
            let mut after = Vec::new();
            for v in victims {
                let u = &self.units[v];
                // 守桥的十倍攻防不再叠到招式上。中心重斩，四邻承受余波。
                let (pct, shock) = if u.pos == target { (35, 12) } else { (18, 6) };
                let damage = ((u.max_hp as i64 * pct / 100) as i32).max(1).min(u.hp);
                let before = u.morale;
                self.take_damage(pack, v, damage);
                let u = &mut self.units[v];
                u.morale = (u.morale - shock).max(0);
                hits.push(StrategyHit {
                    unit: v,
                    success: true,
                    damage,
                    healed: 0,
                    morale: u.morale - before,
                    status: None,
                });
                let change = self.morale_set(pack, v, before);
                after.extend(Self::morale_set_event(v, change));
                self.retreat_if_beaten(v, &mut after);
            }
            ev.push(BattleEvent::StrategyUsed {
                caster: id,
                strategy: PEERLESS_DANCE.into(),
                target,
                hits,
            });
            ev.extend(after);
            self.settle(pack, ev);
            return;
        }

        if self.turn >= self.turn_limit
            || self.signature_cooldown(id) > 0
            || !self.sentries().get(&10).is_some_and(|&(awake, _)| awake)
        {
            return;
        }
        // 先找最密集的十字阵，再优先近处。选定后不跟踪，允许用空格诱导落空。
        let opponents: Vec<_> = self
            .units
            .iter()
            .filter(|u| u.is_active() && u.side.is_hostile(lu.side))
            .collect();
        let Some(target) = opponents
            .iter()
            .filter(|u| (2..=REACH).contains(&u.pos.manhattan(lu.pos)))
            .max_by_key(|u| {
                (
                    opponents
                        .iter()
                        .filter(|v| v.pos.manhattan(u.pos) <= 1)
                        .count(),
                    -u.pos.manhattan(lu.pos),
                    std::cmp::Reverse(u.id),
                )
            })
            .map(|u| u.pos)
        else {
            return;
        };
        self.halberd_mark = Some(target);
        self.units[id].acted = true;
        self.signature_ready.insert(id, self.turn.saturating_add(3));
        ev.push(BattleEvent::HalberdMark { target });
    }
}
