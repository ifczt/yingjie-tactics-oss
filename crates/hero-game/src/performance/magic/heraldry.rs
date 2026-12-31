//! 战阵主形。虎目、鹰羽、军旗等随招式时钟逐帧重绘，所有尺寸按战场格宽缩放。
use super::*;

const CINNABAR: Palette = Palette(0x320b1a, 0xc93617, 0xffca57);
const IRON: Palette = Palette(0x071629, 0x144976, 0x4bdfed);
const ICE: Palette = Palette(0x06478d, 0x56e4fb, 0xecffff);
const LACQUER: Palette = Palette(0x140a1b, 0x3e1729, 0x961322);

// 回纹与金箍需要平直边缘。线段两端按半宽外扩，防止共享拐点透出底色。
pub(super) fn inlay(b: &mut Brush, from: Vec2, to: Vec2, w: f32, a: f32) {
    if a < 0.005 {
        return;
    }
    let d = (to - from).normalize_or_zero() * w;
    let n = d.perp();
    b.gem(
        [from - d - n, to + d - n, to + d + n, from - d + n],
        Palette(0xffb14a, 0xffdb84, 0xfff7bd),
        a,
    );
}
fn facet(b: &mut Brush, pts: [Vec2; 4], c: Palette, a: f32) {
    b.gem(pts, c, a);
}

