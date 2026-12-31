//! Sentries with ai_pos wake as the player advances along the map's axis.
//! A stationary guard without a signal tile can still fight. The AI mode latches the
//! alarm in the existing save format. An ordered reservation pass allows
//! soldiers to follow one another but never swap or share a tile.
use super::{ai::GUARD_RADIUS, board::Board, BattleEvent, BattleState, UnitId};
use crate::{
    battledef::{AiMode, MarchAxis, Side},
    geom::{Dir, Pos},
    pack::Pack,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

// 同一种兵只有在射程、追击对象和守备中心都一致时，才能共享最短路。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct MarchOrder<'a> {
    class: &'a str,
    cleave: bool,
    pursuit: Option<Pos>,
    post: Option<Pos>,
}

impl BattleState {
    fn pass_axis(&self) -> Option<fn(Pos) -> i32> {
        if let Some(axis) = self.formation {
            return Some(match axis {
                MarchAxis::West => |p| p.x,
                MarchAxis::South => |p| -p.y,
                MarchAxis::East => |p| -p.x,
            });
        }
        match self.battle_id.split("_f").next()? {
            "c0_s0_b5" => Some(|p| p.x),
            "c0_s0_b7" => Some(|p| p.y),
            _ => None,
        }
    }

    pub fn is_pass_battle(&self) -> bool {
        self.formation.is_some()
            || self.pass_axis().is_some()
                && self
                    .units
                    .iter()
                    .any(|u| u.side == Side::Enemy && u.ai_pos.is_some())
    }
    pub fn sentries(&self) -> BTreeMap<i32, (bool, usize)> {
        let mut lines = BTreeMap::new();
        if let Some(axis) = self.pass_axis() {
            for u in &self.units {
                if !matches!(u.ai, AiMode::Hold | AiMode::Aggressive) {
                    continue;
                }
                if let (Side::Enemy, Some(p)) = (u.side, u.ai_pos) {
                    let e = lines.entry(axis(p)).or_insert((false, 0));
                    e.0 |= u.ai != AiMode::Hold;
                    e.1 += usize::from(u.is_active());
                }
            }
        }
        lines
    }
    pub(super) fn alert_pass(&mut self, path: &[Pos]) {
        let Some(axis) = self.pass_axis() else { return };
        let Some(front) = path.iter().copied().map(axis).min() else {
            return;
        };
        for u in &mut self.units {
            // 吕布只受张飞正前方第二格的骂阵影响。
            if u.side == Side::Enemy
                && u.ai == AiMode::Hold
                && !u.is_hulao_boss()
                && u.ai_pos.is_some_and(|line| front <= axis(line))
            {
                u.ai = AiMode::Aggressive;
            }
        }
    }
    pub(super) fn waiting_for_signal(&self, id: UnitId) -> bool {
        let u = &self.units[id];
        self.is_pass_battle()
            && match u.side {
                Side::Enemy => {
                    u.ai == AiMode::Hold && (u.ai_pos.is_some() || self.formation.is_none())
                }
                Side::Ally => {
                    self.formation.is_none()
                        && self.units.iter().all(|e| {
                            e.side != Side::Enemy || !e.is_active() || e.ai == AiMode::Hold
                        })
                }
                Side::Player => false,
            }
    }

    // 孤立、受伤或已被围攻的部队容易被逐个击退。骑兵优先绕向缺少掩护的侧翼。
    // 只影响寻路的终点代价，实际步数仍按地形结算。近处无路时可转向其他目标。
    fn coordination(&self, pack: &Pack, targets: &[Pos]) -> BTreeMap<Pos, (i32, i32)> {
        let mut priority = BTreeMap::new();
        if self.formation.is_none() {
            return priority;
        }
        for &p in targets {
            let Some(id) = self.unit_at(p) else { continue };
            let u = &self.units[id];
            let exposed = !targets.iter().any(|&q| q != p && p.manhattan(q) <= 2);
            let engaged = p.neighbors4().iter().any(|&q| {
                self.unit_at(q)
                    .is_some_and(|i| self.units[i].side == Side::Enemy)
            });
            let weak = u.hp <= u.max_hp / 2 || self.class_of(pack, id).family == "supply";
            let focus = i32::from(weak) + i32::from(engaged || u.lord);
            priority.insert(p, (2 - focus, 4 - focus - 2 * i32::from(exposed)));
        }
        priority
    }

