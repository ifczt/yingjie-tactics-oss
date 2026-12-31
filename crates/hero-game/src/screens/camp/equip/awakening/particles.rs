//! 兵器、甲胄和幕前各有自己的发射点。时间与编号决定轨迹，不消耗战场随机数。
use super::*;

fn seed(i: u32) -> f32 {
    let mut z = i.wrapping_mul(0x9e3779b9);
    z = (z ^ (z >> 16)).wrapping_mul(0x7feb352d);
    z = (z ^ (z >> 15)).wrapping_mul(0x846ca68b);
    (z ^ (z >> 16)) as f32 / u32::MAX as f32
}

/// 转场金箔只在移动的笔锋附近出现，墨色完全覆盖时没有悬停粒子。
pub(super) fn curtain(b: &mut Brush, line: Line, q: f32, reverse: bool, close: bool) {
    let p = style(line).1;
    let fade = (PI * q).sin().max(0.);
    for i in 0..270 {
        let y = seed(i + 22);
        let speed = seed(i + 538);
        let bend = match line {
            Line::Liu => 0.094 * (TAU * y + 0.42).sin(),
            Line::Guan => 0.84 * (y - 0.5).powi(2) - 0.39 * (y - 0.5) - 0.14,
            Line::Zhang => 0.126 * (11. * y).sin(),
        };
        let mut x = q * 2. - 0.5 + bend + (seed(i + 342) - 0.5) * 0.32;
        if reverse {
            x = 1. - x;
        }
        let d = if reverse == close { -1. } else { 1. };
        let size = 4. + speed * 26.;
        let sign = if i % 2 == 0 { -1. } else { 1. };
        let (pos, v) = match line {
            Line::Liu => (vec2(y * 640., (1. - x) * 360.), vec2(3. * speed, -size * d)),
            Line::Guan => (vec2(x * 640., y * 360.), vec2(size * d, -4. * speed)),
            Line::Zhang => (
                vec2(320. + sign * x * 320., y * 360.),
                vec2(size * d * sign, -9. * speed),
            ),
        };
        if line != Line::Zhang && i % 4 == 0 {
            let phase = seed(i + 300) * TAU + q * 6.;
            petal(
                b,
                pos,
                phase,
                phase.cos(),
                3. + speed * 6.,
                line == Line::Liu,
                fade,
            );
            continue;
        }
        let color = if i % 3 == 0 { p.1 } else { PAPER };
        b.spark(pos, v, 0.12 + 0.81 * speed, color, fade * 0.92);
        if i % 21 == 0 {
            b.glint(pos, v * 0.89, color, fade);
        }
    }
}

// 用弯曲带状网格画飞白笔触，三条色带各自的明暗由着色器沿笔锋采样。
fn silk(b: &mut Brush, line: Line, t: f32, a: f32, w: f32, path: impl Fn(f32) -> Vec2) {
    if a <= 0.005 {
        return;
    }
    let (k, p) = style(line);
    let phase = (t * 0.18).clamp(0., 0.99);
    b.paint_ink(|wash| {
        wash.ribbon(phase, k, a, |s| {
            let dir = path((s + 0.012).min(1.)) - path((s - 0.012).max(0.));
            let v = dir.normalize_or_zero().perp()
                * w
                * (PI * s).sin().max(0.).sqrt()
                * (0.56 + s * 0.68);
            (path(s), v)
        })
    });
    b.stroke(48, &path, w * 0.19, p.2, a * 0.8);
    for i in 0..58 {
        let q = seed(i + 332);
        let at = path(q);
        let dir = (path((q + 0.02).min(1.)) - at).normalize_or_zero();
        let f = seed(i + 512);
        let pt = at + dir.perp() * (f - 0.5) * w * 2.8;
        b.spark(
            pt,
            dir * (5. + seed(i + 93) * 17.),
            0.17 + f * 0.46,
            if i % 4 == 0 { GOLD.2 } else { p.1 },
            a,
        );
    }
}