// 虎符化形。眼、鼻和王字固定在额骨上，张口时下颌、虎须与鬃毛各有延迟。
pub(super) fn tiger(b: &mut Brush, p: Vec2, u: f32, t: f32, g: &General) {
    let d = t - g.release;
    let a = pulse(d, -0.46, -0.04, 0.56);
    if a < 0.005 {
        return;
    }
    let scale = u * (0.54 + 0.28 * ease((d + 0.44) / 0.46) + 0.25 * ease(d / 0.38));
    let jaws = pulse(d, -0.09, 0.12, 0.47);
    let o = p - Vec2::Y * u * (0.98 + 0.28 * ease((d + 0.44) / 0.36) + 0.14 * ease(d / 0.39));
    b.glow(o, scale * 1.67, scale * 1.14, 0x70081b, a * 0.81);
    b.glow(o, scale * 1.29, scale * 0.67, 0xff650e, a * 0.37);
    if b.emblems.is_some() {
        let r = scale * 1.98;
        let centre = o - Vec2::Y * scale * 0.075;
        let flare = pulse(d, -0.15, 0.02, 0.31);
        for sign in [-1., 1.] {
            for i in 0..12 {
                let k = i as f32 / 11.;
                let tail = |q: f32| {
                    let angle = -0.6 + k * 1.10 + 0.21 * (q * 6.1 + t * 7.2 + k * 3.).sin() * q;
                    centre
                        + vec2(sign * angle.cos(), angle.sin())
                            * r
                            * (0.31 + q * (0.36 + noise(i) * 0.27))
                };
                b.stroke(26, tail, r * 0.047, 0xca280b, a * 0.56);
                b.stroke(26, tail, r * 0.007, GOLD.2, a * 0.82);
            }
        }
        b.emblem(0, centre, r, 0., false, a);
        for sign in [-1., 1.] {
            let eye = centre + r * vec2(sign * 0.126 - 0.012, -0.13);
            b.bloom(eye, r * 0.134, r * 0.077, 0xff5008, a * 0.84);
            b.bloom(eye, r * 0.26, r * 0.016, 0xffbb3a, flare);
            b.glint(eye, r * vec2(0.12, -0.038), GOLD.2, flare);
            for j in 0..3 {
                let k = j as f32;
                let whisker = |x: f32| {
                    centre
                        + r * vec2(
                            sign * (0.155 + x * 0.57),
                            0.04 + k * 0.037
                                + x * x * (0.27 * k - 0.32)
                                + 0.093 * x * (x * 7. + k + t * 10.).sin(),
                        )
                };
                b.stroke(26, whisker, r * 0.006, GOLD.2, a * 0.71);
            }
        }
        b.bloom(
            centre + Vec2::Y * 0.18 * r,
            0.20 * r,
            0.17 * r,
            0xff4b0a,
            flare * 0.74,
        );
        return;
    }
    for sign in [-1., 1.] {
        let pt = |x: f32, y: f32| o + vec2(x * sign, y) * scale;
        let plate = |b: &mut Brush, points: [(f32, f32); 4], c: Palette| {
            facet(b, points.map(|(x, y)| pt(x, y)), c, a)
        };
        // 逆风翻动的鬃毛，内层赭红，外缘金线。左右两侧相位略有差异。
        for i in 0..9 {
            let k = i as f32 / 8.;
            let wave = (t * 11. + k * 6. + sign).sin() * 0.09;
            let start = pt(0.45, -0.48 + k * 0.72);
            let end = pt(
                0.92 + 0.37 * (k * PI).sin() + wave + 0.29 * jaws,
                -0.92 + k * 1.53 + 0.11 * (i % 2) as f32,
            );
            let arc = |q: f32| {
                start.lerp(end, q)
                    + vec2(sign * 0.04, 0.22 - k * 0.25 + wave) * (q * PI).sin() * scale
            };
            b.stroke(16, arc, 0.16 * scale, CINNABAR.0, a * 0.95);
            b.stroke(16, arc, 0.105 * scale, 0xe2460d, a);
            b.stroke(
                16,
                |q| arc(q) - Vec2::Y * 0.027 * scale,
                0.021 * scale,
                GOLD.2,
                a,
            );
        }
        plate(
            b,
            [(0.41, -0.56), (0.87, -0.74), (0.78, -0.19), (0.52, -0.08)],
            CINNABAR,
        );
        plate(
            b,
            [(0.55, -0.48), (0.78, -0.64), (0.69, -0.26), (0.62, -0.2)],
            LACQUER,
        );
        plate(
            b,
            [(0., -0.69), (0.59, -0.51), (0.73, -0.03), (0., 0.19)],
            CINNABAR,
        );
        plate(
            b,
            [(0.60, -0.32), (0.74, 0.02), (0.49, 0.41), (0.23, 0.18)],
            GOLD,
        );
        plate(
            b,
            [(0., -0.29), (0.22, -0.06), (0.27, 0.21), (0., 0.19)],
            GOLD,
        );
        let jaw = 0.38 + 0.27 * jaws;
        plate(
            b,
            [(0., 0.14), (0.43, 0.12), (0.29, jaw), (0., jaw + 0.07)],
            LACQUER,
        );
        let chin = |q: f32| pt(0.38 * q, jaw + 0.06 - 0.15 * q * q);
        b.fire(14, chin, 0.052 * scale, GOLD, a);
        plate(
            b,
            [(0.21, 0.22), (0.38, 0.17), (0.31, 0.39), (0.22, 0.49)],
            Palette(0xb96415, 0xffda81, 0xfffeed),
        );
        plate(
            b,
            [(0.07, 0.23), (0.2, 0.14), (0.39, 0.15), (0.28, 0.27)],
            GOLD,
        );
        plate(
            b,
            [(0., 0.07), (0.19, 0.08), (0.08, 0.18), (0., 0.23)],
            LACQUER,
        );
        // 眼眶、眼尾、竖瞳。
        plate(
            b,
            [(0.1, -0.19), (0.60, -0.37), (0.47, -0.05), (0.19, -0.039)],
            LACQUER,
        );
        let eye = |q: f32| pt(0.17 + 0.41 * q, -0.092 - 0.16 * q * q);
        b.stroke(15, eye, scale * 0.058, 0xff840d, a);
        b.stroke(16, eye, scale * 0.025, 0xffffc7, a);
        b.star(eye(0.41), scale * (0.11 + 0.18 * jaws), GOLD, a, t * 2.);
        b.ray(
            pt(0.335, -0.19),
            pt(0.335, -0.065),
            0.012 * scale,
            0x3c1017,
            a,
        );
        for i in 0..3 {
            let k = i as f32;
            b.stroke(
                8,
                |q| pt(0.43 + 0.30 * q, -0.035 + 0.103 * k - 0.13 * q * q),
                scale * 0.059,
                LACQUER.0,
                a,
            );
            let whisker = |q: f32| {
                pt(
                    0.22 + q * (0.94 - 0.08 * k),
                    0.21 + 0.075 * k + 0.15 * q * (k - 0.8) - 0.15 * (q * PI).sin()
                        + q * q * 0.09 * (t * 10. + k).sin(),
                )
            };
            b.stroke(15, whisker, 0.016 * scale, GOLD.2, a);
        }
    }
    for (i, w) in [0.38, 0.28, 0.22].into_iter().enumerate() {
        b.stroke(
            14,
            |q| {
                let x = q * 2. - 1.;
                o + vec2(w * x, -0.566 + i as f32 * 0.115 - 0.10 * x * x) * scale
            },
            0.049 * scale,
            LACQUER.0,
            a,
        );
    }
    b.ray(
        o - Vec2::Y * scale * 0.66,
        o - Vec2::Y * scale * 0.166,
        0.048 * scale,
        LACQUER.0,
        a,
    );
}

