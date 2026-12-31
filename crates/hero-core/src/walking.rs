//! Walk grids, actor blocking and route planning for the remastered town data.
//! Independent of the renderer. One step changes a single world.toml coordinate.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub type Tile = [i32; 2];
pub const DIRS: [Tile; 4] = [[0, 1], [-1, 0], [1, 0], [0, -1]];

#[derive(Deserialize, Debug)]
pub struct World {
    pub chapter: Vec<Chapter>,
    pub map: Vec<Roads>,
    pub people: BTreeMap<String, String>,
    pub room: Vec<Area>,
    pub town: Vec<Area>,
}

#[derive(Deserialize, Debug)]
pub struct Area {
    #[serde(default)]
    pub label: String,
    pub exit: Option<Tile>,
    pub id: usize,
    pub scene: String,
    pub walk: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Actor {
    pub who: String,
    pub figure: u16,
    pub at: Tile,
    pub dir: u8,
}
pub fn step([x, y]: Tile, [dx, dy]: Tile) -> Tile {
    [x + dx, y + dy]
}

impl Area {
    pub fn walkable(&self, [x, y]: Tile) -> bool {
        self.walk
            .get(y as usize)
            .and_then(|row| row.as_bytes().get(x as usize))
            == Some(&b'.')
    }
    // Stop beside a person instead of occupying their tile. Blocked destinations
    // and disconnected components return None, never a partial route.
    pub fn path(
        &self,
        from: Tile,
        target: Tile,
        occupied: &HashSet<Tile>,
        interact: bool,
    ) -> Option<VecDeque<Tile>> {
        let mut queue = VecDeque::from([from]);
        let mut parent = HashMap::from([(from, from)]);
        while let Some(here) = queue.pop_front() {
            if if interact {
                DIRS.iter().any(|&d| step(here, d) == target)
            } else {
                here == target
            } {
                let mut route = VecDeque::new();
                let mut cursor = here;
                while cursor != from {
                    route.push_front(cursor);
                    cursor = parent[&cursor];
                }
                return Some(route);
            }
            // Map artists join a few islands only at corners (notably the
            // exit of the meeting hall). Keep cardinal movement on clear tiles
            // and admit the diagonal bridge only when both flanks are scenery.
            for direction in DIRS.into_iter().chain([[1, 1], [-1, 1], [1, -1], [-1, -1]]) {
                if direction[0] != 0
                    && direction[1] != 0
                    && (self.walkable(step(here, [direction[0], 0]))
                        || self.walkable(step(here, [0, direction[1]])))
                {
                    continue;
                }
                let next = step(here, direction);
                if self.walkable(next) && !occupied.contains(&next) && !parent.contains_key(&next) {
                    parent.insert(next, here);
                    queue.push_back(next);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directions() {
        for (dest, dir) in [([1, -1], 0), ([1, 1], 1), ([-1, 1], 2), ([-1, -1], 3)] {
            assert_eq!(facing([0, 0], dest, 2), dir);
        }
    }

    #[cfg(feature = "local-campaign")]
    #[test]
    fn campaign_marches() {
        let w: World = toml::from_str(include_str!("../../../中文剧本/base/world.toml")).unwrap();
        for ch in &w.chapter {
            let area = Area {
                id: 0,
                label: String::new(),
                exit: None,
                scene: ch.map.clone(),
                walk: w.map.iter().find(|m| m.id == ch.map).unwrap().roads.clone(),
            };
            for c in &ch.city {
                if c.map_at != [255, 255] {
                    assert!(area.walkable(c.map_at), "{} {:?}", c.name, c.map_at)
                }
            }
            if ch.file == 0 {
                for (start, end) in [([1, 26], [15, 33]), ([1, 26], [6, 30]), ([6, 30], [38, 9])] {
                    let path = area.path(start, end, &HashSet::new(), false).unwrap();
                    assert_eq!(path.back(), Some(&end));
                    let mut last = start;
                    for t in path {
                        assert!(
                            area.walkable(t)
                                && (t[0] - last[0]).abs() <= 1
                                && (t[1] - last[1]).abs() <= 1
                        );
                        last = t;
                    }
                }
            }
        }
    }
    #[test]
    fn walk_around_units() {
        let a = Area {
            id: 0,
            label: String::new(),
            exit: None,
            scene: String::new(),
            walk: vec![".....".into(), "..#..".into(), ".....".into()],
        };
        let block = HashSet::from([[1, 0], [4, 1]]);
        let p = a.path([0, 0], [4, 1], &block, true).unwrap();
        assert!(p.iter().all(|&t| a.walkable(t) && !block.contains(&t)));
        assert_eq!(p.len(), 6);
        assert!(a.path([0, 0], [4, 1], &block, false).is_none());
        assert!(a.path([0, 0], [-1, 0], &block, false).is_none());
        assert!(a.path([0, 0], [2, 1], &block, false).is_none());
        assert_eq!(a.path([0, 0], [1, 0], &block, true).unwrap().len(), 0);
    }
}

#[derive(Debug, Deserialize)]
pub struct Chapter {
    pub file: usize,
    pub map: String,
    pub city: Vec<City>,
}
#[derive(Debug, Deserialize)]
pub struct Roads {
    pub id: String,
    pub roads: Vec<String>,
}
#[derive(Debug, Deserialize)]
pub struct City {
    pub index: usize,
    pub name: String,
    pub map_at: Tile,
    pub town: Option<usize>,
    pub gate: Option<Tile>,
    pub music: Option<String>,
    #[serde(default)]
    pub doors: Vec<Door>,
    #[serde(default)]
    pub stock: Vec<String>,
    #[serde(default)]
    pub folk: Vec<Folk>,
}
#[derive(Debug, Deserialize)]
pub struct Door {
    pub at: Tile,
    pub room: usize,
}
#[derive(Debug, Deserialize)]
pub struct Folk {
    pub room: usize,
    pub id: usize,
    pub name: String,
    pub figure: u16,
    pub line: String,
}
#[derive(Debug, Deserialize)]
pub struct Place {
    pub id: String,
    pub file: usize,
    pub start: Start,
    pub stage: Vec<Stage>,
}
#[derive(Debug, Deserialize)]
pub struct Start {
    pub city: usize,
    pub map: String,
    pub at: Option<Tile>,
    pub outside: Option<Outside>,
    #[serde(default)]
    pub closed: Vec<usize>,
    #[serde(default)]
    pub figure: Vec<Actor>,
}
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Outside {
    pub map: String,
    pub at: Tile,
}
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Stage {
    pub parallel: bool,
    pub run: Vec<Trigger>,
    pub talk: Vec<Trigger>,
    pub door: Vec<Trigger>,
    pub arrive: Vec<Trigger>,
}
#[derive(Debug, Deserialize)]
pub struct Trigger {
    pub scene: String,
    pub who: Option<String>,
    pub city: Option<usize>,
    pub room: Option<usize>,
}
impl Stage {
    pub fn all(&self) -> impl Iterator<Item = &Trigger> {
        self.run
            .iter()
            .chain(&self.talk)
            .chain(&self.door)
            .chain(&self.arrive)
    }
}
#[derive(Debug, Default, Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct State {
    pub id: String,
    pub stage: usize,
    pub city: usize,
    pub map: String,
    pub outside: Option<Outside>,
    pub closed: Vec<usize>,
    pub actors: BTreeMap<String, Actor>,
    pub stored: BTreeMap<String, BTreeMap<String, Actor>>,
    pub look: BTreeMap<String, u16>,
    pub view: Option<Tile>,
    pub follow: Option<String>,
    pub bgm: Option<String>,
}
/// Script directions, clockwise from the upper right. Input order differs.
pub fn facing(from: Tile, to: Tile, last: u8) -> u8 {
    if from == to {
        return last;
    }
    let right = to[0] > from[0] || (to[0] == from[0] && last < 2);
    match (right, to[1] < from[1]) {
        (true, true) => 0,
        (true, false) => 1,
        (false, false) => 2,
        (false, true) => 3,
    }
}
pub fn distance(a: Tile, b: Tile) -> i32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs()
}
pub fn number(map: &str) -> usize {
    map.split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}
pub fn actor(who: &str, figure: u16, at: Tile, dir: u8) -> Actor {
    Actor {
        who: who.into(),
        figure,
        at,
        dir,
    }
}
impl State {
    pub fn start(p: &Place) -> Self {
        let s = &p.start;
        let mut v = Self {
            id: p.id.clone(),
            city: s.city,
            map: s.map.clone(),
            outside: s.outside.clone(),
            closed: s.closed.clone(),
            ..Self::default()
        };
        if let Some(at) = s.at {
            v.add(actor("p0", 0, at, 0));
        }
        for a in &s.figure {
            v.add(a.clone())
        }
        v
    }
    pub fn add(&mut self, a: Actor) {
        self.actors.insert(a.who.clone(), a);
    }
    pub fn hero(&self) -> Option<Tile> {
        self.actors.get("p0").map(|a| a.at)
    }
    pub fn key(&self) -> String {
        format!("{}:{}", self.city, self.map)
    }
    pub fn set_map(&mut self, map: String) {
        if map.starts_with("town ") {
            self.city = number(&map)
        }
        self.map = map;
        self.actors.clear();
        self.view = None;
        self.follow = None;
    }
    pub fn visit(&mut self, map: String, at: Tile) {
        self.actors.remove("p0");
        self.stored
            .insert(self.key(), std::mem::take(&mut self.actors));
        self.set_map(map);
        self.actors = self.stored.remove(&self.key()).unwrap_or_default();
        self.add(actor("p0", 0, at, 0));
    }
    pub fn blocks(&self, who: &str) -> HashSet<Tile> {
        self.actors
            .values()
            .filter(|a| a.who != who)
            .map(|a| a.at)
            .collect()
    }
    pub fn route(&self, area: &Area, target: Tile, talk: bool) -> Option<VecDeque<Tile>> {
        let hero = self.hero()?;
        let occupied = self.blocks("p0");
        if let Some(route) = area.path(hero, target, &occupied, talk) {
            return Some(route);
        }
        // Seated figures sometimes have an anchor behind a desk, outside the walk grid.
        if talk {
            return area
                .nearby(target, 3)
                .into_iter()
                .find_map(|t| area.path(hero, t, &occupied, false));
        }
        None
    }
    pub fn populate(&mut self, city: &City, area: &Area) {
        let room = if self.map.starts_with("town ") {
            125
        } else {
            number(&self.map)
        };
        if matches!(room, 10 | 11) && !self.actors.contains_key("p374") {
            if let Some(at) = area.free([15, 11], self) {
                self.add(actor("p374", 28, at, 1));
            }
        }
        if matches!(room, 10 | 11)
            && !self.actors.contains_key("smith")
            && city.doors.iter().any(|d| d.room == room)
        {
            if let Some(at) = area.free([10, 12], self) {
                self.add(actor("smith", 27, at, 1));
            }
        }
        let seeds = [
            [18, 7],
            [13, 12],
            [9, 14],
            [22, 12],
            [12, 8],
            [19, 14],
            [7, 15],
            [24, 6],
            [15, 10],
        ];
        for f in city.folk.iter().filter(|f| f.room == room) {
            let key = format!("民{}-{}", room, f.id);
            if self.actors.contains_key(&key) {
                continue;
            }
            if let Some(at) = area.free(seeds[f.id % seeds.len()], self) {
                if city.doors.iter().any(|d| d.at == at)
                    || city.gate == Some(at)
                    || area.exit == Some(at)
                {
                    continue;
                }
                self.add(actor(&key, f.figure, at, 1));
            }
        }
    }
}
impl Area {
    pub fn nearby(&self, p: Tile, n: i32) -> Vec<Tile> {
        let mut v = vec![];
        for y in -n..=n {
            for x in -n..=n {
                let t = step(p, [x, y]);
                if distance(p, t) <= n && self.walkable(t) {
                    v.push(t)
                }
            }
        }
        v.sort_by_key(|&t| distance(t, p));
        v
    }
    fn free(&self, p: Tile, s: &State) -> Option<Tile> {
        self.nearby(p, 12)
            .into_iter()
            .find(|&t| !s.actors.values().any(|a| a.at == t))
    }
}
