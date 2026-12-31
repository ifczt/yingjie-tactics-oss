//! 序章后的守军与梯次增援。原有部队的顺序、事件索引、守点和胜负条件都保留。
//! 后备队在建场时分配编号，入场时再选空地，存读档和撤销移动无需重建队列。
use super::{board::Board, setup, stats, BattleError, BattleEvent, BattleState, Unit, UnitState};
use crate::{
    battledef::{
        in_reach, AiMode, BattleDef, Condition, EventAction, Front, Side, Trigger, UnitSpawn,
    },
    campaign::CampaignState,
    geom::{Dir, Pos},
    pack::Pack,
};
use std::collections::{BTreeSet, VecDeque};

const WAVES: [(u32, &str); 5] = [
    (1, "front_vanguard"),
    (4, "front_second"),
    (7, "front_centre"),
    (10, "front_wings"),
    (13, "front_guard"),
];
pub(crate) const RESERVE_CLASSES: [&str; 4] = ["gate_picket", "gate_guard", "gate_elite", "archer"];

const PURSUIT_PREFIX: &str = "front_chase_";

// The group travels with the unit in a mid-battle save, including delayed arrivals.
fn pursuit_turn(u: &Unit) -> Option<u32> {
    if u.state != UnitState::Hidden {
        return None;
    }
    u.group
        .as_deref()?
        .strip_prefix(PURSUIT_PREFIX)?
        .parse()
        .ok()
}

fn is_reserve(u: &Unit) -> bool {
    WAVES
        .iter()
        .any(|(_, group)| u.group.as_deref() == Some(*group))
}

impl Front {
    pub(super) fn effective_rank(self, pack: &Pack, battle: &str, campaign: &CampaignState) -> u32 {
        // 三处山寨可任选次序，按已攻下的其他山寨递增，重试同一场不会额外叠加。
        let cleared = if self.circuit {
            campaign
                .battles_won
                .iter()
                .filter(|id| {
                    id.as_str() != battle
                        && pack
                            .battles
                            .get(*id)
                            .and_then(|b| b.front)
                            .is_some_and(|f| f.circuit && f.rank == self.rank)
                })
                .count()
                .min(2)
        } else {
            0
        };
        u32::from(self.rank) + cleared as u32
    }

    pub(super) fn muster(
        self,
        pack: &Pack,
        def: &BattleDef,
        campaign: &CampaignState,
        units: &mut Vec<Unit>,
    ) -> Result<(), BattleError> {
        let rank = self.effective_rank(pack, &def.id, campaign);
        let base = 6 + 2 * rank;
        let mut original = 0;
        for u in units.iter_mut().filter(|u| u.side == Side::Enemy) {
            original += 1;
            // 手排阵列已逐梯队定级，建场时也已应用难度修正。主将和偏将仍按战役成长。
            if self.formation.is_some()
                && self.pursuit.is_none()
                && u.officer.is_none()
                && !u.commander
            {
                continue;
            }
            // 兼容仍以姓名出场的地方守军。
            let named = u.officer.is_some()
                || (!u.name.ends_with('队')
                    && !matches!(
                        u.name.as_str(),
                        "敌兵" | "武道家" | "猛兽使" | "异民族" | "？？？"
                    ));
            let (bonus, hp_pct) = if u.commander {
                (6 + rank / 10, 150 + rank)
            } else if named {
                (3 + rank / 16, 120 + rank / 2)
            } else {
                (1, 108 + rank / 3)
            };
            let floor = setup::enemy_level(pack, base + bonus, campaign.difficulty);
            u.level = floor
                .max(u.level.saturating_add(2))
                .min(pack.rules.level_cap);
            super::growth::evolve(pack, u, rank);
            let class = &pack.classes[&u.class];
            u.max_hp = stats::max_hp(class, u.level).saturating_mul(hp_pct as i32) / 100;
            u.hp = u.max_hp;
            u.max_mp = stats::max_mp(&pack.rules, u.level, u.int);
            u.mp = u.max_mp;
        }
        // 援军也走本系兵阶。玩家在大营选择的专精和转职不被剧情覆盖。
        for u in units.iter_mut().filter(|u| u.side != Side::Enemy) {
            if super::growth::evolve(pack, u, rank) {
                u.max_hp = u.battle_stat(stats::max_hp(&pack.classes[&u.class], u.level));
                u.hp = u.max_hp;
            }
        }
        // First strength is just above the 80 at Hulao. Account for scripted
        // reinforcements too, so an alternate route never receives two full armies.
        let count = match self.pursuit {
            Some(p) => usize::from(p.waves) * usize::from(p.per_turn.get()),
            None => (80 + rank as usize)
                .saturating_sub(original)
                .min(self.reserve_limit.unwrap_or(usize::MAX)),
        };
        let Some(home) = def
            .units
            .iter()
            .find(|s| s.side == Side::Enemy && s.group.is_none())
        else {
            return Ok(());
        };
        for i in 0..count {
            // 追兵从三路轮换入场，每两拨升一阶。主力追旗，侧翼截击掉队者。
            let (wave, file, group, pos, target) = if let Some(p) = self.pursuit {
                let width = usize::from(p.per_turn.get());
                let (batch, file) = (i / width, i % width);
                let target = if file % 3 != 0 {
                    def.deploy.required.first().cloned()
                } else {
                    None
                };
                (
                    (batch / 2).min(4),
                    file,
                    format!("{PURSUIT_PREFIX}{}", batch + 1),
                    p.entries[(file + batch) % p.entries.len()],
                    target,
                )
            } else {
                let wave = i % WAVES.len();
                (wave, i / WAVES.len(), WAVES[wave].1.into(), home.pos, None)
            };
            let kind = match (file + wave) % 10 {
                0 => 3,
                1 if wave >= 2 => 2,
                2 if rank >= 25 && wave >= 2 => 2,
                3 if rank >= 40 => 3,
                _ if wave >= 2 => 1,
                _ => 0,
            };
            let spawn = UnitSpawn {
                side: Side::Enemy,
                officer: None,
                name: Some(["前军刀盾", "中军长枪", "骁骑精卫", "后阵弓手"][kind].into()),
                class: Some(RESERVE_CLASSES[kind].into()),
                level: Some(base + wave as u32),
                stats: Some([
                    48 + wave as i32 * 4 + rank as i32 / 3,
                    35,
                    46 + wave as i32 * 4 + rank as i32 / 3,
                ]),
                pos,
                // 有主将时留一部分兵力护阵。歼灭战中的援军主动出击。
                ai: if target.is_some() {
                    AiMode::Target
                } else if self.pursuit.is_none()
                    && file % 3 == 0
                    && def
                        .units
                        .iter()
                        .any(|s| s.commander && s.side == Side::Enemy)
                {
                    AiMode::Defensive
                } else {
                    AiMode::Aggressive
                },
                ai_target: target,
                ai_pos: None,
                commander: false,
                tag: None,
                group: Some(group),
                equip: None,
                drop: None,
            };
            units.push(setup::spawn_unit(pack, units.len(), &spawn, campaign)?);
        }
        Ok(())
    }
}

