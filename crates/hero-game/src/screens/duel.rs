//! Native duel playback for platforms without Ink and for restored duels.
mod riders;

use crate::{
    app::Ctx,
    audio::sfx,
    gfx::{Align, TextStyle},
};
use hero_core::script::{DuelAct as Act, DuelSide, DUEL_TERRAIN};
use macroquad::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
#[cfg(feature = "local-campaign")]
use std::sync::OnceLock;

const CONTACT: f32 = 0.55;

#[derive(Deserialize, Debug)]
struct Record {
    scene: String,
    a: Character,
    b: Character,
    spec: Spec,
    #[serde(default)]
    rounds: Vec<f32>,
}
#[derive(Deserialize, Debug)]
struct Character {
    id: String,
    name: String,
    stats: Stats,
}
#[derive(Deserialize, Debug)]
struct Stats {
    war: i32,
}
#[derive(Deserialize, Debug)]
struct Spec {
    field: String,
    outcome: Outcome,
}
#[derive(Deserialize, Debug)]
struct Outcome {
    start: Option<StartingHp>,
    rounds: Vec<Loss>,
}
#[derive(Deserialize, Debug)]
struct StartingHp {
    a: i32,
    b: i32,
}
#[derive(Deserialize, Debug)]
struct Loss {
    a: Hit,
    b: Hit,
}
#[derive(Deserialize, Debug)]
struct Hit {
    loss: Option<i32>,
    hp: Option<i32>,
}
// The public sample uses the native duel timeline without campaign-specific overrides.
#[cfg(not(feature = "local-campaign"))]
fn records() -> &'static [Record] {
    &[]
}

