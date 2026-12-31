//! 每阶三项试炼并行。战中只记本场战绩，首胜时才结算累计数和单场条件。
use super::Line;
use crate::{
    battle::{BattleEvent, BattleState, Outcome, Unit, UnitState},
    battledef::Side,
    campaign::CampaignState,
    pack::Pack,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trial {
    pub name: &'static str,
    pub tasks: [Objective; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Objective {
    pub key: &'static str,
    pub task: &'static str,
    pub goal: i64,
    rule: Rule,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    Total(&'static str),
    InOneBattle(&'static str, i64),
    AidNoLoss,
    RescueAndRally,
    RescueNoLoss,
    HealthyFinisher,
    GeneralFollowUp,
    LastStand,
    Breakthrough,
    HoldTheLine,
    Undefeated,
}

impl Objective {
    pub fn progress(self, c: &CampaignState) -> i64 {
        c.flag(self.key).clamp(0, self.goal)
    }
    pub fn survival(self) -> bool {
        self.rule == Rule::Undefeated
    }
}
impl Trial {
    pub fn completed(self, c: &CampaignState) -> usize {
        self.tasks
            .iter()
            .filter(|t| t.progress(c) == t.goal)
            .count()
    }
    pub fn ready(self, c: &CampaignState) -> bool {
        self.completed(c) == self.tasks.len()
    }
    pub fn resets_on_death(self) -> bool {
        self.tasks.iter().any(|t| t.survival())
    }
}

// 本场统计与军团进度分开。只有与旧试炼完全同义的累计项才沿用旧存档键。
const KIND: &str = "battle_career_kind";
const RALLY: &str = "battle_career_rally";
const RALLY3: &str = "battle_career_rally3";
const RALLY4: &str = "battle_career_rally4";
const RALLY5: &str = "battle_career_rally5";
const HEAL: &str = "battle_career_heal";
const RESCUE: &str = "battle_career_rescue";
const PATIENT: &str = "battle_career_patient_";
const CRESCENT: &str = "battle_career_crescent";
const GENERAL: &str = "battle_career_general";
const GENERAL_TURN: &str = "battle_career_general_turn";
const BLADE: &str = "battle_career_blade";
const SWEEP2: &str = "battle_career_sweep2";
const SWEEP3: &str = "battle_career_sweep3";
const FOLLOW_UP: &str = "battle_career_follow_up";
const GENERAL_SWEEP3: &str = "battle_career_general_sweep3";
const GUAN_KILLS: &str = "battle_career_guan_kills";
const COUNTER: &str = "battle_career_counter";
const COUNTERS_BY_TURN: &str = "battle_career_counters_turn_";
const PIERCE: &str = "battle_career_pierce";
const LOW_ATTACK: &str = "battle_career_low_attack";
const LOW_PIERCE: &str = "battle_career_low_pierce";
const ZHANG_KILLS: &str = "battle_career_zhang_kills";
const LOW_FINISH: &str = "battle_career_low_finish";
const HEALTHY_FINISH: &str = "battle_career_healthy_finish";

impl Line {
    pub fn officer(self) -> &'static str {
        match self {
            Self::Liu => "liu_bei",
            Self::Guan => "guan_yu",
            Self::Zhang => "zhang_fei",
        }
    }

    pub fn trial(self, tier: u8) -> Option<Trial> {
        use Rule::*;
        let obj = |key, task, goal, rule| Objective {
            key,
            task,
            goal,
            rule,
        };
        let (name, tasks) = match (self, tier) {
            (Self::Liu, 1) => (
                "仁心济困",
                [
                    obj(
                        "career_liu_2",
                        "仁心为其他友军回兵（人次）",
                        100,
                        Total(KIND),
                    ),
                    obj(
                        "career_liu_2_rally",
                        "一次鼓舞为至少 3 队友军回兵（次）",
                        12,
                        Total(RALLY3),
                    ),
                    obj(
                        "career_liu_2_aid",
                        "单场仁心救治至少 2 队兵力≤50%的友军，我军零阵亡（场）",
                        5,
                        AidNoLoss,
                    ),
                ],
            ),
            (Self::Liu, 2) => (
                "临危授命",
                [
                    obj(
                        "career_liu_3_rally",
                        "鼓舞为其他友军回兵（人次）",
                        150,
                        Total(RALLY),
                    ),
                    obj(
                        "career_liu_3_rescue",
                        "仁心救治兵力不高于 25% 的友军（人次）",
                        20,
                        Total(RESCUE),
                    ),
                    obj(
                        "career_liu_3_rescue_pair",
                        "单场仁心救治至少 2 队兵力≤25%的友军，鼓舞回兵至少 12 人次（场）",
                        5,
                        RescueAndRally,
                    ),
                ],
            ),
            (Self::Liu, 3) => (
                "仁德济世",
                [
                    obj(
                        "career_liu_4",
                        "仁心或鼓舞为其他友军回兵（人次）",
                        240,
                        Total(HEAL),
                    ),
                    obj(
                        "career_liu_4_rally",
                        "一次鼓舞为至少 4 队友军回兵（次）",
                        24,
                        Total(RALLY4),
                    ),
                    obj(
                        "career_liu_4_rescue_three",
                        "单场仁心救 3 队兵力≤25%的友军，鼓舞一次回兵 5 队，我军零阵亡（场）",
                        3,
                        RescueNoLoss,
                    ),
                ],
            ),
            (Self::Guan, 1) => (
                "青龙试刃",
                [
                    obj(
                        "career_guan_2_cut",
                        "武圣断岳歼敌（队）",
                        100,
                        Total(CRESCENT),
                    ),
                    obj(
                        "career_guan_2_sweep",
                        "一次普攻含横扫歼敌至少 2 队（次）",
                        15,
                        Total(SWEEP2),
                    ),
                    obj(
                        "career_guan_2_ten",
                        "单场歼敌至少 10 队且胜利时兵力不低于 80%（场）",
                        5,
                        HealthyFinisher,
                    ),
                ],
            ),
            (Self::Guan, 2) => (
                "横刀斩将",
                [
                    obj(
                        "career_guan_3_blade",
                        "普攻或横扫歼敌（队）",
                        120,
                        Total(BLADE),
                    ),
                    obj(
                        "career_guan_3_general",
                        "武圣断岳击杀具名敌将（人）",
                        15,
                        Total(GENERAL),
                    ),
                    obj(
                        "career_guan_3_three_chases",
                        "断岳再动后普攻歼敌至少 2 队，单场达成 3 次（场）",
                        5,
                        InOneBattle(FOLLOW_UP, 3),
                    ),
                ],
            ),
            (Self::Guan, 3) => (
                "威震华夏",
                [
                    obj("career_guan_4", "武圣断岳歼敌（队）", 150, Total(CRESCENT)),
                    obj(
                        "career_guan_4_sweep",
                        "一次普攻含横扫歼敌至少 3 队（次）",
                        24,
                        Total(SWEEP3),
                    ),
                    obj(
                        "career_guan_4_general_sweep",
                        "单场歼敌至少 20 队，且断岳斩将后再动普攻歼敌至少 3 队（场）",
                        3,
                        GeneralFollowUp,
                    ),
                ],
            ),
            (Self::Zhang, 1) => (
                "背水一战",
                [
                    obj(
                        "career_zhang_2_counter",
                        "反击歼敌（队）",
                        100,
                        Total(COUNTER),
                    ),
                    obj(
                        "career_zhang_2_low",
                        "存活获胜且剩余兵力不高于 10%（场）",
                        1,
                        LastStand,
                    ),
                    obj(
                        "career_zhang_2_alive",
                        "本轮试炼从未阵亡，直至激发",
                        1,
                        Undefeated,
                    ),
                ],
            ),
            (Self::Zhang, 2) => (
                "血战突围",
                [
                    obj(
                        "career_zhang_3_pierce",
                        "丈八破阵歼敌（队）",
                        60,
                        Total(PIERCE),
                    ),
                    obj(
                        "career_zhang_3_breakthrough",
                        "单场反击歼敌至少 6 队、丈八破阵至少 3 队，存活获胜（场）",
                        5,
                        Breakthrough,
                    ),
                    obj(
                        "career_zhang_3_low",
                        "兵力不高于 20% 时主动普攻歼敌（队）",
                        16,
                        Total(LOW_ATTACK),
                    ),
                ],
            ),
            (Self::Zhang, 3) => (
                "万夫莫当",
                [
                    obj(
                        "career_zhang_4_counter",
                        "反击歼敌（队）",
                        150,
                        Total(COUNTER),
                    ),
                    obj(
                        "career_zhang_4_low",
                        "兵力不高于 20% 时用丈八破阵歼敌（队）",
                        24,
                        Total(LOW_PIERCE),
                    ),
                    obj(
                        "career_zhang_4_hold",
                        "单场歼敌≥15队，单回合反击歼敌≥3队，胜时兵力≤10%（场）",
                        3,
                        HoldTheLine,
                    ),
                ],
            ),
            _ => return None,
        };
        Some(Trial { name, tasks })
    }
}

pub(crate) fn pending(key: &str) -> bool {
    key.starts_with("battle_career_")
}

fn ratio(u: &Unit, pct: i64) -> std::cmp::Ordering {
    (i64::from(u.hp) * 100).cmp(&(i64::from(u.max_hp) * pct))
}
fn fallen(u: &Unit) -> bool {
    u.hp == 0 && u.state == UnitState::Retreated
}
fn add(b: &mut BattleState, stat: impl Into<String>, n: i64) {
    if n > 0 {
        let sum = b.flags.entry(stat.into()).or_default();
        *sum = sum.saturating_add(n);
    }
}

// 人次可累计，同场救援按部队去重。只保留该队接受仁心前达到过的最低兵力档。
fn record_patient(b: &mut BattleState, unit: usize, healed: i32) {
    let target = &b.units[unit];
    let before = i64::from(target.hp - healed);
    let max = i64::from(target.max_hp);
    if before * 2 > max {
        return;
    }
    let threshold = if before * 4 <= max {
        add(b, RESCUE, 1);
        25
    } else {
        50
    };
    let band = b
        .flags
        .entry(format!("{PATIENT}{unit}"))
        .or_insert(threshold);
    *band = (*band).min(threshold);
}

/// 一次指令只含一次主动攻击及其横扫、反击，或一次施策。先于本次行动升级回血。
pub(crate) fn record(b: &mut BattleState, events: &[BattleEvent]) {
    let mut blade = 0;
    let mut follow_up = false;
    for ev in events {
        let actor = match ev {
            BattleEvent::StrategyUsed { caster, .. } => *caster,
            BattleEvent::Strike { attacker, .. } => *attacker,
            _ => continue,
        };
        let u = &b.units[actor];
        let Some(line) = Line::of(&u.class) else {
            continue;
        };
        if u.side != Side::Player || u.officer.as_deref() != Some(line.officer()) {
            continue;
        }
        let low = !ratio(u, 20).is_gt();
        let slain = |id: usize| b.units[id].side == Side::Enemy && fallen(&b.units[id]);
        match ev {
            BattleEvent::Strike {
                defender,
                damage,
                counter,
                ..
            } if *damage > 0 && slain(*defender) => match line {
                Line::Guan => {
                    add(b, GUAN_KILLS, 1);
                    if !counter {
                        blade += 1;
                        follow_up = !b.sundering_ready(actor);
                    }
                }
                Line::Zhang => {
                    add(b, ZHANG_KILLS, 1);
                    if *counter {
                        add(b, COUNTER, 1);
                        // 以回合分开记录，战中存档后仍能接着计算本回合的反击。
                        add(b, format!("{COUNTERS_BY_TURN}{}", b.turn), 1);
                    } else if low {
                        add(b, LOW_ATTACK, 1);
                    }
                }
                Line::Liu => {}
            },
            BattleEvent::StrategyUsed { strategy, hits, .. } => {
                let mut healed = 0;
                for h in hits.iter().filter(|h| h.success && h.unit != actor) {
                    let target = &b.units[h.unit];
                    if line == Line::Liu && h.healed > 0 && target.side != Side::Enemy {
                        healed += 1;
                        if strategy == "kind_heal" {
                            record_patient(b, h.unit, h.healed);
                        }
                    } else if h.damage > 0 && target.side == Side::Enemy && fallen(target) {
                        match line {
                            Line::Guan => {
                                let named = target.is_named_enemy();
                                add(b, GUAN_KILLS, 1);
                                if strategy == "crescent" {
                                    add(b, CRESCENT, 1);
                                    add(b, GENERAL, i64::from(named));
                                    if named {
                                        b.flags.insert(GENERAL_TURN.into(), i64::from(b.turn));
                                    }
                                }
                            }
                            Line::Zhang => {
                                add(b, ZHANG_KILLS, 1);
                                if strategy == "pierce" {
                                    add(b, PIERCE, 1);
                                    add(b, LOW_PIERCE, i64::from(low));
                                }
                            }
                            Line::Liu => {}
                        }
                    }
                }
                if healed > 0 && matches!(strategy.as_str(), "kind_heal" | "rally_army") {
                    add(b, HEAL, healed);
                    if strategy == "kind_heal" {
                        add(b, KIND, healed);
                    } else {
                        add(b, RALLY, healed);
                        add(b, RALLY3, i64::from(healed >= 3));
                        add(b, RALLY4, i64::from(healed >= 4));
                        add(b, RALLY5, i64::from(healed >= 5));
                    }
                }
            }
            _ => {}
        }
    }
    add(b, BLADE, blade);
    add(b, SWEEP2, i64::from(blade >= 2));
    add(b, SWEEP3, i64::from(blade >= 3));
    // 一刀连同横扫只算一次。再动沿用断岳本身的回合记录，跨回合不能续接。
    if follow_up && blade >= 2 {
        add(b, FOLLOW_UP, 1);
        if blade >= 3 && b.flags.get(GENERAL_TURN) == Some(&i64::from(b.turn)) {
            add(b, GENERAL_SWEEP3, 1);
        }
    }
}

/// 先锁定胜利瞬间的比例，避免战后奖励经验导致升级回兵，误判残兵或满兵条件。
pub(crate) fn before_rewards(b: &mut BattleState) {
    for (line, stat, pct) in [
        (Line::Zhang, LOW_FINISH, 10),
        (Line::Guan, HEALTHY_FINISH, 80),
    ] {
        if let Some(u) = deployed(b, line).filter(|u| u.is_active() && u.hp > 0) {
            let ok = if line == Line::Zhang {
                !ratio(u, pct).is_gt()
            } else {
                !ratio(u, pct).is_lt()
            };
            b.flags.insert(stat.into(), i64::from(ok));
        }
    }
}

fn deployed(b: &BattleState, line: Line) -> Option<&Unit> {
    b.units.iter().find(|u| {
        u.side == Side::Player
            && u.officer.as_deref() == Some(line.officer())
            && Line::of(&u.class) == Some(line)
            && u.state != UnitState::Hidden
    })
}

impl Rule {
    fn earned(self, b: &BattleState, u: &Unit) -> i64 {
        let n = |k: &str| b.flags.get(k).copied().unwrap_or_default().max(0);
        let alive = u.is_active() && u.hp > 0;
        let safe = || !b.units.iter().any(|v| v.side == Side::Player && fallen(v));
        let patients = |pct| {
            b.flags
                .iter()
                .filter(|(k, v)| k.starts_with(PATIENT) && **v <= pct)
                .count()
        };
        let finish = |key: &str, fallback| b.flags.get(key).map_or(fallback, |&n| n == 1);
        let last_stand = || alive && finish(LOW_FINISH, !ratio(u, 10).is_gt());
        i64::from(match self {
            Self::Total(stat) => return n(stat),
            Self::InOneBattle(stat, count) => alive && n(stat) >= count,
            Self::AidNoLoss => alive && patients(50) >= 2 && safe(),
            Self::RescueAndRally => alive && patients(25) >= 2 && n(RALLY) >= 12,
            Self::RescueNoLoss => alive && patients(25) >= 3 && n(RALLY5) > 0 && safe(),
            Self::HealthyFinisher => {
                alive && n(GUAN_KILLS) >= 10 && finish(HEALTHY_FINISH, !ratio(u, 80).is_lt())
            }
            Self::GeneralFollowUp => alive && n(GUAN_KILLS) >= 20 && n(GENERAL_SWEEP3) > 0,
            Self::LastStand => last_stand(),
            Self::Breakthrough => alive && n(COUNTER) >= 6 && n(PIERCE) >= 3,
            Self::HoldTheLine => {
                last_stand()
                    && n(ZHANG_KILLS) >= 15
                    && b.flags
                        .iter()
                        .any(|(key, &kills)| key.starts_with(COUNTERS_BY_TURN) && kills >= 3)
            }
            Self::Undefeated => alive,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrialUpdate {
    pub line: Line,
    pub trial: Trial,
    pub after: [i64; 3],
    pub reset: bool,
}

impl CampaignState {
    /// 战报与存档共用计算。张飞「背水一战」若阵亡，本轮三项作废，下一场重新挑战。
    pub fn trial_updates(&self, p: &Pack, b: &BattleState) -> Vec<TrialUpdate> {
        if b.outcome.is_none() || self.battles_won.contains(&b.battle_id) {
            return Vec::new();
        }
        [Line::Liu, Line::Guan, Line::Zhang]
            .into_iter()
            .filter_map(|line| {
                let o = self.officer(line.officer())?;
                let u = deployed(b, line)?;
                if o.away || o.class != u.class {
                    return None;
                }
                let trial = line.trial(p.class(&u.class)?.tier)?;
                let reset = trial.resets_on_death() && fallen(u);
                if !reset && b.outcome != Some(Outcome::Victory) {
                    return None;
                }
                let before = trial.tasks.map(|t| t.progress(self));
                let after = if reset {
                    [0; 3]
                } else {
                    trial.tasks.map(|t| {
                        t.progress(self)
                            .saturating_add(t.rule.earned(b, u))
                            .min(t.goal)
                    })
                };
                (reset || after != before).then_some(TrialUpdate {
                    line,
                    trial,
                    after,
                    reset,
                })
            })
            .collect()
    }
}