fn bolt(b: &mut Brush, a: Vec2, z: Vec2, key: u32, power: f32, width: f32) {
    if power < 0.01 {
        return;
    }
    let axis = (z - a).normalize_or_zero().perp();
    let pts: [Vec2; 33] = std::array::from_fn(|j| {
        let q = j as f32 / 32.;
        let u = j as u32;
        let offset = ((seed(key + u) - 0.5) * 9.
            + (seed(key + u / 3 + 64) - 0.5) * 23.
            + (seed(key + u / 7 + 83) - 0.5) * 29.)
            * width;
        a.lerp(z, q) + axis * offset * (PI * q).sin()
    });
    let path = |q: f32| pts[(q * 32.).round() as usize];
    b.stroke(32, path, 10. * width, 0x447bfa, power * 0.52);
    b.stroke(32, path, 2.9 * width, 0x89bfff, power);
    b.stroke(32, path, 1.04 * width, 0xffffff, power);
    if width > 0.72 {
        for j in [8, 14, 21] {
            let s = pts[j];
            let v = (z - a) * 0.24 + axis * if j == 14 { -44. } else { 39. };
            bolt(b, s, s + v, key + j as u32 * 97, power * 0.74, 0.43);
        }
    }
}

pub(super) fn atmosphere(b: &mut Brush, line: Line, feet: Vec2, t: f32) {
    let p = style(line).1;
    let dt = t - IMPACT;
    let burst = pulse(dt, -0.19, 0.03, 0.59);
    let o = feet - vec2(0., 99.) * FIGURE_SCALE;
    let rise = ease((t - 0.41) / 0.75);
    b.bloom(o, 286., 231., p.1, 0.24 * rise + burst * 0.7);
    b.bloom(feet, 214., 40., p.1, 0.28 + burst * 0.54);
    let drift = (t * 0.56).sin();
    for i in 0..12 {
        let x = seed(i + 94) * 670. + drift * 17.;
        let y = 183. + seed(i + 713) * 76.;
        b.vapour(
            vec2(x, y),
            vec2(138. + 71. * seed(i), -11.),
            0.28,
            0x0a1015,
            0.58,
        );
        b.mist(
            vec2(x + 6., y - 17.),
            vec2(133., -12.),
            0.31,
            p.1,
            0.12 + burst * 0.18,
        );
    }
    match line {
        Line::Liu => {
            // 桃园斜阳穿过剑锋，暖光随拔剑散开。
            for i in 0..16 {
                let x = 375. + seed(i) * 263. + drift * 16.;
                b.mist(
                    vec2(x - 86., 97.),
                    vec2(128., -201.),
                    0.052 + seed(i + 40) * 0.12,
                    0xffd684,
                    0.18 + burst * 0.33,
                );
            }
            for j in 0..3 {
                let q = dt + 0.36 - j as f32 * 0.12;
                let open = ease(q / 1.12);
                let a = pulse(q, 0., 0.58, 1.38);
                silk(b, line, t, a * 0.91, 13., |s| {
                    let theta = 2.7 + s * 4.1 + open * 1.9;
                    feet + vec2(
                        theta.cos() * 142.,
                        theta.sin() * 25. - 21. - open * (64. + s * 97.),
                    ) * FIGURE_SCALE
                });
            }
        }
        Line::Guan => {
            // 刀风从马后卷起，一道长弧掠过山脊，留下碎金与青雾。
            for i in 0..3 {
                let u = dt + 0.42 - i as f32 * 0.105;
                let q = ease(u / 0.91);
                let a = pulse(u, 0., 0.5, 1.17);
                let r = (153. + i as f32 * 19.) * FIGURE_SCALE;
                silk(b, line, t, a, 20., |s| {
                    let theta = 2.53 + q * 1.61 + s * (0.91 + q * 2.04);
                    o + vec2(r * theta.cos(), r * 0.71 * theta.sin() - 12.) + vec2(9. * s, 13. * s)
                });
            }
        }
        Line::Zhang => {
            let flash = pulse(dt, -0.48, -0.4, -0.24)
                + pulse(dt, -0.17, -0.09, 0.04)
                + pulse(dt, 0.025, 0.07, 0.34);
            b.bloom(o - vec2(2., 106.), 350., 222., 0x5c8cff, flash);
            for (i, dx) in [-106., 104.].into_iter().enumerate() {
                let start = o + vec2(dx * 1.45, -161.);
                bolt(
                    b,
                    start,
                    o + vec2(dx * 0.58, 53.),
                    if dt < 0. { 54 } else { 226 } + i as u32 * 429,
                    flash,
                    1.,
                );
            }
            for j in 0..32 {
                let q = (seed(j) + t * (0.35 + seed(j + 731) * 0.53)).fract();
                let s = seed(j + 223);
                let h = 38. + 124. * s;
                let x = 270. + 380. * seed(j + 85) + 31. * q + 11. * (q * 4. + j as f32).sin();
                let at = vec2(x, 234. - q * h);
                b.mist(
                    at,
                    vec2(-14., 51. + s * 33.),
                    0.54,
                    0xff4913,
                    (q * PI).sin() * (0.41 + 0.73 * burst),
                );
            }
        }
    }
}