#[cfg(feature = "local-campaign")]
fn records() -> &'static [Record] {
    static BOOK: OnceLock<Vec<Record>> = OnceLock::new();
    BOOK.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../中文剧本/单挑.json"))
            .expect("单挑配置格式错误")
    })
}
pub fn background(
    bg: Option<&str>,
    left: &str,
    right: &str,
    terrain: &BTreeMap<String, String>,
) -> Option<String> {
    match bg {
        Some(DUEL_TERRAIN) => terrain
            .get(left)
            .or_else(|| terrain.get(right))
            .map(|t| format!("terrain_{t}")),
        other => other.map(str::to_owned),
    }
}
#[derive(Debug)]
pub struct DuelView {
    ids: [String; 2],
    sheets: [String; 2],
    record: Option<&'static Record>,
    field: String,
    act: Act,
    attack: usize,
    t: f32,
    duration: f32,
    clock: f32,
    from: [f32; 2],
    to: [f32; 2],
    fallen: [bool; 2],
    round: usize,
}
impl DuelView {
    pub fn new(a: &str, b: &str, bg: Option<String>) -> Self {
        let record = records().iter().find(|v| v.a.id == a && v.b.id == b);
        Self {
            ids: [a.into(), b.into()],
            sheets: [format!("duel/{a}"), format!("duel/{b}")],
            record,
            field: bg.unwrap_or_else(|| "steppe".into()),
            act: Act::Stand,
            attack: 0,
            t: 1.,
            duration: 1.,
            clock: 0.,
            from: [-4., 4.],
            to: [-4., 4.],
            fallen: [false; 2],
            round: 0,
        }
    }
    pub fn scene(&mut self, id: &str) {
        if let Some(r) = records().iter().find(|r| r.scene == id) {
            self.record = Some(r)
        }
    }
    fn art(&self) -> String {
        format!(
            "duel/{}",
            self.record.map_or(&self.field, |r| &r.spec.field)
        )
    }
    pub fn textures(&self) -> Vec<String> {
        vec![
            self.art(),
            self.sheets[0].clone(),
            self.sheets[1].clone(),
            format!("portraits/{}", self.ids[0]),
            format!("portraits/{}", self.ids[1]),
        ]
    }
    pub fn act(&mut self, side: DuelSide, act: Act) -> Option<&'static str> {
        use Act::*;
        let i = if side == DuelSide::Right { 1 } else { 0 };
        self.act = act;
        self.attack = i;
        self.t = 0.;
        self.from = self.to;
        let d = (self.to[1 - i] - self.to[i]).signum();
        self.duration = match act {
            Intro => {
                self.from = [-5.3, 5.3];
                self.to = [-3.9, 3.9];
                1.85
            }
            Exchange => {
                self.to[i] = -1.9 * d;
                self.to[1 - i] = 1.9 * d;
                1.55
            }
            Pass | Through => {
                self.to[i] = 3.9 * d;
                self.to[1 - i] = -3.9 * d;
                1.25
            }
            Follow => {
                self.to[i] = self.to[1 - i] - d * 2.9;
                0.83
            }
            Stand | Back => {
                self.to[i] = -d * 3.8;
                0.77
            }
            Charge => {
                self.to[i] = self.to[1 - i] - d * 3.1;
                0.53
            }
            Strike(_) => 0.94,
            Finish(_) => 1.3,
            Fall => {
                self.fallen[i] = true;
                1.27
            }
            Flee => {
                self.to[i] = -d * 12.;
                1.64
            }
        };
        if self.clashes() {
            if let Some(r) = self.record {
                if let (Some(&now), Some(&then)) = (
                    r.rounds.get(self.round),
                    self.round.checked_sub(1).and_then(|j| r.rounds.get(j)),
                ) {
                    if matches!(act, Strike(_)) {
                        self.duration = (now - then - 0.50).clamp(0.74, 1.45)
                    }
                }
            }
            self.round += 1;
        }
        match act {
            Intro | Charge | Follow | Pass | Through | Exchange | Flee => Some(sfx::STEP),
            Fall => Some(sfx::RETREAT),
            _ => None,
        }
    }
    fn clashes(&self) -> bool {
        matches!(
            self.act,
            Act::Exchange | Act::Pass | Act::Through | Act::Strike(_) | Act::Finish(_)
        )
    }
    /// Report contact once, including when a fast-forward frame spans the hit.
    pub fn update(&mut self, dt: f32, fast: bool) -> bool {
        let before = self.t;
        let elapsed = if fast {
            (1. - self.t) * self.duration
        } else {
            dt.min((1. - self.t) * self.duration)
        };
        self.clock += elapsed;
        self.t = if fast {
            1.
        } else {
            (self.t + elapsed / self.duration).min(1.)
        };
        !fast
            && self.clashes()
            && !self.fallen.contains(&true)
            && before < CONTACT
            && self.t >= CONTACT
    }
    pub fn busy(&self) -> bool {
        self.t < 1.
    }
    fn health(&self) -> [i32; 2] {
        let Some(r) = self.record else {
            return self.fallen.map(|fallen| if fallen { 0 } else { 90 });
        };
        let mut hp = match &r.spec.outcome.start {
            Some(start) => [start.a, start.b],
            None => [r.a.stats.war, r.b.stats.war],
        };
        let count = if self.fallen.contains(&true) || self.act == Act::Flee {
            r.spec.outcome.rounds.len()
        } else {
            self.round
                .saturating_sub(usize::from(self.clashes() && self.t < CONTACT))
        };
        for h in r.spec.outcome.rounds.iter().take(count) {
            for (i, v) in [&h.a, &h.b].iter().enumerate() {
                hp[i] = v.hp.unwrap_or(hp[i] - v.loss.unwrap_or(0)).max(0)
            }
        }
        hp
    }
    fn hud(&self, ctx: &Ctx) {
        let gold = Color::from_hex(0xffdfa3);
        let style = TextStyle::main(gold).shadow(BLACK);
        let hp = self.health();
        for j in 0..16 {
            draw_rectangle(
                0.,
                j as f32 * 4.,
                640.,
                4.,
                Color::new(0.07, 0.035, 0.02, (16 - j) as f32 / 24.),
            )
        }
        let names = if let Some(r) = self.record {
            [r.a.name.as_str(), r.b.name.as_str()]
        } else {
            std::array::from_fn(|i| {
                ctx.pack
                    .as_ref()
                    .and_then(|p| p.officer(&self.ids[i]))
                    .map_or(self.ids[i].as_str(), |o| o.name.as_str())
            })
        };
        for i in 0..2 {
            let x = if i == 0 { 53. } else { 326. };
            let frac = hp[i] as f32 / 100.;
            draw_rectangle(x, 33., 260., 6., Color::new(0., 0., 0., 0.55));
            draw_rectangle(
                x + if i == 0 { 260. * (1. - frac) } else { 0. },
                33.,
                260. * frac,
                6.,
                Color::from_hex(if i == 0 { 0x088674 } else { 0xc44125 }),
            );
            draw_line(x, 33., x + 260., 33., 0.8, gold);
            ctx.gfx.text_aligned(
                names[i],
                x,
                15.,
                260.,
                if i == 0 { Align::Left } else { Align::Right },
                style,
            );
            if let Some(p) = ctx.media.portrait(&self.ids[i]) {
                let r = Rect::new(if i == 0 { 9. } else { 593. }, 6., 38., 49.);
                crate::ui::hd::fit(&p, r);
                crate::ui::hd::border(ctx, r, "portrait", 6.);
            }
        }
        ctx.gfx
            .text_aligned("单 骑 交 锋", 208., 10., 224., Align::Center, style);
        ctx.gfx.text_aligned(
            &format!("{}  ◆  {}", hp[0], hp[1]),
            233.,
            40.,
            174.,
            Align::Center,
            style,
        );
    }
    pub fn draw(&self, ctx: &Ctx, _area: Rect) {
        let screen = ctx.gfx.screen();
        if let Some(t) = ctx.media.texture(&self.art()) {
            crate::ui::hd::fit(&t, screen)
        } else {
            draw_rectangle(0., 0., screen.w, screen.h, Color::from_hex(0x342019))
        }
        self.draw_riders(ctx);
        self.hud(ctx);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn all_duels_have_valid_actors() {
        assert_eq!(records().len(), 76);
        for r in records() {
            assert!(!r.a.name.is_empty() && !r.b.name.is_empty());
            assert!(!r.spec.outcome.rounds.is_empty());
            assert!(r.rounds.windows(2).all(|v| v[0] <= v[1]));
        }
    }
    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn hulao_challengers_are_driven_off_alive() {
        for who in ["zhang_fei", "guan_yu", "liu_bei", "gongsun_zan", "tao_qian"] {
            let mut duel = DuelView::new("lu_bu", who, None);
            let scene = format!("hulao_vs_{who}");
            duel.scene(&scene);
            let record = duel.record.unwrap();
            assert_eq!(record.scene, scene);
            assert_eq!(record.a.id, "lu_bu");
            assert_eq!(record.b.id, who);
            duel.act(DuelSide::Right, Act::Flee);
            duel.update(0., true);
            let [lu, opponent] = duel.health();
            assert!(lu > opponent && opponent > 0);
            assert_eq!(duel.fallen, [false; 2]);
        }
    }
    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn plea_stops_while_hua_xiong_is_still_alive() {
        let mut duel = DuelView::new("guan_yu", "hua_xiong", None);
        duel.scene("sishui_hua_xiong_plea");
        assert_eq!(duel.health(), [98, 9]);
        for act in [
            Act::Exchange,
            Act::Strike(4),
            Act::Strike(6),
            Act::Strike(8),
        ] {
            duel.act(DuelSide::Left, act);
            duel.update(0., true);
        }
        assert_eq!(duel.health(), [98, 1]);
    }
    #[test]
    fn skip_and_play_agree() {
        let mut a = DuelView::new("guan_yu", "hua_xiong", None);
        let mut b = DuelView::new("guan_yu", "hua_xiong", None);
        let textures = a.textures();
        assert!(textures.iter().any(|k| k == "duel/guan_yu"));
        assert!(textures.iter().any(|k| k == "duel/hua_xiong"));
        for e in [
            Act::Intro,
            Act::Exchange,
            Act::Charge,
            Act::Strike(6),
            Act::Through,
            Act::Fall,
        ] {
            let side = if e == Act::Fall {
                DuelSide::Right
            } else {
                DuelSide::Left
            };
            a.act(side, e);
            b.act(side, e);
            b.update(0., true);
            while a.busy() {
                a.update(0.017, false);
            }
            assert_eq!(a.health(), b.health());
            assert_eq!(a.to, b.to);
        }
        assert_eq!(a.health()[1], 0);
        a.act(DuelSide::Left, Act::Stand);
        a.update(0., true);
        assert_eq!(a.health()[1], 0);
    }
}
