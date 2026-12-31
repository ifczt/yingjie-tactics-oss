//! 枪焰和偃月刀气从实际武器的逐帧轨迹起势。
use super::*;
impl Cast<'_> {
    pub(super) fn weapon(&self, b: &mut Brush, trail: Option<Trail>) {
        let (u, t, from, to) = (self.tile, self.age, self.from, self.to);
        let d = self.dir();
        let dt = t - self.skill.contact();
        let palette = self.skill.palette();
        let hand = trail
            .map(|v| v.at(1.))
            .unwrap_or(from + (d * 0.37 - Vec2::Y * 0.09) * u);
        let charge = pulse(dt, -0.45, -0.09, 0.06);
        b.star(hand, u * 0.31, palette, charge, 0.38 + t * 2.7);
        if dt >= 0. && !self.targets.iter().any(|h| h.landed) {
            return;
        }
        if self.skill == Skill::Sweep {
            self.dragon(b, trail);
        } else {
            // 赤缨向矛尖合拢。贯出后两股枪风分开，贴着受力方向向后翻卷。
            let cross = d.perp();
            let k = ease((dt + 0.15) / 0.15);
            let surge = ease(dt / 0.22);
            let tip = hand.lerp(to, k) + d * u * surge * 0.73;
            let tail = (hand - d * u * 0.67).lerp(tip, ease(dt / 0.31));
            let flame = pulse(dt, -0.18, -0.012, 0.32);
            if let Some(trail) = trail {
                b.fire(16, |s| trail.at(s), u * 0.047, FLAME, flame);
            }
            for side in [-1., 1.] {
                let streak = |s: f32| {
                    let wave = (s * 8.3 - t * 24.).sin() * 0.22 * (1. - surge);
                    tail.lerp(tip, s) + cross * u * side * (wave * (1. - s) + surge * s * s * 0.51)
                };
                b.fire(22, streak, u * 0.048, BLOOD, flame);
            }
            b.fire(14, |s| tail.lerp(tip, s), u * 0.055, GOLD, flame);
            if dt >= 0. {
                let blast = 1. - ease(dt / 0.31);
                let r = u * (0.12 + 0.62 * surge);
                for side in [-1., 1.] {
                    let rim = |s: f32| {
                        let (y, x) = (s * PI).sin_cos();
                        to + d * u * surge * 0.36 + (d * x * 0.36 + cross * side * y) * r
                    };
                    b.fire(20, rim, u * 0.051, FLAME, blast);
                }
                b.glint(to, d * u * 0.93, GOLD.2, blast);
            }
        }
        Emitter {
            at: to,
            tile: u * 1.17,
            color: palette,
            kind: self.skill.debris(),
            seed: 733,
            count: 28,
            axis: d,
            life: self.skill.life() - self.skill.contact(),
        }
        .draw(b, dt);
    }
    pub(super) fn blessing(&self, b: &mut Brush) {
        let (u, t, c) = (self.tile, self.age, self.skill.palette());
        let dt = t - self.skill.contact();
        let a = pulse(dt, -0.51, 0.042, 0.71);
        if a <= 0. {
            return;
        }
        let open = ease((dt + 0.39) / 0.49);
        let rise = ease((dt + 0.33) / 0.98);
        // 内外两轮花瓣从脚下合拢，再反向绽开。
        let p = self.to + Vec2::Y * u * (0.37 - rise * 0.41);
        b.glow(p, u * 0.92, u * 0.64, LEAF.0, 0.61 * a);
        for layer in 0..2 {
            let l = layer as f32;
            for i in 0..9 {
                let f = i as f32 * TAU / 9. + l * 0.46 + t * (1. - l * 2.) * 0.86;
                let span = Vec2::from_angle(f) * vec2(0.86, 0.31) * open;
                let end =
                    p + u * (span * (1. - l * 0.38) - Vec2::Y * (0.62 - 0.34 * open + l * 0.26));
                let leaf = |s: f32| p.lerp(end, s) + Vec2::Y * (PI * s).sin() * u * 0.138;
                b.stroke(13, leaf, u * 0.18, c.1, a);
                b.stroke(
                    13,
                    leaf,
                    u * 0.075,
                    if layer == 1 { GOLD.2 } else { c.2 },
                    a,
                );
                b.star(end, u * 0.095, c, a * (t * 6. + f).sin().abs(), f);
            }
        }
        // The pale central bud opens a little after the outer green sepals.
        for i in 0..7 {
            let f = (i as f32 - 3.) / 3.;
            let base = p - Vec2::Y * u * 0.056;
            let tip = p + vec2(
                f * (0.17 + 0.38 * open),
                -0.78 + f.abs() * 0.42 - ease(dt / 0.45) * 0.09,
            ) * u;
            let petal = |s: f32| base.lerp(tip, s) + vec2(f * 0.071, 0.075) * (PI * s).sin() * u;
            b.stroke(16, petal, u * 0.127, 0xffbd50, 0.74 * a);
            b.stroke(16, petal, u * 0.097, 0xffffdf, 0.94 * a);
            b.stroke(12, |s| petal(s * 0.76), u * 0.04, 0xffda61, a);
        }
        b.star(p - Vec2::Y * u * 0.31, u * 0.49, GOLD, a, t);
    }
}
