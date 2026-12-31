//! A person in a place, an officer and a scripted enemy use different IDs.
//! Keep aliases and the list of real atlas files together, outside save data.
use crate::platform::DataRoot;
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Deserialize, Debug)]
pub struct Member {
    pub name: String,
    pub person: String,
    pub officer: String,
    pub model: String,
    pub battle: Option<String>,
}

#[derive(Default, Deserialize)]
pub struct Models {
    pub cast: Vec<Member>,
    pub sheets: BTreeSet<String>,
    pub figures: BTreeSet<String>,
}
impl Models {
    pub fn load(root: &DataRoot) -> Self {
        let Ok(text) = crate::platform::memfs::read_text(&root.path("models.json")) else {
            return Self::default();
        };
        serde_json::from_str(&text).expect("无法读取武将模型索引")
    }
    pub fn person(&self, who: &str) -> Option<&Member> {
        self.cast.iter().find(|m| m.person == who)
    }
    pub fn fighter(&self, officer: Option<&str>, name: &str) -> Option<&Member> {
        officer
            .and_then(|id| {
                self.cast.iter().find(|m| {
                    m.officer == id || id.strip_prefix("orig_") == Some(m.person.as_str())
                })
            })
            .or_else(|| self.cast.iter().find(|m| m.name == name))
            .filter(|m| m.battle.is_some())
    }
    /// 只有行军条而没有整套动作时，不能在驻足和行军之间换兵种。
    pub fn fighter_for(&self, officer: Option<&str>, name: &str, sprite: &str) -> Option<&Member> {
        let member = self.fighter(officer, name)?;
        // 旧发石车图中已画入了飞石。远射统一由整身图集在离弦帧发射。
        if matches!(sprite, "archer" | "crossbow" | "catapult") {
            return None;
        }
        ((member.battle.as_deref() == Some(sprite) && self.sheets.contains(&member.model))
            || self.sheets.contains(&format!("{}_{sprite}", member.model)))
        .then_some(member)
    }
    pub fn figure(&self, who: &str, number: u16) -> String {
        if let Some(m) = self.person(who) {
            return m.model.clone();
        }
        if self.figures.contains(&format!("{who}_idle")) {
            return who.to_owned();
        }
        // The original figure codes are *not* indices into the remaster gallery.
        let key = match number {
            0 => "cast02",
            1 => "cast01",
            2 => "cast00",
            3 => "cast05",
            4 => "cast10",
            6 => "cast22",
            7 => "cast04",
            8 => "cast29",
            5 | 9..=28 => return format!("{number:02}"),
            _ => "15",
        };
        key.into()
    }
    pub fn field(&self, member: &Member, class: &str) -> String {
        let variant = format!("{}_{}", member.model, class);
        let sheet = if self.sheets.contains(&variant) {
            &variant
        } else {
            &member.model
        };
        format!("named/{sheet}")
    }
    pub fn walk(&self, member: &Member, class: &str) -> Option<String> {
        let key = format!("walk/{}_{}", member.model, class);
        if self.sheets.contains(&key) {
            return Some(format!("named/{key}"));
        }
        // 战车等单排图集自带行军格。缺少专用行军条时继续从当前兵种的图集取帧。
        None
    }
}
#[cfg(all(test, feature = "local-campaign"))]
mod tests {
    use super::*;
    fn catalog() -> Models {
        let cast = serde_json::from_str(include_str!("../../../中文剧本/武将模型.json")).unwrap();
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../资源/core/gfx/remaster/units/named");
        let mut sheets = BTreeSet::new();
        for sub in ["", "walk"] {
            for p in dir.join(sub).read_dir().unwrap().flatten() {
                let path = p.path();
                if path.is_file() {
                    sheets.insert(
                        path.strip_prefix(&dir)
                            .unwrap()
                            .with_extension("")
                            .to_string_lossy()
                            .to_string(),
                    );
                }
            }
        }
        Models {
            cast,
            sheets,
            ..Default::default()
        }
    }
    #[test]
    fn cast_ids_do_not_reuse_figure_indices() {
        let m = catalog();
        assert_eq!(m.cast.len(), 30);
        for (person, figure, key) in [
            ("p3", 8, "cast29"),
            ("p4", 7, "cast04"),
            ("p5", 9, "cast26"),
            ("p9", 5, "cast18"),
            ("p11", 15, "cast19"),
            ("p125", 3, "cast05"),
            ("p53", 10, "cast03"),
            ("p368", 10, "10"),
        ] {
            assert_eq!(m.figure(person, figure), key);
        }
        assert!(m.fighter(None, "董卓").is_none());
    }
    #[test]
    fn distinct_officer_and_named_enemy_atlases() {
        let m = catalog();
        let mut keys = BTreeSet::new();
        for o in &m.cast {
            let Some(class) = o.battle.as_deref() else {
                continue;
            };
            assert_eq!(m.fighter(None, &o.name).unwrap().model, o.model);
            assert!(m.sheets.contains(&o.model));
            assert!(keys.insert(m.field(o, class)));
        }
        assert_eq!(keys.len(), 29);
        assert_eq!(m.fighter(Some("orig_p150"), "").unwrap().model, "cast23");
        assert_eq!(
            m.field(m.fighter(Some("guan_yu"), "").unwrap(), "chariot"),
            "named/cast01_chariot"
        );
        assert_eq!(
            m.walk(m.fighter(None, "华雄").unwrap(), "light_cavalry")
                .as_deref(),
            Some("named/walk/cast26_light_cavalry")
        );
    }
}