    /// 在同一轮行军的每一步，按兵种由空闲攻击位反向计算地形开销。
    /// 已接敌、待命或耗尽步数的部队是障碍，尚能移动的同袍可以在前方让路。
    fn attack_field(
        &self,
        board: &Board,
        pack: &Pack,
        order: MarchOrder<'_>,
        targets: &[Pos],
        fixed: &BTreeSet<Pos>,
        priority: &BTreeMap<Pos, (i32, i32)>,
    ) -> Vec<i32> {
        let class = &pack.classes[order.class];
        let post = order.post;
        let targets = match &order.pursuit {
            Some(pos) => std::slice::from_ref(pos),
            None => targets,
        };
        let offsets = if order.cleave {
            (1..=super::cleave::REACH)
                .flat_map(|r| {
                    [
                        Pos::new(r, 0),
                        Pos::new(-r, 0),
                        Pos::new(0, r),
                        Pos::new(0, -r),
                    ]
                })
                .collect()
        } else {
            class.range.offsets().unwrap_or_default()
        };
        let mut cost = vec![i32::MAX; board.len()];
        let mut q = BinaryHeap::new();
        for &p in targets {
            let bias = priority.get(&p).map_or(0, |&(foot, horse)| {
                if class.move_type == "horse" {
                    horse
                } else {
                    foot
                }
            });
            for d in &offsets {
                let at = p.offset(-d.x, -d.y);
                let Some(i) = board.index(at) else { continue };
                if fixed.contains(&at)
                    || cost[i] <= bias
                    || post.is_some_and(|home| home.manhattan(at) > GUARD_RADIUS)
                {
                    continue;
                }
                cost[i] = bias;
                q.push(Reverse((bias, i)));
            }
        }
        while let Some(Reverse((d, i))) = q.pop() {
            if d != cost[i] {
                continue;
            }
            let Some(step) = board
                .terrain_at_index(i)
                .and_then(|t| t.move_cost(&class.move_type))
            else {
                continue;
            };
            let next = d + step as i32;
            for n in board.pos_of(i).neighbors4() {
                let Some(j) = board.index(n) else { continue };
                if next < cost[j]
                    && !fixed.contains(&n)
                    && post.is_none_or(|home| home.manhattan(n) <= GUARD_RADIUS)
                {
                    cost[j] = next;
                    q.push(Reverse((next, j)));
                }
            }
        }
        cost
    }

