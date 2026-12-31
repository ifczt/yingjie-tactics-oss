//! 场景响应只读战斗时钟。风、落尘和光斑随摄像机移动，特效不占地图格。
use super::*;

impl Cast<'_> {
    pub(super) fn surface_response(&self, b: &mut Brush) {
        let (u, t, c) = (self.tile, self.age, self.skill.palette());
        if !self.targets.iter().any(|h| h.landed) {
            return;
        }
        let dt = t - self.skill.contact();
        if !(-0.38..0.79).contains(&dt) {
            return;
        }
        let level = self.rank.min(4) as u32;
        let mut ground = self.centre() + Vec2::Y * u * 0.37;
        let mut width = u;
        let form = match self.skill {
            Skill::Spell(s) => {
                if s.wide {
                    width *= 1.42;
                }
                Some(s.form)
            }
            _ => None,
        };
        let art = if let Some(Form::Officer(i)) = form {
            Some(timing::ARTS[i].0)
        } else {
            None
        };
        let rock = matches!(form, Some(Form::Rock | Form::Quake)) || art == Some(Art::Boulder);
        let flame = matches!(form, Some(Form::Flame | Form::Blast | Form::Dragon))
            || art == Some(Art::Flare);
        let water = matches!(form, Some(Form::Wave | Form::Whirlpool));
        let ward = self.skill.friendly();
        let rush = matches!(
            art,
            Some(Art::Dragon | Art::Thrust | Art::Stampede | Art::Slash | Art::Twin)
        );
        let axis = self.dir();
        let settle = ease(dt / 0.69);
        let alpha = pulse(dt, 0., 0.07, 0.74);
        if rock {
            // 落点先积阴影，越接近地面阴影越聚拢，碎岩撞地后扬起横向尘墙。
            let fall = ease((dt + 0.34) / 0.34);
            let shadow = pulse(dt, -0.34, 0., 0.61);
            b.glow(
                ground,
                width * (1.12 - fall * 0.41),
                width * (0.47 - fall * 0.19),
                0x170d1e,
                shadow * 0.95,
            );
            for i in 0..12 + level * 2 {
                let v = Vec2::from_angle(i as f32 * 2.4) * vec2(1., 0.46);
                let age = dt - noise(i + 2) * 0.047;
                let progress = ease(age / 0.53);
                let centre = ground + v * width * (0.15 + progress * (0.54 + noise(i + 91) * 0.88))
                    - Vec2::Y * u * (progress * 0.17 + 0.22 * (progress * PI).sin());
                let r = width * (0.12 + progress * 0.54);
                let a = pulse(age, 0., 0.09, 0.63);
                b.vapour(centre, vec2(r, -0.24 * v.x * r), 0.71, 0x926343, a * 0.76);
                b.mist(
                    centre - Vec2::Y * r * 0.17,
                    Vec2::X * r,
                    0.59,
                    0xffdd90,
                    a * 0.47,
                );
            }
        } else if flame {
            // 烟柱上升后顺风偏移，地表保留跳动的橙光与炭痕。
            b.glow(ground, width * 1.1, width * 0.45, 0x26101b, alpha * 0.93);
            for i in 0..9 + level * 2 {
                let k = (dt + 0.18 - noise(i + 71) * 0.31) / 0.72;
                if !(0.0..1.).contains(&k) {
                    continue;
                }
                let p =
                    ground + width * vec2((noise(i + 54) - 0.5) * 0.91 + 0.54 * k * k, -1.78 * k);
                let r = width * (0.19 + 0.62 * k);
                b.vapour(
                    p,
                    vec2(r, -r * 0.51),
                    0.78,
                    0x412436,
                    0.64 * (k * PI).sin() * (1. - settle),
                );
                b.bloom(
                    p + Vec2::Y * r * 0.49,
                    r,
                    r * 0.64,
                    0xff5020,
                    (k * PI).sin() * (1. - k) * 0.68,
                );
            }
            let heat = pulse(dt, -0.22, 0.053, 0.68) * (0.85 + 0.15 * (43. * dt).cos());
            for j in 0..3 {
                let r = width * (0.47 + j as f32 * 0.29);
                b.bloom(
                    ground,
                    r * 1.59,
                    r * 0.48,
                    if j == 0 { 0xffda58 } else { 0xff4815 },
                    heat * 0.46,
                );
            }
        } else if water {
            for j in 0..3 + level {
                let v = (dt + 0.16 - j as f32 * 0.053) / 0.64;
                if !(0.0..1.).contains(&v) {
                    continue;
                }
                let r = (0.17 + 1.34 * v.sqrt()) * width;
                let a = (v * PI).sin();
                b.glow(ground, r, 0.43 * r, 0x0d6bb2, 0.48 * a);
                for k in 0..4 {
                    let wave = |s: f32| {
                        ground
                            + Vec2::from_angle(1.57 * k as f32 + s * 1.28 + v + j as f32)
                                * vec2(1., 0.43)
                                * r
                    };
                    b.stroke(13, wave, u * 0.043, TIDE.1, a);
                    b.stroke(13, wave, u * 0.014, TIDE.2, a);
                }
            }
        } else if rush {
            let flight = ease(
                (t - self.skill.launch()) / (self.skill.contact() - self.skill.launch()).max(0.01),
            );
            ground = self.from.lerp(self.to, flight) + Vec2::Y * u * 0.38;
            for i in 0..15 + 4 * level {
                let v = noise(i + 34);
                let p = self.from.lerp(self.to, v) + Vec2::Y * u * 0.37;
                let q = flight - v + settle;
                let a = pulse(q, 0., 0.14, 0.74) * (1. - settle);
                let sign = if i % 2 == 0 { 1. } else { -1. };
                let pos = p + (axis.perp() * sign * q * 0.69 - axis * q * 0.27) * u;
                b.mist(pos, axis * u * (0.29 + 0.42 * q), 0.34, 0xefca8d, a * 0.56);
                b.spark(pos, axis.perp() * sign * u * 0.09, u * 0.021, c.2, a);
            }
        }
        // 风压环带：先沿地面卷起碎片，再按质量不同依次回落。
        if alpha <= 0. {
            return;
        }
        let count = if rock || flame || water { 30 } else { 12 } + level * 5;
        for i in 0..count {
            let t0 = dt - 0.11 * noise(i + 633);
            let k = t0 / (0.41 + noise(i + 85) * 0.22);
            if !(0.0..1.).contains(&k) {
                continue;
            }
            let phi = i as f32 * 2.39996;
            let ray = Vec2::from_angle(phi) * vec2(1., 0.49);
            let travel = width * (0.24 + (0.72 + 0.91 * noise(i + 702)) * (1. - (1. - k).powi(2)));
            let floor = ground + ray * travel;
            let a = (k * PI).sin() * alpha;
            let height = if flame || ward {
                k * 0.58
            } else {
                4. * k * (1. - k) * (0.13 + 0.42 * noise(i + 36))
            };
            let at = floor - Vec2::Y * height * u;
            let velocity = ray * 0.11 - Vec2::Y * (0.5 - k) * 0.34;
            if rock {
                b.glow(floor, 0.087 * u, 0.032 * u, 0x26132a, a * 0.81);
                stone(
                    b,
                    at,
                    0.028 * u * (1. + noise(i + 48) * 1.55),
                    phi + k * 6.2,
                    a,
                );
            } else if ward {
                let edge = Vec2::from_angle(phi + 3. * k) * u * 0.059;
                let flank = edge.perp() * 0.39 * (phi + k * 8.).cos();
                b.gem([at + edge, at + flank, at - edge, at - flank], c, a);
            } else {
                b.spark(
                    at,
                    u * velocity,
                    u * 0.021,
                    if i % 3 == 0 { c.1 } else { c.2 },
                    a,
                );
                if water && k > 0.68 {
                    let ring = (k - 0.68) * 0.49 * u;
                    b.ring(floor, ring, 0.36, TIDE, a, phi);
                }
            }
        }
    }
}

