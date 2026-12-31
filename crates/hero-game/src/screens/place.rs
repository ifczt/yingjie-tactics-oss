//! A campaign node owns its walk grid and the drama runner. A trigger always runs
//! against the session's campaign, including choices, item grants and route flags.
use super::{
    camp, drama::DramaScreen, error::ErrorScreen, saveload::SaveLoadScreen,
    settings::SettingsScreen,
};
use crate::{
    app::{Ctx, Screen, Transition},
    flow::{self, Flow},
    input::Dir,
    quicksave::ResumePoint,
    ui::dialogue::{DialogueBox, DialogueEvent},
    walking::*,
};
use hero_core::save::SceneResume;
use macroquad::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::Arc};
mod adjust;
mod paint;
#[derive(Serialize, Deserialize, Default)]
struct Checkpoint {
    state: State,
    scene: Option<SceneResume>,
    route: VecDeque<Tile>,
    target: Option<Action>,
    motion: Option<Motion>,
    next: bool,
    end: bool,
    prompt: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
enum Action {
    Talk(String),
    Door(usize),
    Exit,
    Gate,
    City(usize),
}
#[derive(Serialize, Deserialize)]
struct Motion {
    who: String,
    from: Tile,
    to: Tile,
    time: f32,
    dir: u8,
    script: bool,
    #[serde(default)]
    remaining: VecDeque<Tile>,
}
struct PlaceScreen {
    world: Arc<World>,
    place: Arc<Place>,
    roads: Area,
    cp: Checkpoint,
    drama: Option<DramaScreen>,
    message: Option<DialogueBox>,
    menu: bool,
    hover: Option<String>,
    drill: Option<f32>,
    draft: Option<adjust::Draft>,
}
pub fn open(ctx: &mut Ctx, id: &str) -> Box<dyn Screen> {
    match PlaceScreen::load(ctx, id) {
        Ok(s) => Box::new(s),
        Err(e) => Box::new(ErrorScreen::recoverable("场景载入失败", vec![e])),
    }
}
impl PlaceScreen {
    fn load(ctx: &mut Ctx, id: &str) -> Result<Self, String> {
        let pack = ctx.pack.as_ref().ok_or("数据未载入")?;
        let world = pack.world.clone().ok_or("找不到城镇数据")?;
        let place = pack.places.get(id).cloned().ok_or("找不到场景脚本")?;
        let ch = world
            .chapter
            .iter()
            .find(|c| c.file == place.file)
            .ok_or("缺少章节")?;
        let roads = world
            .map
            .iter()
            .find(|m| m.id == ch.map)
            .ok_or("缺少行军地图")?;
        let roads = Area {
            id: 0,
            scene: roads.id.clone(),
            label: "行军".into(),
            exit: None,
            walk: roads.roads.clone(),
        };
        let mut cp: Checkpoint = match ctx
            .session
            .as_ref()
            .and_then(|s| s.campaign.place_state.as_ref())
        {
            Some(data) => serde_json::from_str(data).map_err(|_| "无法读取城镇进度")?,
            None => Checkpoint {
                state: State::start(&place),
                ..Default::default()
            },
        };
        if cp.state.id != place.id || cp.state.stage >= place.stage.len() {
            return Err("存档与当前剧本不符".into());
        }
        if let Some(bgm) = &cp.state.bgm {
            ctx.audio.play_bgm(bgm)
        }
        let drama = if let Some(scene) = cp.scene.take() {
            if scene.fingerprint.as_ref().is_some_and(|f| {
                pack.scene(&scene.runner.scene)
                    .is_none_or(|s| s.fingerprint() != *f)
            }) {
                return Err("演出脚本有变动，请读取场景开始前的存档".into());
            }
            if !place.stage[cp.state.stage]
                .all()
                .any(|t| t.scene == scene.runner.scene)
            {
                return Err("剧情记录已更改".into());
            }
            Some(DramaScreen::restore(ctx, scene))
        } else {
            None
        };
        let mut screen = Self {
            place,
            world,
            roads,
            cp,
            drama,
            message: None,
            menu: false,
            hover: None,
            drill: None,
            draft: None,
        };
        if screen.drama.is_none() {
            screen.auto(ctx)
        }
        ctx.media.preload_textures(&[
            "ui/frames/a_window",
            "ui/frames/a_panel",
            "ui/frames/a_button",
            "ui/frames/a_portrait",
            "portraits/liu_bei",
            "ui/side_icons/system",
            "ui/side_icons/officers",
            "ui/side_icons/map",
            "ui/side_icons/info",
        ]);
        ctx.media
            .preload_textures(&crate::performance::TRIO.map(|h| h.sheet(false)));
        ctx.media
            .preload_sounds(&crate::performance::SOUNDS.map(|key| format!("sfx/{key}")));
        for key in ["cast00", "cast01", "cast02"] {
            ctx.media
                .preload_textures(&[format!("figures/{key}_idle"), format!("figures/{key}_walk")]);
        }
        Ok(screen)
    }
    fn stage(&self) -> &Stage {
        &self.place.stage[self.cp.state.stage]
    }
    fn chapter(&self) -> &Chapter {
        self.world
            .chapter
            .iter()
            .find(|c| c.file == self.place.file)
            .unwrap()
    }
    fn city(&self) -> &City {
        let ch = self.chapter();
        ch.city
            .iter()
            .find(|c| c.index == self.cp.state.city)
            .unwrap_or(&ch.city[0])
    }
    fn area(&self) -> &Area {
        let map = &self.cp.state.map;
        if map == "campaign" {
            return &self.roads;
        }
        if map.starts_with("town ") {
            let i = self.city().town.unwrap_or_default();
            return self
                .world
                .town
                .iter()
                .find(|a| a.id == i)
                .unwrap_or(&self.world.town[0]);
        }
        self.world
            .room
            .iter()
            .find(|a| a.id == number(map))
            .unwrap_or(&self.world.room[0])
    }
    fn persist(&mut self, ctx: &mut Ctx, auto: bool) {
        self.cp.state.bgm = ctx.audio.bgm().map(str::to_owned);
        if let Some(s) = ctx.session.as_mut() {
            s.campaign.place_state = serde_json::to_string(&self.cp).ok()
        }
        if auto {
            flow::autosave(ctx)
        }
    }
    fn play(&mut self, ctx: &mut Ctx, scene: String) {
        self.cp.route.clear();
        self.cp.target = None;
        self.drama = Some(DramaScreen::overlay(ctx, &scene));
    }
    fn auto(&mut self, ctx: &mut Ctx) {
        if let Some(t) = self.stage().run.first() {
            self.play(ctx, t.scene.clone())
        } else {
            if self.cp.state.hero().is_none() {
                let at = if self.cp.state.map == "campaign" {
                    self.city().map_at
                } else {
                    self.area()
                        .nearby([15, 13], 30)
                        .first()
                        .copied()
                        .unwrap_or([15, 13])
                };
                self.cp.state.add(actor("p0", 0, at, 0));
            }
            self.cp.state.follow = Some("p0".into());
            self.cp.state.view = None;
            self.persist(ctx, true);
        }
    }
    fn finish(&mut self, ctx: &mut Ctx) -> Transition {
        self.drama = None;
        if self.cp.end {
            return Transition::Flow(Flow::Advance);
        }
        if self.cp.next || !self.stage().parallel || !self.stage().run.is_empty() {
            if self.cp.state.stage + 1 >= self.place.stage.len() {
                self.cp.end = true;
                return Transition::Flow(Flow::Advance);
            }
            self.cp.state.stage += 1
        }
        self.cp.next = false;

        let prompt = std::mem::take(&mut self.cp.prompt);
        self.auto(ctx);
        if prompt && self.drama.is_none() {
            ctx.toast("已保存行军进度")
        }
        Transition::None
    }
    fn populate(&mut self) {
        let mut state = std::mem::take(&mut self.cp.state);
        self.cp.state.city = state.city;
        self.cp.state.map = state.map.clone();
        state.populate(self.city(), self.area());
        self.cp.state = state;
    }
    fn cue(&mut self, ctx: &mut Ctx, cue: &str, fast: bool) {
        let args = cue.split_whitespace().collect::<Vec<_>>();
        let n = |s: &str| s.parse::<i32>().unwrap_or_default();
        let s = &mut self.cp.state;
        match args.as_slice() {
            ["map", rest @ ..] => {
                s.set_map(rest.join(" "));
                self.hover = None;
            }
            ["actor", who, f, x, y, d] => s.add(actor(who, n(f) as u16, [n(x), n(y)], n(d) as u8)),
            ["actor_gone", "all"] => s.actors.clear(),
            ["actor_gone", who] => {
                s.actors.remove(*who);
            }
            ["actor_look", who, f] => {
                s.look.insert(who.to_string(), n(f) as u16);
            }
            ["actor_move", who, x, y, d] => {
                let to = [n(x), n(y)];
                let dir = n(d) as u8;
                if let Some(a) = s.actors.get_mut(*who) {
                    let mut remaining = if s.map == "campaign" {
                        let Some(path) = self.roads.path(a.at, to, &Default::default(), false)
                        else {
                            eprintln!("大地图道路不通 {who} {:?} -> {to:?}", a.at);
                            return;
                        };
                        path
                    } else {
                        VecDeque::from([to])
                    };
                    if fast || a.at == to {
                        a.at = to;
                        a.dir = dir
                    } else {
                        self.cp.motion = Some(Motion {
                            who: who.to_string(),
                            from: a.at,
                            to: remaining.pop_front().unwrap(),
                            remaining,
                            time: 0.,
                            dir,
                            script: true,
                        })
                    }
                }
            }
            ["territory", city] => s.city = n(city) as usize,
            ["outside", map, id, x, y] => {
                s.outside = Some(Outside {
                    map: format!("{map} {id}"),
                    at: [n(x), n(y)],
                })
            }
            ["forget"] => s.stored.clear(),
            ["view", x, y] => {
                s.view = Some([n(x), n(y)]);
                s.follow = None
            }
            ["view_follow", who] => {
                s.follow = Some(who.to_string());
                s.view = None
            }
            ["travel", mode, ls @ ..] => {
                for v in ls {
                    let id = n(v) as usize;
                    s.closed.retain(|&c| c != id);
                    if *mode == "close" {
                        s.closed.push(id)
                    }
                }
            }
            ["townsfolk"] => self.populate(),
            ["place", "next"] => self.cp.next = true,
            ["place", "end"] => self.cp.end = true,
            ["saveprompt"] => {
                self.cp.prompt = true;
                if !fast {
                    ctx.toast("出发前将自动保存进度")
                }
            }
            ["objective", ..] | ["chapter", ..] => {}
            _ => ctx.toast(format!("未识别的演出指令 {cue}")),
        }
    }
    fn folk(&self, who: &str) -> Option<&Folk> {
        self.city()
            .folk
            .iter()
            .find(|f| who == format!("民{}-{}", f.room, f.id))
    }
    fn name_of(&self, who: &str) -> String {
        self.world
            .people
            .get(who)
            .cloned()
            .or_else(|| self.folk(who).map(|f| f.name.clone()))
            .unwrap_or_else(|| "军士".into())
    }
    fn talk(&mut self, ctx: &mut Ctx, who: &str) -> Transition {
        if let Some(at) = self.cp.state.actors.get(who).map(|a| a.at) {
            if let Some(h) = self.cp.state.actors.get_mut("p0") {
                h.dir = facing(h.at, at, h.dir);
            }
        }
        if let Some(t) = self
            .stage()
            .talk
            .iter()
            .find(|t| t.who.as_deref() == Some(who))
        {
            self.play(ctx, t.scene.clone())
        } else if who == "smith" {
            if let Some(smith) = hero_core::gear::Smithy::visit(self.city(), &self.cp.state.map) {
                self.persist(ctx, false);
                return Transition::push(camp::smith::SmithScreen::new(smith, &self.area().scene));
            }
        } else if who == "p374" {
            let mut stock = self.city().stock.clone();
            if stock.is_empty() {
                stock = self
                    .chapter()
                    .city
                    .iter()
                    .find(|c| !c.stock.is_empty())
                    .map(|c| c.stock.clone())
                    .unwrap_or_default()
            }
            self.persist(ctx, false);
            if let Some(p) = ctx.pack.as_ref() {
                for id in hero_core::gear::stock(p) {
                    if !stock.contains(&id) {
                        stock.push(id)
                    }
                }
            }
            return Transition::push(camp::shop::ShopScreen::new(&stock));
        } else if let Some(f) = self.folk(who) {
            self.message = Some(DialogueBox::speech(&ctx.gfx, &f.name, None, &f.line))
        } else {
            ctx.toast(format!("{}正在忙碌。", self.name_of(who)))
        }
        Transition::None
    }
    fn doors(&self) -> Vec<(Tile, Action, String)> {
        let mut points = Vec::new();
        let s = &self.cp.state;
        if s.map == "campaign" {
            for city in &self.chapter().city {
                if !s.closed.contains(&city.index) {
                    let name = if city.doors.iter().any(|d| matches!(d.room, 10 | 11)) {
                        format!("{} +{}", city.name, hero_core::gear::scale(&city.name).1)
                    } else {
                        city.name.clone()
                    };
                    points.push((city.map_at, Action::City(city.index), name))
                }
            }
        } else if s.map.starts_with("town ") {
            for d in &self.city().doors {
                let label = self
                    .world
                    .room
                    .iter()
                    .find(|r| r.id == d.room)
                    .map(|a| a.label.as_str())
                    .unwrap_or("入内");
                let text = if matches!(d.room, 10 | 11) {
                    format!("武器店 +{}", hero_core::gear::scale(&self.city().name).1)
                } else {
                    label.into()
                };
                points.push((d.at, Action::Door(d.room), text));
            }
            if let Some(gate) = self.city().gate {
                points.push((gate, Action::Gate, "城门".into()))
            }
        } else if let (Some(exit), Some(_)) = (self.area().exit, &s.outside) {
            points.push((exit, Action::Exit, "出口".into()))
        }
        points
    }
    fn action(&mut self, ctx: &mut Ctx, action: Action) -> Transition {
        match action {
            Action::Talk(who) => return self.talk(ctx, &who),
            Action::Exit => {
                if let Some(out) = self.cp.state.outside.clone() {
                    self.cp.state.visit(out.map, out.at);
                    self.populate();
                }
            }
            Action::Door(room) => {
                let s = &mut self.cp.state;
                s.outside = Some(Outside {
                    map: s.map.clone(),
                    at: s.hero().unwrap(),
                });
                let at = self
                    .world
                    .room
                    .iter()
                    .find(|r| r.id == room)
                    .and_then(|r| r.exit)
                    .unwrap_or([7, 15]);
                s.visit(format!("room {room}"), at);
                if let Some(t) = self.stage().door.iter().find(|d| {
                    d.room == Some(room) && d.city.is_none_or(|i| i == self.cp.state.city)
                }) {
                    self.play(ctx, t.scene.clone());
                    return Transition::None;
                }
                self.populate();
            }
            Action::Gate => {
                let at = self.city().map_at;
                self.cp.state.visit("campaign".into(), at);
                ctx.audio.play_bgm("peace")
            }
            Action::City(i) => {
                if self.cp.state.closed.contains(&i) {
                    ctx.toast("此路暂不通行");
                    return Transition::None;
                }
                self.cp.state.city = i;
                if let Some(t) = self.stage().arrive.iter().find(|a| a.city == Some(i)) {
                    self.play(ctx, t.scene.clone());
                    return Transition::None;
                }
                if let Some(at) = self.city().gate {
                    self.cp.state.visit(format!("town {i}"), at);
                    self.populate();
                    if let Some(k) = &self.city().music {
                        ctx.audio.play_bgm(k)
                    }
                } else {
                    ctx.toast(format!("抵达{}", self.city().name))
                }
            }
        }
        self.cp.state.follow = Some("p0".into());
        self.persist(ctx, true);
        Transition::None
    }
    fn route(&mut self, ctx: &mut Ctx, to: Tile, action: Option<Action>) {
        let talk = matches!(action, Some(Action::Talk(_)));
        let mut path = self.cp.state.route(self.area(), to, talk);
        if path.is_none() && action.is_none() {
            path = self
                .area()
                .nearby(to, 2)
                .into_iter()
                .find_map(|p| self.cp.state.route(self.area(), p, false))
        }
        if let Some(route) = path {
            self.cp.route = route;
            self.cp.target = action;
        } else {
            ctx.toast("此处无法通行")
        }
    }
    fn step_motion(&mut self, ctx: &mut Ctx) -> Transition {
        let m = self.cp.motion.as_mut().unwrap();
        let duration = if self.cp.state.map == "campaign" && m.script {
            0.105
        } else if m.script {
            (distance(m.from, m.to) as f32 * 0.085).clamp(0.17, 1.45)
        } else {
            0.13
        };
        m.time += ctx.dt / duration;
        if m.script && (ctx.input.confirm() || ctx.input.key_down(KeyCode::LeftShift)) {
            if let Some(last) = m.remaining.back() {
                m.to = *last;
            }
            m.remaining.clear();
            m.time = 1.;
            ctx.input.consume()
        }
        while m.time >= 1. {
            if let Some(a) = self.cp.state.actors.get_mut(&m.who) {
                a.at = m.to;
                if let Some(next) = m.remaining.pop_front() {
                    a.dir = facing(m.from, m.to, a.dir);
                    m.from = m.to;
                    m.to = next;
                    m.time -= 1.;
                    continue;
                }
                a.dir = m.dir
            }
            break;
        }
        if m.time >= 1. {
            let user = !m.script;
            self.cp.motion = None;
            if user && self.cp.route.is_empty() {
                self.persist(ctx, false);
                if let Some(a) = self.cp.target.take() {
                    return self.action(ctx, a);
                }
            }
        }
        Transition::None
    }
    fn can_drill(&self) -> bool {
        self.drama.is_none()
            && self.cp.state.map == "room 14"
            && ["p0", "p1", "p2"]
                .iter()
                .all(|k| self.cp.state.actors.contains_key(*k))
    }
    fn control(&mut self, ctx: &mut Ctx) -> Transition {
        let Some(at) = self.cp.state.hero() else {
            return Transition::None;
        };
        if ctx.input.cancel() || ctx.input.right_click() {
            self.menu = !self.menu;
            return Transition::None;
        }
        let tap = ctx.input.tap();
        if self.menu {
            if let Some(p) = tap {
                self.menu = false;
                if let Some(i) = paint::menu_at(p) {
                    self.persist(ctx, false);
                    let pack = ctx.pack.as_ref().unwrap();
                    return match i {
                        0 => Transition::push(SaveLoadScreen::save(
                            ctx.session.as_ref().unwrap().to_save(pack),
                        )),
                        1 => Transition::push(SaveLoadScreen::load(&pack.manifest.id)),
                        2 => Transition::push(SettingsScreen::new()),
                        3 => {
                            flow::autosave(ctx);
                            Transition::Flow(Flow::Title)
                        }
                        _ => Transition::None,
                    };
                }
            }
            return Transition::None;
        }
        if self.can_drill()
            && (ctx.input.key_pressed(KeyCode::T) || tap.is_some_and(|p| paint::DRILL.contains(p)))
        {
            self.drill = Some(0.);
            self.hover = None;
            self.cp.route.clear();
            self.cp.target = None;
            ctx.input.consume();
            return Transition::None;
        }
        let doors = self.doors();
        self.hover = ctx.input.pointer().and_then(|p| self.hit_actor(p));
        if let Some(p) = tap {
            if self.tap_portrait(ctx, p) {
                return Transition::None;
            }
            if let Some(i) = paint::button_at(p) {
                self.persist(ctx, false);
                return match i {
                    0 => Transition::push(camp::officers::OfficersScreen::new()),
                    1 => Transition::push(camp::equip::EquipScreen::new()),
                    2 => {
                        self.message = Some(DialogueBox::narration(&ctx.gfx, &self.hint(ctx)));
                        Transition::None
                    }
                    _ => {
                        self.menu = true;
                        Transition::None
                    }
                };
            }
            if let Some(who) = self.hit_actor(p) {
                self.route(ctx, self.cp.state.actors[&who].at, Some(Action::Talk(who)))
            } else if let Some((to, a, _)) = doors.iter().find(|(t, _, _)| self.hit_door(*t, p)) {
                self.route(ctx, *to, Some(a.clone()))
            } else if let Some(to) = self.tile(p) {
                self.route(ctx, to, None)
            }
        }
        if ctx.input.confirm_key() {
            if let Some((_, a, _)) = doors.iter().find(|(t, _, _)| *t == at) {
                return self.action(ctx, a.clone());
            }
            let dir = self.cp.state.actors["p0"].dir as usize;
            if let Some(a) = self
                .cp
                .state
                .actors
                .values()
                .filter(|a| a.who != "p0" && distance(at, a.at) <= 2)
                .min_by_key(|a| (distance(at, a.at), facing(at, a.at, dir as u8) != dir as u8))
            {
                return self.talk(ctx, &a.who.clone());
            }
        }
        for (i, dir) in [Dir::Down, Dir::Left, Dir::Right, Dir::Up]
            .iter()
            .enumerate()
        {
            if ctx.input.held(*dir) {
                let mut t = step(at, DIRS[i]);
                if !self.area().walkable(t) {
                    let options = self.area().nearby(at, 2);
                    if let Some(&across) = options.iter().find(|&&q| {
                        let d = [q[0] - at[0], q[1] - at[1]];
                        d[0].abs() == 1
                            && d[1].abs() == 1
                            && distance(q, t) == 1
                            && !self.area().walkable([at[0], q[1]])
                            && !self.area().walkable([q[0], at[1]])
                    }) {
                        t = across
                    }
                }
                self.cp.route.clear();
                self.cp.target = None;
                let hero = self.cp.state.actors.get_mut("p0").unwrap();
                hero.dir = facing(at, t, hero.dir);
                if self.area().walkable(t) && !self.cp.state.blocks("p0").contains(&t) {
                    self.cp.route.push_back(t);
                    self.cp.target = doors
                        .iter()
                        .find(|(d, _, _)| *d == t)
                        .map(|(_, a, _)| a.clone());
                }
                break;
            }
        }
        if let Some(to) = self.cp.route.pop_front() {
            let dir = facing(at, to, self.cp.state.actors["p0"].dir);
            self.cp.motion = Some(Motion {
                who: "p0".into(),
                from: at,
                to,
                dir,
                time: 0.,
                script: false,
                remaining: VecDeque::new(),
            })
        } else if let Some(a) = self.cp.target.take() {
            return self.action(ctx, a);
        }
        Transition::None
    }
}
impl Screen for PlaceScreen {
    fn name(&self) -> &'static str {
        "place"
    }
    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        if self.draft.is_some() {
            self.update_draft(ctx);
            return Transition::None;
        }
        if let Some(time) = self.drill {
            let next = time + ctx.dt;
            use crate::performance::{CONTACT, DRILL_ROUND, DRILL_START, TRIO};
            for (i, h) in TRIO.iter().enumerate() {
                let base = DRILL_START + DRILL_ROUND * i as f32;
                let w = h.weapon();
                let (at, key) = w.lead();
                for (beat, sound) in [
                    (at, key),
                    (CONTACT, w.bite()),
                    (CONTACT + w.stop(false, i != 0) + 0.235, "boot_dust"),
                ] {
                    if time < base + beat && next >= base + beat {
                        ctx.sfx(sound);
                    }
                }
            }
            self.drill = if next >= 5.7
                || ctx.input.cancel()
                || ctx.input.tap().is_some_and(|p| paint::DRILL.contains(p))
            {
                None
            } else {
                Some(next)
            };
            return Transition::None;
        }
        if self.cp.motion.is_some() {
            return self.step_motion(ctx);
        }
        if let Some(d) = self.drama.as_mut() {
            let transition = d.update(ctx);
            if let Some((cue, fast)) = d.cue.take() {
                self.cue(ctx, &cue, fast)
            }
            if matches!(transition, Transition::Pop) {
                return self.finish(ctx);
            }
            return transition;
        }
        if let Some(b) = self.message.as_mut() {
            if ctx.input.cancel() || matches!(b.update(ctx, false), DialogueEvent::Finished) {
                self.message = None
            }
            return Transition::None;
        }
        self.control(ctx)
    }
    fn draw(&self, ctx: &Ctx) {
        self.paint(ctx);
        self.draw_draft(ctx);
        if let Some(d) = &self.drama {
            d.draw(ctx)
        }
        if let Some(b) = &self.message {
            b.draw(ctx, true)
        }
    }
    fn resume_point(&self, ctx: &Ctx) -> Option<ResumePoint> {
        if self.cp.end && self.drama.is_none() {
            return Some(ResumePoint::Unavailable("即将进入下一场景"));
        }
        let mut cp = serde_json::to_value(&self.cp).ok()?;
        if let Some(d) = &self.drama {
            match d.resume_point(ctx)? {
                ResumePoint::Scene(scene) => cp["scene"] = serde_json::to_value(scene).ok()?,
                other => return Some(other),
            }
        }
        Some(ResumePoint::Place(cp.to_string()))
    }
}