// 冰蓝色翔鹰枪刃。枪脊及倒钩沿样条切线，翼片按距枪头的长短依次展开。
pub(super) fn falcon(b: &mut Brush, head: Vec2, axis: Vec2, u: f32, side: f32, q: f32, a: f32) {
    if a < 0.005 {
        return;
    }
    let n = axis.perp() * side;
    let pt = |x: f32, y: f32| head + (axis * x + n * y) * u;
    if b.emblems.is_some() {
        let extent = u * (0.73 + 0.38 * (q * PI).sin());
        let center = head - axis * extent * 0.48;
        b.bloom(center, u * 0.84, u * 0.46, 0x318dff, a * 0.38);
        b.emblem(1, center, extent, axis.y.atan2(axis.x), side > 0., a);
        let eye = head - axis * extent * 0.21 + n * extent * 0.028;
        b.glint(eye, axis * u * 0.16, GOLD.2, a);
        b.glint(head, axis * u * 0.39, ICE.2, a);
        for i in 0..5 {
            let k = i as f32;
            let plume = |x: f32| {
                pt(
                    -0.59 - x * (0.58 + 0.11 * k),
                    0.16 + k * 0.021 + 0.105 * (x * 6. + k * 0.54 + q * 9.).sin(),
                )
            };
            b.stroke(19, plume, u * 0.012, ICE.2, a * 0.66);
        }
        return;
    }
    let wing = (q * PI).sin().max(0.);
    let plume = |x: f32| {
        pt(
            -0.26 - 0.67 * x,
            0.10 + wing * 0.29 * x + 0.064 * (PI * x).sin(),
        )
    };
    b.stroke(17, plume, 0.19 * u, IRON.0, a * 0.68);
    for i in (0..5).rev() {
        let k = i as f32 / 4.;
        let root = pt(-0.31 - 0.21 * k, 0.034);
        let fold = ease((q - 0.52 - 0.08 * k) / 0.42);
        let tip = pt(
            -0.62 - 0.40 * k + 0.18 * fold,
            0.09 + wing * (0.46 - 0.31 * k) + 0.075 * (q * 8. + k * 2.6).sin() - 0.07 * fold,
        );
        let edge = |s: f32| root.lerp(tip, s) + n * (s * PI).sin() * (0.08 - 0.19 * k) * u;
        facet(
            b,
            [
                tip,
                edge(0.57) + n * 0.069 * u,
                root,
                edge(0.38) - n * 0.04 * u,
            ],
            if i % 2 == 0 { ICE } else { IRON },
            a,
        );
        b.stroke(12, edge, u * 0.016, ICE.2, a);
        for j in 0..4 {
            let f = 0.35 + j as f32 * 0.12;
            b.ray(
                edge(f),
                edge(f + 0.14) + n * u * 0.055,
                u * 0.013,
                ICE.2,
                a * 0.82,
            );
        }
    }
    facet(
        b,
        [head, pt(-0.43, -0.105), pt(-0.65, 0.), pt(-0.37, 0.14)],
        IRON,
        a,
    );
    facet(
        b,
        [head, pt(-0.24, 0.04), pt(-0.45, 0.14), pt(-0.28, -0.07)],
        ICE,
        a,
    );
    b.fire(
        8,
        |x| pt(-0.64 * x, -0.03 * (x * PI).sin()),
        u * 0.033,
        ICE,
        a,
    );
    b.star(pt(-0.24, 0.012), 0.114 * u, GOLD, a, 0.83);
    for i in [-1., 1.] {
        b.stroke(
            11,
            |s| pt(-0.45 - s * 0.28, i * 0.15 * s * s),
            u * 0.024,
            ICE.2,
            a,
        );
    }
}