// 不规则岩体的每块断面独立受光。顶点角速度相同，亮面保持朝向左上。
pub(super) fn stone(b: &mut Brush, at: Vec2, r: f32, angle: f32, a: f32) {
    if a <= 0.005 || r < 0.1 {
        return;
    }
    let rim = |j: usize| {
        Vec2::from_angle(angle + (j % 7) as f32 * TAU / 7.)
            * [1., 0.84, 0.94, 0.8, 1.03, 0.85, 0.97][j % 7]
            * vec2(1., 0.91)
    };
    let o = at + vec2(-0.12, -0.15) * r;
    for j in 0..7 {
        let d = rim(j);
        let e = rim(j + 1);
        let light = 0.25 - (d + e).dot(vec2(0.22, 0.39));
        let c = if light > 0.66 {
            Palette(0x8e4c32, 0xd89052, 0xffda89)
        } else if light > 0.15 {
            Palette(0x4d2530, 0x874331, 0xbf7447)
        } else {
            Palette(0x211326, 0x472434, 0x78402e)
        };
        b.gem([o, at + d * r, at + e * r, o], c, a);
        b.ray(
            at + d * r,
            at + e * r,
            r * 0.043,
            if light > 0.55 { 0xffca68 } else { 0x2a1326 },
            a,
        );
    }
}