    fn march(
        &mut self,
        pack: &Pack,
        remaining: &mut [i32],
        gap: Option<Pos>,
        ev: &mut Vec<BattleEvent>,
    ) {
        let board = Board::new(self, pack);
        let targets: Vec<_> = self
            .units
            .iter()
            .filter(|u| u.is_active() && u.side != Side::Enemy)
            .map(|u| u.pos)
            .collect();
        let mut occupied: BTreeSet<_> = board.occupants().map(|(p, _)| p).collect();
        let priority = self.coordination(pack, &targets);
        let mut paths: Vec<_> = self.units.iter().map(|u| vec![u.pos]).collect();
        let mut order: Vec<_> = self
            .units
            .iter()
            .filter(|u| {
                remaining[u.id] > 0
                    && self.check_actor(u.id).is_ok()
                    && !self.waiting_for_signal(u.id)
            })
            .map(|u| u.id)
            .collect();
        let keys: Vec<_> = self
            .units
            .iter()
            .map(|u| {
                // 巨鹿崖下追击令只改变指定部队的行军目的地，不牵动整条防线。
                let pursuit = u
                    .ai_target
                    .as_deref()
                    .filter(|_| u.ai == AiMode::Target)
                    .and_then(|name| self.find_unit(name))
                    .filter(|&id| self.units[id].is_active())
                    .map(|id| self.units[id].pos);
                let post = u.ai_pos.filter(|_| u.ai == AiMode::Guard);
                MarchOrder {
                    class: &u.class,
                    cleave: self.cleave_ready(u.id),
                    pursuit,
                    post,
                }
            })
            .collect();
        let at = |paths: &[Vec<Pos>], i: usize| *paths[i].last().unwrap();
        loop {
            // 接战者保持位置，预备队保留未花掉的移动力。弓手必须留在实际射程内。
            order.retain(|&i| {
                let p = at(&paths, i);
                remaining[i] > 0
                    && !self
                        .attack_tiles(pack, i, p)
                        .iter()
                        .any(|n| targets.contains(n))
                    && !(keys[i].cleave
                        && targets.iter().any(|t| {
                            (t.x == p.x || t.y == p.y) && t.manhattan(p) <= super::cleave::REACH
                        }))
            });
            if order.is_empty() {
                break;
            }
            let mut fixed = occupied.clone();
            for &i in &order {
                fixed.remove(&at(&paths, i));
            }
            let mut fields = BTreeMap::new();
            for &i in &order {
                fields.entry(keys[i]).or_insert_with(|| {
                    self.attack_field(&board, pack, keys[i], &targets, &fixed, &priority)
                });
            }
            let dist = |i: usize, p: Pos| board.index(p).map_or(i32::MAX, |k| fields[&keys[i]][k]);
            // 终点代价包含选敌偏好，补位时直接检查实际射程。序章沿用原本的零距离判断。
            let can_fill = |i: usize, at: Pos| {
                if self.formation.is_none() {
                    dist(i, at) == 0
                } else {
                    self.attack_tiles(pack, i, at)
                        .iter()
                        .any(|p| targets.contains(p))
                }
            };
            order.sort_by_key(|&i| {
                let p = at(&paths, i);
                // 争同一格时，能立即补位、路短、战力高者先走；同分用固定编号。
                let replace = gap.is_some_and(|g| p.manhattan(g) == 1 && can_fill(i, g));
                (
                    !replace,
                    dist(i, p),
                    Reverse(self.attack_power(pack, i)),
                    Reverse(self.units[i].hp),
                    i,
                )
            });
            let mut advanced = false;
            for &i in &order {
                let p = at(&paths, i);
                let ty = &self.class_of(pack, i).move_type;
                let distance = dist(i, p);
                // 序章的单一入口被占时留步待援，野战军则可沿其他有利的路线包抄。
                let reserve = distance > remaining[i]
                    && self.formation.is_none()
                    && targets.iter().any(|t| {
                        t.manhattan(p) == 2
                            && p.neighbors4().iter().any(|n| {
                                n.manhattan(*t) == 1 && fixed.contains(n) && !targets.contains(n)
                            })
                    });
                let step = p
                    .neighbors4()
                    .into_iter()
                    .filter_map(|n| {
                        let cost = board.terrain(n)?.move_cost(ty)? as i32;
                        if occupied.contains(&n) || cost > remaining[i] || paths[i].contains(&n) {
                            return None;
                        }
                        let d = dist(i, n);
                        if reserve || d >= distance {
                            return None;
                        }
                        let fill = gap == Some(n) && can_fill(i, n);
                        Some((
                            !fill,
                            d + cost,
                            cost,
                            Reverse(self.terrain_defense(pack, n)),
                            n,
                        ))
                    })
                    .min();
                if let Some((_, _, cost, _, n)) = step {
                    occupied.remove(&p);
                    occupied.insert(n);
                    paths[i].push(n);
                    remaining[i] -= cost;
                    if targets.iter().any(|t| t.manhattan(n) == 1) {
                        remaining[i] = 0;
                    }
                    advanced = true;
                } else {
                    paths[i].push(p);
                }
            }
            if !advanced {
                break;
            }
        }
        for (i, mut path) in paths.into_iter().enumerate() {
            while path.len() > 1 && path.last() == path.get(path.len() - 2) {
                path.pop();
            }
            if path.len() < 2 {
                continue;
            }
            let u = &mut self.units[i];
            u.pos = *path.last().unwrap();
            u.facing = Dir::towards(path[path.len() - 2], u.pos);
            u.moved = true;
            ev.push(BattleEvent::Moved { unit: i, path });
        }
        self.settle(pack, ev);
    }

    /// 每出一招重新查看存活目标、实际伤害及反击风险，不为已经退场的目标保留攻击。
    fn next_exchange(&self, pack: &Pack, gap: Option<Pos>) -> Option<(UnitId, UnitId)> {
        let mut best = None;
        for u in self
            .units
            .iter()
            .filter(|u| self.check_actor(u.id).is_ok() && !self.waiting_for_signal(u.id))
        {
            for target in self.attack_targets(pack, u.id, u.pos) {
                let enemy = &self.units[target];
                let f = self.attack_forecast(pack, u.id, target);
                let risk = f
                    .counter
                    .map_or(0, |c| c.damage.min(u.hp) as i64 * c.chance as i64 / 100);
                let finish = f.damage >= enemy.hp;
                let tactic = if self.formation.is_some() {
                    // 先用没有反击风险的火力压低兵力，受命追击的部队优先找指定武将。
                    let marked = u.ai == AiMode::Target
                        && u.ai_target
                            .as_deref()
                            .is_some_and(|name| enemy.matches(name));
                    let wounded =
                        90 * i64::from(enemy.max_hp - enemy.hp) / i64::from(enemy.max_hp.max(1));
                    wounded
                        + 100 * i64::from(marked)
                        + 35 * i64::from(enemy.lord)
                        + 40 * i64::from(f.counter.is_none())
                } else {
                    0
                };
                let score = (
                    gap == Some(u.pos),
                    finish,
                    f.damage.min(enemy.hp) as i64 - risk + tactic,
                    Reverse(enemy.hp),
                    Reverse(u.id),
                    Reverse(target),
                );
                if best.as_ref().is_none_or(|(prev, _, _)| score > *prev) {
                    best = Some((score, u.id, target));
                }
            }
        }
        best.map(|(_, i, t)| (i, t))
    }

