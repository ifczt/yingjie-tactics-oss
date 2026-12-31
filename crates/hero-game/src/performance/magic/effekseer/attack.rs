//! Attacks and counters have independent swing and reaction events. A swing
//! never infers a successful hit from its elapsed time.
use super::*;
use crate::performance::{Reaction, Swing, Weapon, CONTACT, SHOT_RELEASE};

fn weapon_track(weapon: Weapon) -> (&'static [u8], Palette) {
    use Weapon::*;
    match weapon {
        Sword => (include_bytes!("attack_sword.bin"), GOLD),
        Blade | Glaive => (include_bytes!("attack_blade.bin"), JADE),
        Spear => (include_bytes!("attack_spear.bin"), FLAME),
        Bow => (
            include_bytes!("attack_bow.bin"),
            Palette(0x183b2f, 0x9fee65, 0xfeffbc),
        ),
        Bolt => (include_bytes!("attack_bolt.bin"), TIDE),
        Pike => (
            include_bytes!("attack_pike.bin"),
            Palette(0x283f6a, 0x70c8ff, 0xf0ffff),
        ),
        Charge => (include_bytes!("attack_charge.bin"), BLOOD),
        Stone => (include_bytes!("attack_stone.bin"), EARTH),
        Lash => (include_bytes!("attack_lash.bin"), VIOLET),
        Other => (include_bytes!("attack_other.bin"), GOLD),
    }
}

pub(super) fn weapon_sprites(
    weapon: Weapon,
    dt: f32,
    tile: f32,
    axis: Vec2,
    impact: bool,
    mut paint: impl FnMut(Sprite),
) {
    let (source, palette) = weapon_track(weapon);
    let scale = vec2(1., if axis.x < 0. { -1. } else { 1. }) * tile / 4096.;
    for p in baked_frame(source, 16 + (dt * 60.).floor() as i32).chunks_exact(20) {
        if (p[0] / 16 >= 6) != impact {
            continue;
        }
        let mut s = Sprite::decode(p, scale);
        s.rotate(axis);
        s.palette(palette);
        paint(s);
    }
}

impl Renderer {
    pub(crate) fn swing(
        &self,
        swing: Swing,
        from: Vec2,
        to: Vec2,
        tile: f32,
        t: f32,
        launch: Option<Vec2>,
    ) {
        let Some(axis) = (to - from).try_normalize() else {
            return;
        };
        if !(0.04..0.49).contains(&t) {
            return;
        }
        let mut b = Brush::new(None);
        let release = if swing.weapon.projectile() {
            SHOT_RELEASE
        } else {
            0.135
        };
        self.batch(&mut b, |b| {
            weapon_sprites(swing.weapon, t - CONTACT, tile, axis, false, |mut s| {
                if matches!(swing.weapon, Weapon::Bow | Weapon::Bolt) {
                    // 保留箭身轮廓，离弦的光只在握弓处闪过。
                    s.opacity *= if s.layer == 3 { 0.41 } else { 0.57 };
                }
                let anchor = match s.layer {
                    3 => launch.unwrap_or(from + axis * tile * 0.31 - Vec2::Y * tile * 0.094),
                    4 => {
                        let time = (t - s.age).clamp(release, CONTACT);
                        let tip = |at| swing.tip(from, to, tile, launch, at, 1.);
                        let pos = tip(time);
                        if swing.weapon.projectile() && s.x.length() > 0.28 * tile {
                            // Tangents curve along the shot. Scale the streak with velocity
                            // so distant shots leave a continuous thread instead of dots.
                            let tangent = (tip(time + 1. / 120.) - tip(time - 1. / 120.)) * 0.5;
                            s.x = tangent * if s.brush == 8 { 3.7 } else { 2.1 };
                            s.y = tangent.perp().normalize_or_zero() * s.y.length();
                            pos - tangent
                        } else {
                            pos
                        }
                    }
                    _ => to,
                };
                s.draw(b, anchor);
            });
        });
    }

