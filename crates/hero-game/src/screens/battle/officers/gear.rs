//! 兵阶装甲在整身原画上按帧装配。刃面仍由铁匠铺控制，护手只占用刃根。
use super::*;
pub(in crate::screens::battle) const ARMOR: &str = "heroes/rank_armor";
pub(in crate::screens::battle) const GUARDS: &str = "heroes/rank_guards";

impl Officer {
    fn pins(self, sheet: &str, cell: usize) -> Option<(usize, [i16; 5])> {
        Some(match self {
            Self::Liu if sheet == RALLY => (0, mounts::RALLY_GEAR[cell]),
            Self::Liu => (0, mounts::LIU_GEAR[cell]),
            Self::Guan => (1, mounts::GUAN_GEAR[cell]),
            Self::Zhang => (2, mounts::ZHANG_GEAR[cell]),
            _ => (3, fittings::pins(sheet, cell)?),
        })
    }

    pub(super) fn dress(
        self,
        ctx: &Ctx,
        tier: u8,
        sheet: &str,
        cell: usize,
        feet: Vec2,
        scale: f32,
        left: bool,
        rotation: f32,
        shift: Vec2,
        tint: Color,
    ) {
        if !(2..=4).contains(&tier) {
            return;
        }
        let Some((row, [x, y, gx, gy, angle])) = self.pins(sheet, cell) else {
            return;
        };
        let col = (tier - 2) as usize;
        let sign = if left { -1. } else { 1. };
        let draw = |key: &str, src: Rect, pos: Vec2, width: f32, angle: f32| {
            let Some(tex) = ctx.media.texture(key) else {
                return;
            };
            let local = (pos + shift) * vec2(sign, 1.) * scale;
            let pivot = feet + Vec2::from_angle(rotation).rotate(local);
            let size = src.size() * (width * scale / src.w);
            let origin = pivot - size * 0.5;
            draw_texture_ex(
                &tex,
                origin.x,
                origin.y,
                tint,
                DrawTextureParams {
                    source: Some(src),
                    dest_size: Some(size),
                    flip_x: left,
                    rotation: rotation + sign * angle,
                    pivot: Some(pivot),
                    ..Default::default()
                },
            );
        };
        // 每格四周留白。转职特写取下半部的高精度图，战场取预滤过的缩略图。
        let (size, top) = if scale >= 1. { (192., 256.) } else { (64., 0.) };
        let src = Rect::new(col as f32 * size, top + row as f32 * size, size, size);
        let width = |levels: [f32; 3]| levels[col] * 8. / 7.;
        draw(
            ARMOR,
            src,
            vec2(x as f32, y as f32),
            width([21., 27., 34.]),
            0.,
        );
        let guard = if row == 3 {
            [15., 20., 25.]
        } else {
            [16., 22., 28.]
        };
        draw(
            GUARDS,
            src,
            vec2(gx as f32, gy as f32),
            width(guard),
            angle as f32 * 0.001,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgraded_saddles_and_advisors_have_armor_and_weapon_mounts_both_ways() {
        for &key in tips::MOUNTED.iter().chain(tips::ADVISORS) {
            if key == Officer::Guan.sheet() || key == Officer::Zhang.sheet() {
                continue;
            }
            for frame in 0..180 {
                let [x, y, u, v, angle] = fittings::pins(key, frame).expect(key);
                for (x, y) in [(x, y), (u, v)] {
                    assert!(
                        (0..256).contains(&(116 + x)) && (0..256).contains(&(140 - x)),
                        "{key} {frame}"
                    );
                    assert!((0..208).contains(&(188 + y)), "{key} {frame}");
                }
                assert!((-3142..=3142).contains(&angle));
            }
            assert_eq!(fittings::pins(key, 180), None);
        }
    }

    #[test]
    fn heroes_attach_armor_even_without_smith_upgrades() {
        for (hero, row) in [(Officer::Liu, 0), (Officer::Guan, 1), (Officer::Zhang, 2)] {
            for i in 0..216 {
                assert_eq!(hero.pins(hero.sheet(), i).unwrap().0, row);
                assert!(hero.trim(None, hero.sheet(), i).is_none());
            }
        }
        for i in 0..60 {
            assert_eq!(Officer::Liu.pins(RALLY, i).unwrap().0, 0)
        }
    }
}