    // 阵列共同行军后才按最终站位选招。出手后重算，不能跨过前一击造成的退场。
    fn pass_skill(&self, pack: &Pack) -> Option<(UnitId, String, Pos)> {
        let mut best = None;
        for u in self.units.iter().filter(|u| {
            u.officer.is_some()
                && self.check_actor(u.id).is_ok()
                && self.signature_cooldown(u.id) == 0
                && !self.waiting_for_signal(u.id)
        }) {
            let Some(s) = self.signature(pack, u.id) else {
                continue;
            };
            for aim in self.strategy_aims(pack, u.id, &s.id, u.pos) {
                let hits = self.strategy_forecast(pack, u.id, &s.id, aim);
                let value = hits
                    .iter()
                    .map(|h| {
                        let t = &self.units[h.unit];
                        if self.formation.is_some() && h.amount < 0 {
                            (-h.amount).min(t.max_hp - t.hp)
                        } else if h.amount < 0 {
                            -h.amount
                        } else {
                            h.amount.min(t.hp)
                                + if h.amount >= t.hp {
                                    1000
                                } else {
                                    super::strategy::persuasion_bonus(&s.id, t.morale).min(t.morale)
                                }
                        }
                    })
                    .sum::<i32>();
                if self.formation.is_some()
                    && value == 0
                    && hits.iter().any(|h| h.amount < 0)
                    && hits.iter().all(|h| self.units[h.unit].morale >= 100)
                {
                    continue;
                }
                // 献马即使没有伤兵，也能让尚未接敌的铁骑在下一轮追上前线。
                if s.id == "remount"
                    && value == 0
                    && self
                        .unit_at(aim)
                        .is_none_or(|id| !self.attack_targets(pack, id, aim).is_empty())
                {
                    continue;
                }
                let score = (value, Reverse(u.id), Reverse(aim));
                if best.as_ref().is_none_or(|(old, _, _, _)| score > *old) {
                    best = Some((score, u.id, s.id.clone(), aim));
                }
            }
        }
        best.map(|(_, id, skill, aim)| (id, skill, aim))
    }

    pub(super) fn advance_formation(&mut self, pack: &Pack) -> Vec<BattleEvent> {
        let mut events = vec![];
        // 移动力只发一次。再次行军仅能花费余量，混乱、已行动和未触发的守军不得补位。
        let mut remaining: Vec<_> = self
            .units
            .iter()
            .map(|u| {
                if u.moved || u.side != Side::Enemy || !u.is_active() || u.ai == AiMode::Hold {
                    0
                } else {
                    self.move_points(pack, u.id)
                }
            })
            .collect();
        let boss = self.find_unit("hua_xiong");
        let mut gap = None;
        self.march(pack, &mut remaining, None, &mut events);
        while self.outcome.is_none() {
            let start = events.len();
            if let Some((caster, (end, targets))) =
                boss.and_then(|id| self.cleave_line(pack, id).map(|l| (id, l)))
            {
                self.cast_cleave(pack, caster, end, &targets, &mut events);
            } else if let Some((unit, skill, aim)) = self.pass_skill(pack) {
                self.act_strategy(pack, unit, &skill, aim, &mut events)
                    .expect("已校验守军招式");
                self.settle(pack, &mut events);
            } else if let Some((unit, target)) = self.next_exchange(pack, gap) {
                self.act_attack(pack, unit, target, &mut events)
                    .expect("已校验阵列攻击");
                self.settle(pack, &mut events);
            } else {
                break;
            }
            if self.outcome.is_some() {
                return events;
            }
            gap = events[start..].iter().find_map(|e| match e {
                BattleEvent::Retreated { unit } => Some(self.units[*unit].pos),
                _ => None,
            });
            if gap.is_some() {
                self.march(pack, &mut remaining, gap, &mut events);
            }
        }
        if self.outcome.is_none() {
            for u in &mut self.units {
                if u.side == Side::Enemy && u.is_active() {
                    u.acted = true;
                }
            }
            self.end_phase(pack, &mut events);
        }
        events
    }
}
