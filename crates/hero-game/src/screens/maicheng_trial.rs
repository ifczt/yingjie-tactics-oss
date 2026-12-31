//! 独立试玩只调整当前进程的起点和战后去向，实战、战果和归队均走主线剧本。
use hero_core::{campaign::Node, pack::Pack, script::parse_drama};

pub(super) const START: &str = "maicheng_trial";
const BATTLE: &str = "c3_s4_b0_battle";
const REUNION: &str = "maicheng_trial_reunion";
const REVIEW: &str = "maicheng_trial_review";
const END: &str = "maicheng_trial_end";

pub(super) fn prepare(mut pack: Pack) -> Pack {
    let army = &mut pack.campaign.starting_officers;
    for officer in &pack.battles["c3_s4_b0"].deploy.required {
        if !army.contains(officer) {
            army.push(officer.clone());
        }
    }
    for id in army.iter() {
        pack.officers.get_mut(id).unwrap().level = 88;
    }
    let intro = parse_drama(
        "maicheng_trial",
        "== maicheng_trial\n@set hua_xiong_spared = 1\n",
    )
    .expect("麦城试玩起点")
    .remove(0);
    pack.scenes.insert(START.into(), intro);
    let campaign = &mut pack.campaign;
    campaign.start = START.into();
    for node in &mut campaign.nodes {
        match node {
            Node::Battle { id, next, .. } if id == BATTLE => *next = REUNION.into(),
            Node::Drama { id, next, .. } if id == "c3_s4_b0_defeat" => *next = END.into(),
            _ => {}
        }
    }
    campaign.nodes.extend([
        Node::Drama {
            id: START.into(),
            scene: START.into(),
            next: BATTLE.into(),
        },
        Node::Drama {
            id: REUNION.into(),
            scene: "c4_s1_b1_r0".into(),
            next: REVIEW.into(),
        },
        Node::Camp {
            id: REVIEW.into(),
            title: "麦城试玩 · 战后整备".into(),
            shop: vec![],
            battle: None,
            next: END.into(),
        },
        Node::Ending {
            id: END.into(),
            title: "麦城试玩结束".into(),
            scene: None,
        },
    ]);
    pack
}
