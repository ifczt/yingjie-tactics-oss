//! 李肃 · 游说。金轴从中间向两边滚开，离弦的赤兔沿弧线奔向目标。
use super::*;
use macroquad::prelude::{draw_texture_ex, Color, DrawTextureParams, Rect};

impl Cast<'_> {
    pub(super) fn letter_ground(&self, b: &mut Brush, g: &General) {
        let (t, u) = (self.age, self.tile);
        let at = self.to + Vec2::Y * 0.39 * u;
        let wind = pulse(t, 0., g.wind, g.release + 0.1);
        b.bloom(
            self.from + Vec2::Y * u * 0.28,
            1.32 * u,
            0.46 * u,
            BLOOD.0,
            wind,
        );
        let dt = t - g.impact;
        if dt < 0. || !self.targets.iter().any(|h| h.landed) {
            return;
        }
        // 朱印由内向外拓在地面上，四角分裂后褪去。
        let fade = pulse(dt, -0.01, 0.11, 0.68);
        let r = ease(dt / 0.56);
        b.bloom(at, 1.78 * u, 0.73 * u, BLOOD.1, fade * 0.78);
        for x in [-1., 1.] {
            for y in [-1., 1.] {
                let pt = |i: f32, j: f32| at + vec2(x * i, y * j * 0.53) * u * (0.82 + 0.33 * r);
                for (k, pal) in [(0., BLOOD), (0.085, GOLD)] {
                    let d = 0.57 - k;
                    let a = 0.02 + r * r * 0.46;
                    b.fire(4, |q| pt(d, a + (d - a) * q), 0.028 * u, pal, fade);
                    b.fire(4, |q| pt(a + (d - a) * q, d), 0.028 * u, pal, fade);
                }
                b.ray(pt(0.36, 0.37), pt(0.19, 0.37), 0.049 * u, BLOOD.2, fade);
                b.ray(pt(0.36, 0.37), pt(0.36, 0.14), 0.049 * u, BLOOD.2, fade);
            }
        }
    }

    pub(super) fn letter(&self, b: &mut Brush, trail: Option<Trail>, g: &General) {
        let (t, u, o, p) = (self.age, self.tile, self.from, self.to);
        let tip = trail.map_or(o, |e| e.at(1.));
        let start = trail.map_or(o, |e| e.1);
        let sign = if p.x < o.x { -1. } else { 1. };
        let rise = ease((t - 0.08) / 0.31);
        let open = ease((t - 0.16) / 0.32);
        let seal = pulse(t, 0.07, 0.32, g.release + 0.12).sqrt();
        let scroll = o + vec2(sign * 0.20, -0.76 - 0.49 * rise) * u;
        self.charge(b, g, tip, trail);
        let delta = t - g.release;
        let age = delta / (g.impact - g.release);
        let q = age.clamp(0., 1.);
        let path = |v: f32| start.lerp(p, v) - Vec2::Y * (v * PI).sin() * u * 0.66;
        let at = path(q);
        let fire = pulse(age, -0.16, 0.24, 1.16);
        let sprite = b.letter.clone();
        if seal > 0.001 {
            b.bloom(scroll, 1.62 * u, 0.85 * u, 0xcb450b, seal * 0.71);
            if let Some(tex) = &sprite {
                b.flush();
                // 固定轴宽，裁出中间展露的纸面。终点为 1774×887 原画中的左右轴。
                let scale = 1.57 * u / 887.;
                let half = 305. * open;
                for (src, width, dx) in [
                    (1335. - half, half * 2., -half),
                    (909., 122., -half - 121.),
                    (1639., 122., half - 1.),
                ] {
                    if width < 0.1 {
                        continue;
                    }
                    draw_texture_ex(
                        tex,
                        scroll.x + dx * scale,
                        scroll.y - 442. * scale,
                        Color::new(1., 1., 1., seal),
                        DrawTextureParams {
                            source: Some(Rect::new(src, 0., width, 887.)),
                            dest_size: Some(vec2(width, 887.) * scale),
                            ..Default::default()
                        },
                    );
                }
            }
            let send = ease((t - g.wind) / 0.36);
            for side in [-1., 1.] {
                let strand = |v: f32| {
                    scroll.lerp(tip, send * v)
                        + vec2(0.39 * side, -0.27) * (PI * v * send).sin() * u
                };
                b.fire(24, strand, u * 0.019, GOLD, send * seal);
                b.glint(
                    scroll + Vec2::X * u * 0.61 * side * open,
                    Vec2::Y * u * 0.41,
                    GOLD.2,
                    seal,
                );
            }
        }
        if fire > 0.001 {
            let tangent = (path(q + 0.015) - path(q - 0.015)).normalize_or_zero();
            // 三条速度不同的鬃焰离开箭身，流金沿实际飞行方向脱落。
            for j in 0..3 {
                let side = j as f32 - 1.;
                let line = |x: f32| {
                    let v = (q - x * 0.72).max(0.);
                    let wave = (x * 7.5 - t * 16. + side * 1.4).sin();
                    path(v) + vec2(-sign * 0.4 * x, x * (side * 0.23 + wave * 0.095)) * u
                };
                let c = if j == 1 { GOLD } else { BLOOD };
                b.fire(32, line, (0.053 + 0.029 * side.abs()) * u, c, fire);
                b.stroke(32, |x| line(x) + Vec2::Y * 0.061 * u, 0.013 * u, c.2, fire);
            }
            let head = at - vec2(sign * 0.30, 0.14) * u;
            b.bloom(head, 1.27 * u, 1.21 * u, BLOOD.1, fire);
            if let Some(tex) = &sprite {
                b.flush();
                let size = u * (0.64 + 0.57 * ease(age / 0.34));
                let origin = head - Vec2::splat(size * 0.5);
                draw_texture_ex(
                    tex,
                    origin.x,
                    origin.y,
                    Color::new(1., 1., 1., fire),
                    DrawTextureParams {
                        source: Some(Rect::new(0., 0., 886., 887.)),
                        dest_size: Some(Vec2::splat(size)),
                        rotation: sign * tangent.y * 0.37,
                        flip_x: sign < 0.,
                        pivot: Some(head),
                        ..Default::default()
                    },
                );
            }
            b.glint(at, tangent * u * 0.32, GOLD.2, fire);
        }
        for i in 0..84 {
            let birth = noise(i) * 0.5;
            let dt = delta - birth;
            let life = 0.25 + 0.32 * noise(i + 203);
            if dt < 0. || dt >= life {
                continue;
            }
            let v = vec2(-sign * (0.25 + noise(i + 69)), noise(i + 321) * 2. - 1.36);
            let pos = path(birth / (g.impact - g.release)) + u * (v * dt + Vec2::Y * dt * dt * 1.6);
            b.spark(
                pos,
                (v + Vec2::Y * 3.2 * dt) * u * 0.034,
                u * (0.006 + 0.013 * noise(i + 27)),
                if i % 3 == 0 { BLOOD.1 } else { GOLD.2 },
                (PI * dt / life).sin(),
            );
        }
    }
}
