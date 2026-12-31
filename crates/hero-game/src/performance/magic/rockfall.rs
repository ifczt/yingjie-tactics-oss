//! 落石和大落石共享竖直轨迹。石心、曳尘和阴影只读受击者的格子。
use super::*;

impl Skill {
    pub(crate) fn is_rockfall(self) -> bool {
        matches!(
            self,
            Skill::Spell(Spell {
                form: Form::Rock,
                power: 1,
                ..
            })
        )
    }
}

impl Cast<'_> {
    fn rock_radius(&self) -> f32 {
        self.tile
            * (if self.targets.len() > 1 { 0.365 } else { 0.455 } + 0.014 * self.rank.min(4) as f32)
    }

    pub(super) fn rock_position(&self, h: &Target, k: f32) -> Vec2 {
        let travel = if self.targets.len() > 1 { 1.28 } else { 1.54 };
        h.pos - Vec2::Y * (self.tile * (0.33 + travel * (1. - k * k)) + self.rock_radius() * 0.77)
    }

    pub(super) fn rock_shadows(&self, b: &mut Brush) {
        let dt = self.age - self.skill.contact();
        for h in self.targets.iter().filter(|h| h.landed) {
            let u = self.tile;
            let feet = h.pos + Vec2::Y * u * 0.39;
            let k = ease((dt + 0.36) / 0.36);
            let r = u * (0.87 - k * 0.35);
            b.glow(feet, r, r * 0.38, 0x160d1a, pulse(dt, -0.36, 0., 0.52));
            if dt < 0.05 {
                continue;
            }
            let a = pulse(dt, 0.05, 0.12, 0.64);
            for i in 0..8 {
                let d = Vec2::from_angle(i as f32 * 2.4) * vec2(1., 0.46);
                let len = (0.42 + noise(i + h.id) * 0.54) * u * ease((dt - 0.05) / 0.15);
                let path = |k: f32| feet + len * (d * k + d.perp() * (k * 11.).sin() * 0.056);
                b.stroke(9, path, u * 0.047, 0x281322, a);
                b.stroke(9, path, u * 0.013, EARTH.2, a * 0.74);
            }
        }
    }

    pub(super) fn falling_rocks(&self, b: &mut Brush) {
        let dt = self.age - self.skill.contact();
        let duration = self.skill.contact() - self.skill.launch();
        if dt < -duration || dt > 0.56 {
            return;
        }
        let k = (1. + dt / duration).clamp(0., 1.);
        let r = self.rock_radius();
        for h in self.targets.iter().filter(|h| h.landed) {
            let centre = self.rock_position(h, k);
            let contact = h.pos - Vec2::Y * self.tile * 0.33;
            let angle = noise(h.id + 31) * TAU + k * 0.77;
            let alpha = ease(k * 5.) * (1. - ease(dt / 0.055));
            if alpha > 0. {
                // Large uneven silhouette with broken, lit strata. Keep the lower rim opaque.
                let rim = |i: usize| {
                    let rad = [
                        1.07, 0.93, 0.84, 1.02, 0.96, 0.81, 1.03, 1.01, 0.87, 1.01, 0.93,
                    ][i % 11];
                    Vec2::from_angle(angle + (i % 11) as f32 * TAU / 11.) * vec2(1., 0.92) * r * rad
                };
                let top = centre - vec2(0.22, 0.19) * r;
                let inner = |i: usize| top + rim(i) * (0.31 + 0.36 * noise((i % 11) as u32 + 19));
                for i in 0..11 {
                    let (p, q) = (centre + rim(i), centre + rim(i + 1));
                    let light = (rim(i) + rim(i + 1)).dot(vec2(-0.22, -0.46)) / r;
                    let colors = if light > 0.57 {
                        [0xffdf99, 0xcab99d, 0x8d746a, 0xaca496]
                    } else if light > -0.08 {
                        [0x675765, 0x433c44, 0x96796b, 0x8c8177]
                    } else {
                        [0x463741, 0x201a28, 0x302938, 0x573c3f]
                    };
                    b.facet([p, q, inner(i + 1), inner(i)], colors, [alpha; 4]);
                    b.facet(
                        [top, inner(i), inner(i + 1), top],
                        [0x988779, 0x72605c, 0xb39b81, 0x948876],
                        [alpha; 4],
                    );
                    b.ray(
                        p,
                        q,
                        r * 0.056,
                        if light > 0.5 { 0xffe4a6 } else { 0x241526 },
                        alpha,
                    );
                    let seam = p.lerp(q, 0.43);
                    let crack = inner(i).lerp(q, 0.22);
                    if i % 2 == 0 {
                        b.facet(
                            [seam, q, crack, seam],
                            [colors[1], colors[0], colors[2], colors[3]],
                            [alpha; 4],
                        );
                        b.ray(crack, seam, r * 0.027, 0x46363a, alpha);
                        b.ray(crack, inner(i), r * 0.024, 0xffbd65, alpha * k * k);
                    }
                    if i % 3 == 1 {
                        b.ray(p, inner(i), r * 0.043, 0x412334, alpha * 0.85);
                        b.ray(
                            inner(i),
                            top.lerp(inner(i + 1), 0.53),
                            r * 0.026,
                            0x513133,
                            alpha,
                        );
                    }
                }
            }
            if dt < 0. {
                continue;
            }
            b.star(
                contact,
                r * 1.72,
                EARTH,
                pulse(dt, -0.01, 0.024, 0.19),
                angle,
            );
            // Cleave the boulder at the crown, then let the larger pieces fall to the feet.
            for i in 0..8 {
                let sign = if i % 2 == 0 { -1. } else { 1. };
                let seed = noise(h.id * 11 + i);
                let x = sign * (0.17 + dt * (1.36 + 2.1 * seed));
                let y = -0.21 - (0.9 + noise(i + 4) * 2.5) * dt + 15. * dt * dt;
                let at = contact + vec2(x, y.min(0.69)) * self.tile;
                wake::stone(
                    b,
                    at,
                    r * (0.16 + seed * 0.31),
                    angle + dt * sign * 11.,
                    pulse(dt, 0., 0.04, 0.47) * (1. - ease((y - 0.68) / 0.66)),
                );
            }
        }
    }
}
