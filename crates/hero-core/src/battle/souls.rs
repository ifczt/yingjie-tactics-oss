//! 击杀按战场单位结算。姓名表补全早期剧本中没有 officer 编号的敌将。
//! 不能以名字非空、持有装备或有 person 标签作判断，普通士兵也会有这些字段。
use super::{BattleState, Unit, UnitId};
use crate::{
    battledef::Side,
    gear::SOUL,
    pack::Pack,
    script::{Cmd, DuelAct, DuelSide},
};

// battle_smith_ 标记只随战场保存，剧情同步和战败时不会写入军团。
const OBJECTIVE: &str = "battle_smith_objective";
const PAID: &str = "battle_smith_paid";

const NAMED: &[&str] = &[
    "严畯",
    "于禁",
    "冷苞",
    "刘度",
    "刘循",
    "刘晔",
    "刘璋",
    "刘璝",
    "刘贤",
    "司马师",
    "司马懿",
    "司马昭",
    "吕旷",
    "吕翔",
    "吕蒙",
    "吕虔",
    "周泰",
    "周泳",
    "周瑜",
    "夏侯兰",
    "夏侯尚",
    "夏侯德",
    "夏侯恩",
    "夏侯杰",
    "孙桓",
    "孙瑜",
    "巩志",
    "庞德",
    "张任",
    "张允",
    "张卫",
    "张武",
    "张纮",
    "张鲁",
    "徐晃",
    "徐详",
    "文聘",
    "曹丕",
    "曹休",
    "曹彰",
    "曹植",
    "曹真",
    "曹纯",
    "朱然",
    "李异",
    "杜袭",
    "杨修",
    "杨安",
    "杨怀",
    "杨昂",
    "杨松",
    "杨龄",
    "步骘",
    "毛玠",
    "满宠",
    "潘璋",
    "王威",
    "王粲",
    "蒯越",
    "蔡瑁",
    "蔡阳",
    "薛综",
    "虞翻",
    "谢旌",
    "贾诩",
    "赵范",
    "邓贤",
    "邢道荣",
    "郝昭",
    "金旋",
    "阎圃",
    "陆绩",
    "陈孙",
    "陈应",
    "陈矫",
    "韩当",
    "韩浩",
    "韩玄",
    "顾雍",
    "马延",
    "马忠",
    "高沛",
    "鲁昭",
    "鲍隆",
];

impl Unit {
    /// 一些关卡保留了同名但有独立属性和事件标签的部队（于禁、巩志）。
    /// 只共用战场形象与战法，剧情检索仍用原 officer/tag，避免单挑带走两队。
    pub fn battle_officer<'a>(&'a self, pack: &'a Pack) -> Option<&'a str> {
        self.officer.as_deref().or_else(|| {
            if !self.is_named_enemy() {
                return None;
            }
            pack.speaker_officer(&self.name).map(|o| o.id.as_str())
        })
    }

    pub fn is_named_enemy(&self) -> bool {
        self.side == Side::Enemy
            && !matches!(self.name.trim(), "" | "？？？" | "???")
            && (self.officer.is_some() || NAMED.binary_search(&self.name.as_str()).is_ok())
    }
}
impl BattleState {
    pub fn objective_souls(&self) -> i64 {
        self.flags.get(OBJECTIVE).copied().unwrap_or(0)
    }

    pub fn victory_souls_paid(&self) -> i64 {
        self.flags.get(PAID).copied().unwrap_or(0)
    }

    pub(super) fn bank_objective_souls(&mut self, amount: u32) {
        let total = self.objective_souls().saturating_add(i64::from(amount));
        self.flags.insert(OBJECTIVE.into(), total);
    }

    pub(super) fn pay_victory_souls(&mut self, pack: &Pack) {
        if self.flags.contains_key(PAID) {
            return;
        }
        let base = self.def(pack).front.map_or(0, |f| f.victory_souls);
        let amount = self.objective_souls().saturating_add(i64::from(base));
        if amount > 0 {
            self.flags.insert(PAID.into(), amount);
            self.flags
                .insert(SOUL.into(), self.flag(SOUL).saturating_add(amount));
        }
    }

    pub fn souls_gained(&self) -> i64 {
        self.flag(SOUL)
            .saturating_sub(self.start_flags.get(SOUL).copied().unwrap_or(0))
            .max(0)
    }
    pub fn soul_earned(&self, id: UnitId) -> bool {
        self.flags.contains_key(&format!("battle_smith_soul_{id}"))
    }
    pub(super) fn earn_soul(&mut self, id: UnitId) {
        if !self.units[id].is_named_enemy() || self.soul_earned(id) {
            return;
        }
        // 序列化战场保留去重标记，合入军团时只同步总余额，多次播放剧情不会累加。
        self.flags.insert(format!("battle_smith_soul_{id}"), 1);
        self.flags
            .insert(SOUL.into(), self.flag(SOUL).saturating_add(1));
    }
    /// 单挑由剧本直接移除败将，不会经过扣血。落马后获救的张辽、黄忠不计。
    /// 华雄求饶时由选择的实际执行分支结算，不能在打开选择前就发放。
    pub(super) fn duel_souls(&mut self, pack: &Pack, scene: &str) {
        if matches!(scene, "orig_c1_s3_b4_10" | "orig_c3_s0_b13_9") {
            return;
        }
        let Some(script) = pack.scene(scene) else {
            return;
        };
        let mut pair = None;
        for cmd in &script.cmds {
            match cmd {
                Cmd::Duel { left, right, .. } => pair = Some((left, right)),
                Cmd::DuelEnd => pair = None,
                Cmd::DuelAct {
                    side,
                    act: DuelAct::Fall,
                } => {
                    let Some((l, r)) = pair else { continue };
                    let who = match side {
                        DuelSide::Left => l,
                        DuelSide::Right => r,
                    };
                    if let Some(id) = self
                        .units
                        .iter()
                        .find(|u| u.is_active() && (u.matches(who) || u.name == *who))
                        .map(|u| u.id)
                    {
                        self.earn_soul(id);
                    }
                }
                _ => (),
            }
        }
    }
}