    // 返回是否已经画了完整的命中层，避免再盖一层通用白星。
    pub(crate) fn reaction(&self, hit: Reaction, at: Vec2, tile: f32, age: f32) -> bool {
        if hit.special || !(0.0..0.54).contains(&age) {
            return false;
        }
        let Some(axis) = hit.direction.try_normalize() else {
            return false;
        };
        let custom = matches!(hit.weapon, Weapon::Glaive | Weapon::Spear);
        let size = tile * (0.8 + 0.35 * hit.force);
        let mut b = Brush::new(None);
        self.batch(&mut b, |b| {
            if custom {
                steel::impact(b, hit.weapon, axis, at, size, age);
            } else {
                weapon_sprites(hit.weapon, age, size, axis, true, |mut s| {
                    if matches!(hit.weapon, Weapon::Bow | Weapon::Bolt) {
                        s.opacity *= 0.7;
                        s.x *= 0.76;
                        s.y *= 0.76;
                    }
                    // 收紧白芯与圆环，留出盔甲的受光轮廓。碎片仍按烘焙轨迹散开。
                    if matches!(s.brush, 7 | 8) {
                        s.opacity *= 0.68;
                        s.x *= 0.82;
                        s.y *= 0.82;
                    }
                    s.draw(b, at);
                });
            }
        });
        true
    }

    // 裂关斩的锋面随实战格速前进，每过一格单独起尘。
    pub(crate) fn cleave(
        &self,
        b: &mut Brush,
        origin: Vec2,
        end: Vec2,
        tip: Option<Vec2>,
        tile: f32,
        dt: f32,
        per_tile: f32,
        ground: bool,
    ) {
        let Some(axis) = (end - origin).try_normalize() else {
            return;
        };
        let length = origin.distance(end) / tile;
        let bytes = include_bytes!("cast_cleave.bin");
        let scale = vec2(if axis.x < 0. { -1. } else { 1. }, 1.) * tile / 4096.;
        self.batch(b, |b| {
            for i in 0..=length.round() as i32 {
                let elapsed = dt - i as f32 * per_tile;
                let frame = 30 + (elapsed * 60.).floor() as i32;
                for p in baked_frame(bytes, frame).chunks_exact(20) {
                    let layer = p[0] / 16;
                    if (i == 0) != (layer < 6) || (layer == 6) != ground {
                        continue;
                    }
                    let mut s = Sprite::decode(p, scale);
                    s.palette(BLOOD);
                    let anchor = match layer {
                        3 => tip.unwrap_or(origin),
                        4 => {
                            let birth = (dt - s.age) / per_tile;
                            if birth > length {
                                continue;
                            }
                            origin + axis * tile * birth.max(0.)
                        }
                        _ => origin + axis * tile * i as f32,
                    };
                    s.draw(b, anchor);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn effekseer_weapon_trajectory_and_impact_are_separate() {
        use Weapon::*;
        for weapon in [
            Sword, Blade, Glaive, Spear, Pike, Bow, Bolt, Charge, Stone, Lash, Other,
        ] {
            let swing = Swing {
                heavy: false,
                weapon,
                target: Vec2::ZERO,
            };
            for axis in [Vec2::X, -Vec2::X, Vec2::Y, vec2(-1., -1.).normalize()] {
                let from = vec2(52., 131.);
                let to = from + axis * 172.;
                let launch = Some(from + vec2(9., -13.));
                let tip = |t| swing.tip(from, to, 65., launch, t, 1.);
                assert!(tip(CONTACT).distance(to) < 0.001);
                if weapon.projectile() {
                    assert_eq!(tip(SHOT_RELEASE), launch.unwrap());
                }
                for (dt, hit, visible) in [
                    (-0.06, false, true),
                    (-0.06, true, false),
                    (0.07, true, true),
                    (0.58, true, false),
                ] {
                    let mut n = 0;
                    weapon_sprites(weapon, dt, 65., axis, hit, |s| {
                        assert!(s.x.is_finite() && s.y.is_finite() && s.offset.is_finite());
                        n += 1;
                    });
                    assert_eq!(visible, n > 0, "{weapon:?} {dt} {hit}");
                }
            }
        }
    }
}
