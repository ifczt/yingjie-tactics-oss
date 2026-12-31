//! 战场与大营转职演出共用整套兵阶原画。保持原有动作时钟，重复的帧只存一次。
use super::*;

mod catalog;

pub(super) struct Outfit {
    pub(super) texture: &'static str,
    pub(super) cols: usize,
    pub(super) count: usize,
    frames: &'static [u8],
    // 刃尖、专武刃饰中心、角度、缩放。军师和普通骑将保留前两项。
    marks: &'static [[i16; 6]],
}

#[derive(Clone, Copy)]
pub(super) struct PoseArt {
    pub(super) source: Rect,
    pub(super) tip: [i16; 2],
    inlay: [i16; 4],
}

impl Outfit {
    pub(super) fn at(&self, tier: u8, key: &str, cell: usize) -> PoseArt {
        let i = if key == RALLY { 216 + cell } else { cell };
        let index = self.frames[i] as usize + self.count * (tier - 2) as usize;
        let [x, y, u, v, a, s] = self.marks[index];
        PoseArt {
            source: Rect::new(
                (index % self.cols) as f32 * SIZE.x,
                (index / self.cols) as f32 * SIZE.y,
                SIZE.x,
                SIZE.y,
            ),
            tip: [x, y],
            inlay: [u, v, a, s],
        }
    }
}
impl Officer {
    pub(super) fn outfit(self, tier: u8) -> Option<&'static Outfit> {
        if !(2..=4).contains(&tier) {
            return None;
        }
        catalog::find(self.sheet())
    }

    pub(in crate::screens::battle) fn field_sheet(self, tier: u8) -> &'static str {
        self.outfit(tier)
            .map_or_else(|| self.sheet(), |s| s.texture)
    }

    pub(in crate::screens::battle) fn preload_tier(self, tier: u8, textures: &mut Vec<String>) {
        let Some(set) = self.outfit(tier) else {
            return self.preload(textures);
        };
        if !textures.iter().any(|k| k == set.texture) {
            textures.push(set.texture.into());
        }
        self.preload_effects(textures);
        if matches!(self, Self::Liu | Self::Guan | Self::Zhang)
            && !textures.iter().any(|k| k == "smith/trim")
        {
            textures.push("smith/trim".into());
        }
    }

    pub(super) fn field_pose(self, tier: u8, key: &str, cell: usize) -> Option<PoseArt> {
        Some(self.outfit(tier)?.at(tier, key, cell))
    }

    pub(super) fn ranked_trim(
        self,
        weapon: Option<&str>,
        sheet: &str,
        cell: usize,
        gear: Option<PoseArt>,
    ) -> Option<(Rect, Vec2, f32, f32)> {
        let (src, pos, a, size) = self.trim(weapon, sheet, cell)?;
        if let Some(PoseArt {
            inlay: [x, y, angle, s],
            ..
        }) = gear
        {
            if s <= 0 {
                return None;
            }
            Some((
                src,
                vec2(x as f32, y as f32) * 0.1,
                angle as f32 * 0.001,
                s as f32 * 0.001,
            ))
        } else {
            Some((src, pos, a, size))
        }
    }

    pub(super) fn ranked_tip(
        self,
        tier: u8,
        key: &str,
        index: usize,
        sundering: bool,
        track: &[[i16; 2]; 60],
    ) -> [i16; 2] {
        let cell = if key == RALLY {
            index
        } else if sundering {
            tips::GUAN_STRIKE_CELLS[index]
        } else {
            120 + index
        };
        self.field_pose(tier, key, cell)
            .map_or(track[index], |p| p.tip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promoted_poses_cover_all_riders_advisors_and_liu() {
        let sheets = tips::MOUNTED
            .iter()
            .chain(tips::ADVISORS)
            .copied()
            .chain(std::iter::once(Officer::Liu.sheet()));
        let mut unique = std::collections::HashSet::new();
        for sheet in sheets {
            let kit = catalog::find(sheet).expect(sheet);
            assert!(unique.insert(kit.texture), "{sheet}");
            assert_eq!(kit.marks.len(), kit.count * 3);
            assert_eq!(kit.count % kit.cols, 0);
            let rally = sheet == Officer::Liu.sheet();
            assert_eq!(kit.frames.len(), if rally { 276 } else { 216 });
            for tier in 2..=4 {
                for i in 0..kit.frames.len() {
                    let p = if i < 216 {
                        kit.at(tier, sheet, i)
                    } else {
                        kit.at(tier, RALLY, i - 216)
                    };
                    let row = (p.source.y / SIZE.y) as usize;
                    assert_eq!(
                        row / (kit.count / kit.cols),
                        usize::from(tier - 2),
                        "{sheet}/{i}"
                    );
                    assert!(
                        (-116..140).contains(&p.tip[0]) && (-188..20).contains(&p.tip[1]),
                        "{sheet}/{i}"
                    );
                }
            }
        }
        assert_eq!(unique.len(), 109);
    }
}