/// 花瓣有折面、叶脉与翻转，两侧受光不同。远处随风飘，近处在刀风掠过时加速。
fn petal(b: &mut Brush, p: Vec2, angle: f32, face: f32, size: f32, pink: bool, a: f32) {
    if a < 0.01 {
        return;
    }
    let axis = Vec2::from_angle(angle) * size;
    let v = axis.perp() * face * if pink { 0.64 } else { 0.33 };
    let tip = p + axis;
    let base = p - axis;
    let line = p - v * 0.13;
    let [lo, mid, hi] = if pink {
        [0xd85775, 0xffadb0, 0xffefc8]
    } else {
        [0x085551, 0x3fb69c, 0xc9f08a]
    };
    for d in [-1., 1.] {
        let rim = if d > 0. { hi } else { mid };
        let m = if pink { 0.67 } else { 0.26 };
        let e = p + axis * m + v * d;
        let f = p - axis * 0.31 + v * (d * 0.68);
        b.facet([base, f, e, line], [lo, mid, rim, mid], [a; 4]);
        b.facet([line, e, tip, tip], [mid, rim, hi, hi], [a; 4]);
    }
}

pub(super) fn wind(b: &mut Brush, line: Line, feet: Vec2, t: f32, front: bool, baked: bool) {
    let flash = pulse(t, IMPACT - 0.22, IMPACT + 0.13, IMPACT + 1.11);
    let gust = ease((t - IMPACT + 0.2) / 0.86);
    let p = style(line).1;
    let time = t + gust * 1.43;
    // 战技层接管了近景喷发，保留少量持续到结果页的远景飘尘。
    let count = if baked {
        if front {
            31
        } else {
            74
        }
    } else if front {
        93
    } else {
        177
    };
    for i in 0..count {
        let j = if front { i + 700 } else { i + 8 };
        let depth = seed(j + 73);
        let w = 0.41 + depth * 0.61;
        let speed = match line {
            Line::Liu => 0.12,
            Line::Guan => 0.24,
            Line::Zhang => 0.25,
        };
        let q = (seed(j + 526) + time * speed * w).fract();
        let phase = TAU * seed(j + 433);
        let x = seed(j + 246) * 779. - 49. + 29. * (q * 3.9 + phase).cos();
        let pos = match line {
            Line::Liu => vec2(x + 78. * q, 315. * q - 18. + 11. * (q * 10. + phase).sin()),
            Line::Guan => vec2(
                816. * q - 76.,
                seed(j + 811) * 280. + 24. * (phase + q * 6.).sin() - q * 42.,
            ),
            Line::Zhang => vec2(x + 42. * q, 273. - q * 272.),
        };
        let mask = if front {
            0.04 + 0.96 * ease((pos.distance(feet - vec2(0., 108.) * FIGURE_SCALE) - 51.) / 46.)
        } else {
            1.
        };
        let face_mask = 0.16 + 0.84 * ease((pos.distance(vec2(183., 114.)) - 46.) / 58.);
        let a = mask * face_mask * (q * PI).sin() * ease((268. - pos.y) / 37.);
        if line != Line::Zhang && i % 3 == 0 {
            let len = if front {
                2.4 + depth * 4.8
            } else {
                1. + depth * 2.9
            };
            petal(
                b,
                pos,
                phase + q * 9.,
                (phase + q * 17.).cos(),
                len,
                line == Line::Liu,
                a,
            );
        } else {
            let vel = match line {
                Line::Liu => vec2(1.2, 1.),
                Line::Guan => vec2(4. + flash * 9., -1.),
                Line::Zhang => vec2(1.7, -3. - flash * 4.),
            };
            b.spark(
                pos,
                vel * w,
                w * if front { 1.04 } else { 0.64 },
                if i % 3 == 0 { p.1 } else { p.2 },
                a * (0.57 + flash * 0.45),
            );
            if i % 19 == 0 {
                b.glint(pos, vel * 2.8, p.2, a);
            }
        }
        if line == Line::Zhang && !front {
            let rain_y = (seed(j + 247) * 300. + t * 468.) % 300.;
            let drop = vec2(seed(j + 814) * 715. - rain_y * 0.19, rain_y);
            b.ray(
                drop,
                drop + vec2(-4., 21.) * w,
                0.58,
                0xbcdafa,
                0.29 * ease((260. - drop.y) / 72.),
            );
        }
    }
}