// 令旗由分片旗面、包边、燕尾和篆形“令”组成。字符与边线取相同的布面坐标。
pub(super) fn standard(b: &mut Brush, foot: Vec2, u: f32, t: f32, a: f32, side: f32) {
    if a < 0.005 {
        return;
    }
    let top = foot - Vec2::Y * u * 1.28;
    let pole = |q: f32| foot.lerp(top, q);
    b.stroke(10, pole, u * 0.054, 0x4c1511, a);
    b.stroke(10, pole, u * 0.022, GOLD.2, a);
    facet(
        b,
        [
            top - Vec2::Y * 0.16 * u,
            top + vec2(-0.054, 0.) * u,
            top + Vec2::Y * 0.07 * u,
            top + vec2(0.054, 0.) * u,
        ],
        GOLD,
        a,
    );
    let pos = |x: f32, y: f32| {
        let ripple = (x * 6.3 - t * 10. + 0.65 * y).sin();
        top + u * vec2(
            side * (0.62 * x + 0.041 * y * y),
            0.044 + 0.76 * y + 0.045 * ripple * x + 0.08 * x,
        )
    };
    for i in 0..12 {
        let x = i as f32 / 12.;
        let z = x + 1. / 12.;
        let wave = (x * 6.3 - t * 10.).cos() * 0.5 + 0.5;
        // 按旗面局部朝向给绸缎上色，波峰和阴影沿杆向外传递。
        let v = ((89 + (wave * 91.) as u32) << 16)
            | ((17 + (wave * 31.) as u32) << 8)
            | (29 + (wave * 6.) as u32);
        b.gem(
            [pos(x, 0.), pos(z, 0.), pos(z, 1.), pos(x, 1.)],
            Palette(v, v, v),
            a,
        );
    }
    for j in 0..3 {
        let y = (j as f32 + 0.5) / 3.;
        let tail = |q: f32| {
            pos(
                1. + 0.55 * q,
                y + q * 0.10 * (q * 7. - t * 13. + j as f32).sin(),
            )
        };
        facet(
            b,
            [
                pos(1., y - 0.16),
                tail(0.47) + Vec2::Y * 0.048 * u,
                tail(1.),
                pos(1., y + 0.15),
            ],
            CINNABAR,
            a,
        );
        b.stroke(10, tail, 0.017 * u, GOLD.1, a);
    }
    for v in [0.04, 0.96] {
        b.stroke(15, |x| pos(x, v), 0.019 * u, GOLD.2, a);
        b.stroke(15, |y| pos(v, y), 0.018 * u, GOLD.2, a);
    }
    let mark = |x: f32, y: f32| pos(0.5 + side * (x - 0.5), y);
    for (x1, y1, x2, y2) in [
        (0.52, 0.12, 0.14, 0.46),
        (0.48, 0.14, 0.88, 0.42),
        (0.42, 0.34, 0.57, 0.47),
        (0.21, 0.54, 0.79, 0.50),
        (0.77, 0.5, 0.51, 0.72),
        (0.36, 0.62, 0.60, 0.86),
    ] {
        b.stroke(
            8,
            |v| mark(mix(x1, x2, v), mix(y1, y2, v)),
            0.035 * u,
            GOLD.2,
            a,
        );
    }
    b.star(top, u * 0.12, GOLD, a, t * 2.);
}

fn mix(x: f32, y: f32, t: f32) -> f32 {
    x + (y - x) * t
}