// Keep doors, scripted movements, treasure, meeting areas and escape tiles clear.
fn reserved(def: &BattleDef, p: Pos) -> bool {
    def.deploy.slots.contains(&p) || def.units.iter().any(|u| u.pos == p || u.ai_pos == Some(p))
        || def.treasures.iter().any(|t| t.pos == p)
        || def.victory.iter().chain(&def.defeat).any(|c| matches!(c,
            Condition::Reach {pos, radius, to, ..} if in_reach(*pos, *radius, *to, p)))
        // A broad rectangle may cover an entire fortress and simply trigger an
        // ambush when the player enters it. Keep actual goals and small triggers clear.
        || def.events.iter().any(|e| matches!(e.trigger,
            Trigger::Reach {pos, radius, to, ..} if in_reach(pos, radius, to, p) &&
                (to.is_none_or(|end| end.manhattan(pos) <= 3)
                || e.all_actions().iter().any(|a| matches!(a, EventAction::Victory)))))
}

impl BattleState {
    pub fn pursuit_remaining(&self) -> usize {
        self.units.iter().filter_map(pursuit_turn).count()
    }

    pub fn next_reserves(&self) -> Option<(u32, usize)> {
        let pending = self.units.iter().filter_map(pursuit_turn);
        if let Some(first) = pending.clone().min() {
            let turn = first.max(self.turn + 1);
            return Some((turn, pending.filter(|&t| t <= turn).count()));
        }
        WAVES.into_iter().find_map(|(turn, group)| {
            let n = self
                .units
                .iter()
                .filter(|u| u.state == UnitState::Hidden && u.group.as_deref() == Some(group))
                .count();
            (n > 0).then_some((turn, n))
        })
    }