pub(super) fn weapons(
    b: &mut Brush,
    line: Line,
    feet: Vec2,
    t: f32,
    tips: [Vec2; 6],
    edge: f32,
    baked: bool,
) {
    let p = style(line).1;
    let age = t - IMPACT;
    let focus = pulse(age, -0.49, -0.05, 0.44);
    let flare = pulse(age, -0.09, 0.055, 0.32);
    let h = tips[0];
    let o = feet - vec2(0., 103.) * FIGURE_SCALE;
    let bright = pulse(age, -0.15, 0.039, 0.193);
    if bright > 0. {
        // 翻甲光焰跟随实际分界上行。金屑从已掠过的甲片抛出。
        let c = vec2(o.x, edge);
        b.bloom(
            c,
            161. * FIGURE_SCALE,
            33. * FIGURE_SCALE,
            p.1,
            bright * 0.78,
        );
        b.glint(c, vec2(119., 0.) * FIGURE_SCALE, PAPER, bright * 0.86);
        for i in 0..if baked { 0 } else { 80 } {
            let v = seed(i + 267);
            let x = (seed(i + 94) - 0.5) * 151. * FIGURE_SCALE;
            b.spark(
                c + vec2(x, v * 24.),
                vec2(x * 0.042, -8. * v),
                v * 0.82,
                p.2,
                bright * (1. - v),
            );
        }
    }
    if focus > 0. {
        for (j, pair) in tips.windows(2).enumerate() {
            if pair[0].distance_squared(pair[1]) > 4. {
                b.fire(
                    9,
                    |s| pair[0].lerp(pair[1], s),
                    7.,
                    p,
                    focus * (1. - j as f32 / 5.),
                );
            }
        }
        b.bloom(h, 59., 54., p.1, focus);
        b.glint(
            h,
            vec2(35. + 61. * flare, -4.) * FIGURE_SCALE,
            p.2,
            focus * 0.8,
        );
        for j in 0..if baked { 0 } else { 34 } {
            let q = (t * 1.82 + seed(j)).fract();
            let dir = Vec2::from_angle(TAU * seed(j + 10) + q * 1.44);
            b.spark(
                h + dir * 57. * (1. - q),
                -dir * 5.,
                0.42,
                p.2,
                focus * (PI * q).sin(),
            );
        }
    }
    match line {
        Line::Liu => {
            let q = ease((age + 0.29) / 0.93);
            let a = pulse(age, -0.23, 0.19, 0.88);
            for j in [0., 1.] {
                silk(b, line, t, a, if j == 0. { 12. } else { 5. }, |s| {
                    let x = s * 2. - 1.;
                    feet + vec2(
                        177. * x + (q - 0.41) * 65.,
                        -14. - q * 73. + (x * 2. + q * 2.8).sin() * 31. - x * 33.
                            + j * (4. + x * 19.),
                    ) * FIGURE_SCALE
                });
            }
        }
        Line::Guan => {
            let q = ease((age + 0.11) / 0.64);
            let a = pulse(age, -0.14, 0.14, 0.68);
            for j in [0., 1.] {
                silk(b, line, t, a, if j == 0. { 21. } else { 5. }, |s| {
                    let theta = -1.48 + q * 1.61 + s * (1.78 + q * 0.79);
                    let r = 0.83 + q * 0.29 + j * 0.12;
                    o + vec2(theta.cos() * 146., theta.sin() * 103.) * r * FIGURE_SCALE
                });
            }
        }
        Line::Zhang => {
            let q = ease((age + 0.03) / 0.38);
            let a = pulse(age, -0.06, 0.09, 0.57);
            let impact = feet + vec2(142., -96.) * FIGURE_SCALE;
            bolt(b, vec2(624., -7.), h, 912, flare, 0.86);
            for j in [0., 1.] {
                silk(b, line, t, a, if j == 0. { 21. } else { 5. }, |s| {
                    impact
                        + vec2(
                            (s - 0.75) * 290. + 116. * q,
                            (s - 0.75) * 42. + j * 17. - q * 23.,
                        )
                });
            }
        }
    }
    if baked {
        return;
    }
    // 三种爆发的出射方向独立。桃瓣受风托起，青刃碎光沿切线飞散，枪火抛落。
    for i in 0..204 {
        let start = age - 0.27 * seed(i + 170);
        let life = 0.47 + seed(i + 701) * 0.84;
        if !(0.0..life).contains(&start) {
            continue;
        }
        let q = start / life;
        let theta = seed(i + 313) * TAU;
        let r = seed(i + 41);
        let v = Vec2::from_angle(theta);
        let (at, dir) = match line {
            Line::Liu => {
                let lift = vec2((r - 0.5) * 292., -129. - seed(i + 121) * 171.);
                let origin = feet + vec2(181. * v.x, 12. * v.y);
                (
                    origin + lift * start + vec2(24. * (q * 8. + theta).sin(), 68. * start * start),
                    lift,
                )
            }
            Line::Guan => {
                let d = Vec2::from_angle(theta + 1.8 * q);
                let s = vec2(1., 0.64);
                (
                    o + d * s * (104. + start * (111. + r * 214.)),
                    (d.perp() + d * 0.73) * s * 192.,
                )
            }
            Line::Zhang => {
                let launch = if i % 2 == 0 {
                    feet + vec2(119., -101.) * FIGURE_SCALE
                } else {
                    feet + vec2(72. * v.x, -4.)
                };
                let vel = vec2(v.x * 318., -79. - r * 331.);
                (
                    launch + vel * start + vec2(0., 321. * start * start),
                    vel + vec2(0., 642. * start),
                )
            }
        };
        let a =
            pulse(q, 0., 0.09, 1.) * ease((271. - at.y) / 31.) * ease((at.distance(o) - 41.) / 37.);
        let col = if i % 4 == 0 { PAPER } else { p.1 };
        if line == Line::Liu && i % 4 == 0 {
            petal(
                b,
                at,
                theta + q * 8.,
                (q * 13. + theta).cos(),
                2. + r * 3.,
                true,
                a,
            );
        } else {
            b.spark(at, dir * 0.053 * (1. - q), 0.34 + r * 0.94, col, a);
            if i % 17 == 0 {
                b.glint(at, v * 9., p.2, a);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_distinct_replayable_rituals() {
        let signature = |line| {
            let mut b = Brush::new(None);
            for frame in 0..112 {
                let t = frame as f32 / 30.;
                let at = vec2(420., 240.);
                curtain(&mut b, line, (t / ENTER).min(1.), false, true);
                atmosphere(&mut b, line, at, t);
                wind(&mut b, line, at, t, false, false);
                weapons(&mut b, line, at, t, [vec2(533., 139.); 6], 147., false);
                wind(&mut b, line, at, t, true, false);
                b.flush();
            }
            b.signature
        };
        let sig = [Line::Guan, Line::Zhang, Line::Liu].map(signature);
        assert_ne!(sig[0], sig[1]);
        assert_ne!(sig[1], sig[2]);
        assert_ne!(sig[0], sig[2]);
        assert_eq!(sig[0], signature(Line::Guan));
    }
}
