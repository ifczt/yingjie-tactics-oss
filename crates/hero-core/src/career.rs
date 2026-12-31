//! 兵种路线。存档只记当前兵种，能力由兵种派生，转职不会反复叠加数值。
use crate::{campaign::CampaignState, pack::Pack};
mod trials;
pub use trials::{Objective, Trial, TrialUpdate};
pub(crate) use trials::{before_rewards, pending, record};
pub const RANKS: [u32; 3] = [30, 90, 120];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Guan,
    Zhang,
    Liu,
}
impl Line {
    pub fn of(class: &str) -> Option<Self> {
        match class.strip_suffix("_master").unwrap_or(class) {
            "azure_dragon" | "azure_dragon_elite" | "azure_dragon_storm" | "azure_dragon_wall" => {
                Some(Self::Guan)
            }
            "serpent_guard"
            | "serpent_guard_elite"
            | "serpent_guard_fury"
            | "serpent_guard_iron" => Some(Self::Zhang),
            "benevolent_guard"
            | "benevolent_guard_elite"
            | "benevolent_guard_sage"
            | "benevolent_guard_banner" => Some(Self::Liu),
            _ => None,
        }
    }
    fn classes(self) -> [&'static str; 4] {
        match self {
            Self::Guan => [
                "azure_dragon",
                "azure_dragon_elite",
                "azure_dragon_storm",
                "azure_dragon_wall",
            ],
            Self::Zhang => [
                "serpent_guard",
                "serpent_guard_elite",
                "serpent_guard_fury",
                "serpent_guard_iron",
            ],
            Self::Liu => [
                "benevolent_guard",
                "benevolent_guard_elite",
                "benevolent_guard_sage",
                "benevolent_guard_banner",
            ],
        }
    }
}
pub fn critical(class: &str) -> i32 {
    match class.strip_suffix("_master").unwrap_or(class) {
        "serpent_guard" => 45,
        "serpent_guard_fury" => 60,
        "serpent_guard_elite" | "serpent_guard_iron" => 50,
        _ => 0,
    }
}
pub fn aura(class: &str) -> Option<(i32, i32, i32)> {
    match class.strip_suffix("_master").unwrap_or(class) {
        "benevolent_guard" => Some((2, 6, 8)),
        "benevolent_guard_elite" => Some((2, 7, 8)),
        "benevolent_guard_sage" => Some((2, 8, 8)),
        "benevolent_guard_banner" => Some((3, 7, 14)),
        _ => None,
    }
}
pub const TIGERS: [&str; 3] = ["tiger_bronze", "tiger_silver", "tiger_gold"];

/// 每三场首胜发一枚。军需铺始终可以补购，旧档不依赖补发。
pub fn tiger_reward(p: &Pack, wins: usize) -> Option<&'static str> {
    if wins == 0 || wins % 3 != 0 {
        return None;
    }
    let key = TIGERS[if wins <= 15 {
        0
    } else if wins <= 30 {
        1
    } else {
        2
    }];
    p.item(key).map(|_| key)
}