    pub(super) fn deploy_reserves(&mut self, pack: &Pack, ev: &mut Vec<BattleEvent>) {
        let group = WAVES.iter().find(|(t, _)| *t == self.turn).map(|(_, g)| *g);
        let def = self.def(pack);
        let Some(front) = def.front else { return };
        // Old saves can still hold ordinary reserves on a map that now uses pursuit.
        let pursuit = front.pursuit.filter(|_| self.pursuit_remaining() > 0);
        let pending: Vec<_> = self
            .units
            .iter()
            .filter(|u| match pursuit {
                Some(_) => pursuit_turn(u).is_some_and(|t| t <= self.turn),
                None => {
                    group.is_some() && u.state == UnitState::Hidden && u.group.as_deref() == group
                }
            })
            .map(|u| u.id)
            .collect();
        if pending.is_empty() {
            return;
        }
        let board = Board::new(self, pack);
        let friends: Vec<_> = self
            .units
            .iter()
            // 始终为尚未到场的友军留出距离，以免预留给骑兵的道路在中途失效。
            .filter(|u| {
                (u.is_active() && u.side != Side::Enemy)
                    || (pursuit.is_some() && u.side == Side::Ally && u.state == UnitState::Hidden)
            })
            .map(|u| u.pos)
            .collect();
        let mut blocked = BTreeSet::new();
        for a in def.events.iter().flat_map(|e| e.all_actions()) {
            match a {
                EventAction::MoveUnit { to, .. } => {
                    blocked.insert(*to);
                }
                EventAction::SetTerrain { pos, .. }
                | EventAction::PlaceHazard { pos, .. }
                | EventAction::ClearHazard { pos } => {
                    blocked.insert(*pos);
                }
                _ => {}
            }
        }
        // Search outwards from enemy starting lines by walkable steps, never
        // extrapolating a position through a river or a closed wall.
        let foot = |p| board.terrain(p).and_then(|t| t.move_cost("foot")).is_some();
        let mut queue = VecDeque::new();
        let mut seen = BTreeSet::new();
        let origins: Vec<_> = match pursuit {
            Some(p) => p.entries.to_vec(),
            None => def
                .units
                .iter()
                .filter(|u| u.side == Side::Enemy && u.group.is_none())
                .map(|u| u.pos)
                .collect(),
        };
        for pos in origins {
            if foot(pos) && seen.insert(pos) {
                queue.push_back((pos, 0));
            }
        }
        // 出口被占时只在本方后路找空格，绝不穿过战线在撤离点附近刷新。
        let in_zone = |pos, distance| match pursuit {
            Some(p) => in_reach(p.area[0], 0, Some(p.area[1]), pos),
            None => distance <= 5,
        };
        let mut sites = Vec::new();
        while let Some((p, distance)) = queue.pop_front() {
            let mut ways = 0;
            for adj in p.neighbors4().into_iter().filter(|&q| foot(q)) {
                ways += 1;
                if in_zone(adj, distance + 1) && seen.insert(adj) {
                    queue.push_back((adj, distance + 1));
                }
            }
            if ways < 2
                || (pursuit.is_none() && ways < 3)
                || board.unit_at(p).is_some()
                || blocked.contains(&p)
                || reserved(def, p)
                || friends.iter().any(|q| q.manhattan(p) < 5)
            {
                continue;
            }
            sites.push(p);
        }
        // 军阵未散就不再向城门叠兵。后续批次照常检查余量，不会把缺额挤到下一批。
        if pursuit.is_none() {
            let rank = u32::from(front.rank);
            let active = self
                .units
                .iter()
                .filter(|u| u.is_active() && is_reserve(u))
                .count();
            let capacity = (24 + (rank * 3 / 5) as usize).min(14 + 3 * super::deploy_max(def));
            sites.truncate(capacity.saturating_sub(active));
        }
        // 麦城林密路窄。道路足够时就近入场，拥塞时为后续骑兵留出道路。
        let road = |p| {
            board
                .terrain(p)
                .and_then(|t| t.move_cost("horse"))
                .is_some()
        };
        let mut spare_roads = if pursuit.is_some() {
            let cavalry = self
                .units
                .iter()
                .filter(|u| {
                    pursuit_turn(u).is_some() && self.class_of(pack, u.id).move_type == "horse"
                })
                .count();
            sites
                .iter()
                .filter(|&&p| road(p))
                .count()
                .saturating_sub(cavalry)
        } else {
            0
        };
        let mut placed = Vec::new();
        for id in pending {
            let movement = &self.class_of(pack, id).move_type;
            let mut candidates = sites.iter().enumerate().filter(|&(_, &p)| {
                board
                    .terrain(p)
                    .and_then(|t| t.move_cost(movement))
                    .is_some()
            });
            let index = if pursuit.is_some() {
                candidates.min_by_key(|(_, p)| {
                    let reserved = movement == "foot" && spare_roads == 0 && road(**p);
                    (reserved, p.manhattan(self.units[id].pos))
                })
            } else {
                candidates.next()
            };
            let on_foot = movement == "foot";
            let u = &mut self.units[id];
            let Some((i, _)) = index else {
                // 追兵堵在路上时保留原批次，下回合先补入，再派新队。
                if pursuit.is_none() {
                    u.state = UnitState::Retreated;
                }
                continue;
            };
            u.pos = sites.remove(i);
            if spare_roads > 0 && on_foot && road(u.pos) {
                spare_roads -= 1;
            }
            if let Some(&target) = friends.iter().min_by_key(|q| q.manhattan(u.pos)) {
                u.facing = Dir::towards(u.pos, target);
            }
            u.state = UnitState::Active;
            placed.push(id);
        }
        if !placed.is_empty() {
            ev.push(BattleEvent::Spawned { units: placed });
        }
    }
}