pub fn tiger_for(tier: u8) -> Option<&'static str> {
    TIGERS.get(tier.checked_sub(1)? as usize).copied()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Requirement {
    Item(String),
    Trial(Trial),
    /// 已经激发了这一阶的专精，允许在本阶两个分支间切换。
    Unlocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Course {
    pub target: String,
    pub action: &'static str,
    pub level: u32,
    pub need: Requirement,
}
impl Course {
    pub fn locked(&self, p: &Pack, c: &CampaignState, lv: u32) -> Option<String> {
        if lv < self.level {
            return Some(format!(
                "需要 {} 级，还差 {} 级",
                self.level,
                self.level - lv
            ));
        }
        match &self.need {
            Requirement::Trial(t) if !t.ready(c) => Some(format!(
                "「{}」已完成 {}/3 项，三项全成后方可激发",
                t.name, t.completed(c)
            )),
            Requirement::Item(key) if c.item_count(key) == 0 => Some(format!(
                "缺少{}，可到军需铺购买",
                p.item(key).map_or(key.as_str(), |i| &i.name)
            )),
            _ => None,
        }
    }
}
pub(crate) const REGULAR: [[&str; 4]; 4] = [
    [
        "short_infantry",
        "long_infantry",
        "chariot",
        "chariot_master",
    ],
    [
        "light_cavalry",
        "heavy_cavalry",
        "guard_cavalry",
        "guard_cavalry_master",
    ],
    ["archer", "crossbow", "catapult", "catapult_master"],
    ["bandit", "brigand", "outlaw", "outlaw_master"],
];
/// 转职书只横向变换兵种，不允许绕过等级门槛。
pub fn manual_target(
    pack: &Pack,
    current: &str,
    base: &str,
    level: u32,
) -> Result<String, &'static str> {
    if pack.item(TIGERS[0]).is_none() {
        return Ok(base.into());
    }
    let tier = pack.class(current).ok_or("找不到当前兵种")?.tier;
    if !(1..=4).contains(&tier) {
        return Err("兵阶无效");
    }
    let n = (tier - 1) as usize;
    if level < [RANKS[0], RANKS[0], RANKS[1], RANKS[2]][n] {
        return Err("尚未达到该兵阶的转职等级");
    }
    let dest = if let Some(line) = REGULAR.iter().find(|l| l[0] == base) {
        line[n].to_string()
    } else if n == 0 {
        base.into()
    } else {
        format!("{base}_{tier}")
    };
    if dest == current {
        return Err("已经是该兵种");
    }
    if pack.class(&dest).is_none_or(|cl| cl.tier != tier) {
        return Err("此兵种没有对应兵阶");
    }
    Ok(dest)
}
impl CampaignState {
    pub fn courses(&self, pack: &Pack, id: &str) -> Vec<Course> {
        let mut out = Vec::new();
        let Some(u) = self.officer(id).filter(|u| !u.away) else {
            return out;
        };
        let Some(c) = pack.class(&u.class) else {
            return out;
        };
        let mut add = |action, target: &str, level, need| {
            if target != u.class && pack.class(target).is_some() {
                out.push(Course {
                    target: target.into(),
                    action,
                    level,
                    need,
                });
            }
        };
        if let Some(line) = Line::of(&u.class) {
            if line.officer() != id {
                return out;
            }
            let [base, elite, a, b] = line.classes();
            let [first, second, last] = RANKS;
            if let Some(t) = line.trial(c.tier) {
                if u.class == base {
                    add("激发", elite, first, Requirement::Trial(t));
                } else if u.class == elite {
                    add("激发", a, second, Requirement::Trial(t));
                    add("激发", b, second, Requirement::Trial(t));
                } else {
                    add(
                        "激发",
                        &format!("{}_master", u.class),
                        last,
                        Requirement::Trial(t),
                    );
                    add(
                        "切换专精",
                        if u.class == a { b } else { a },
                        second,
                        Requirement::Unlocked,
                    );
                }
            } else if let Some(path) = u.class.strip_suffix("_master") {
                let other = if path == a { b } else { a };
                add(
                    "切换专精",
                    &format!("{other}_master"),
                    last,
                    Requirement::Unlocked,
                );
            }
        } else if pack.officer(id).is_some_and(|d| !d.fixed_class)
            && pack.item(TIGERS[0]).is_some()
            && (1..=4).contains(&c.tier)
        {
            if let Some(pr) = &c.promote {
                // 优先使用已持有的专用道具，通用虎符可留给其他武将。
                let key = if self.item_count(&pr.item) > 0 {
                    &pr.item[..]
                } else {
                    tiger_for(c.tier).unwrap_or(&pr.item)
                };
                add("升阶", &pr.to, pr.level, Requirement::Item(key.into()));
            }
            let level = [30, 30, 90, 120][c.tier as usize - 1];
            for i in pack.items.values() {
                for e in &i.effects {
                    if let crate::data::Effect::ChangeClass { to } = e {
                        if let Ok(dest) = manual_target(pack, &u.class, to, level) {
                            add("转职", &dest, level, Requirement::Item(i.id.clone()));
                        }
                    }
                }
            }
            out.sort_by_key(|r| {
                (
                    r.action != "升阶",
                    matches!(&r.need,Requirement::Item(k) if self.item_count(k)==0),
                )
            });
        }
        out
    }

    /// 预览可查看未解锁路线，仅返回副本，装备按正式换职规则处理。
    pub fn preview_course(
        &self,
        p: &Pack,
        id: &str,
        target: &str,
    ) -> Option<crate::campaign::OfficerState> {
        let route = self
            .courses(p, id)
            .into_iter()
            .find(|r| r.target == target)?;
        let mut copy = self.clone();
        copy.change_class(p, id, route.target);
        copy.officer(id).cloned()
    }

    pub fn train(&mut self, pack: &Pack, id: &str, target: &str) -> Result<(), String> {
        let course = self
            .courses(pack, id)
            .into_iter()
            .find(|c| c.target == target)
            .ok_or("当前兵种不能转到这个方向")?;
        let lv = self.officer(id).ok_or("武将不在营中")?.level;
        if let Some(reason) = course.locked(pack, self, lv) {
            return Err(reason);
        }
        match course.need {
            Requirement::Item(key) => self.use_item(pack, id, &key).map_err(|e| e.to_string()),
            Requirement::Trial(_) | Requirement::Unlocked => {
                self.change_class(pack, id, course.target);
                Ok(())
            }
        }
    }
}
