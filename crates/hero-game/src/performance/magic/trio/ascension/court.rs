use super::*;

const ROSE: Palette = Palette(0x820851, 0xff6694, 0xfff7df);
const PEARL: Palette = Palette(0x204275, 0x87ebed, 0xfffddb);

impl Way {
    pub(super) fn liu(self, c: &Cast, b: &mut Brush, ground: bool, tip: Vec2) {
        let (u, t) = (c.tile, c.age);
        let dt = t - c.skill.contact();
        let heal = c.skill == Skill::Heal;
        let ink = self.ink();
        let a = pulse(dt, -0.35, 0.022, 0.76);
        if a <= 0. {
            return;
        }
        // 群体主纹只出现一组，逐人的光带、花瓣和授印留给真实受益的队伍。
        if !heal && ground {
            let center = c.to;
            if self == Sage {
                twins(b, center, u, dt, a);
            } else {
                let raise = ease((dt + 0.32) / 0.33);
                for f in [-1.0_f32, 1., 0.] {
                    let p = center + vec2(f * 1.32, 0.24 + 0.09 * f.abs()) * u;
                    standard(b, p, u * (1. - f.abs() * 0.24), f, t, raise, a);
                }
                orbit(
                    b,
                    center + Vec2::Y * u * 0.32,
                    u * (1.27 + 0.69 * raise),
                    0.36,
                    t * 1.74,
                    GOLD,
                    a,
                );
            }
        }
        for h in c.targets.iter().filter(|h| h.landed) {
            let foot = h.pos + Vec2::Y * u * 0.39;
            let seed = (h.id % 257) * 89;
            let rise = ease((dt + 0.26) / 0.48);
            let glow = pulse(dt, -0.14, 0.04, 0.65);
            let r = if heal { 1.06 } else { 0.59 };
            if ground {
                b.mist(foot, Vec2::X * u * r * 1.96, 0.61, ink.1, 0.68 * a);
                orbit(
                    b,
                    foot,
                    u * r * (0.39 + 0.68 * rise),
                    0.38,
                    -t * 1.6,
                    ink,
                    a,
                );
            } else {
                let head = ease((dt + 0.33) / 0.33);
                let tail = ease((dt + 0.14) / 0.29);
                if head > tail && c.from.distance(h.pos) > 0.45 * u {
                    let path = |s: f32| {
                        let q = tail + s * (head - tail);
                        tip.lerp(h.pos, q) - Vec2::Y * u * 0.6 * (q * PI).sin()
                    };
                    b.fire(29, path, u * 0.058, ink, a);
                    b.stroke(
                        29,
                        |s| path(s) + Vec2::Y * u * 0.1 * (s * TAU + t * 17.).sin(),
                        u * 0.024,
                        GOLD.2,
                        a,
                    );
                    b.glint(path(1.), Vec2::X * u * 0.38, GOLD.2, a);
                }
                b.glint(h.pos, Vec2::Y * u * 0.63, ink.2, glow * 0.76);
                // 每人各起一束微光，脚下起步，达到最高处前逐渐收细。
                for i in 0..if heal { 64 } else { 23 } {
                    let q =
                        (dt + 0.18 - noise(i + seed) * 0.32) / (0.31 + noise(i + seed + 8) * 0.47);
                    if !(0.0..1.).contains(&q) {
                        continue;
                    }
                    let k = noise(seed + 3 + i);
                    let angle = k * TAU + q * 2.41;
                    let v = vec2(
                        r * angle.cos() * (0.74 + 0.23 * k),
                        0.15 * angle.sin() - q * (0.84 + r * 0.82 * k),
                    );
                    let p = foot + v * u;
                    let fade = (q * PI).sin() * a;
                    let vel = vec2(-angle.sin() * 0.31, -1.) * u;
                    if i % 6 == 0 && self == Sage {
                        let d = Vec2::from_angle(angle + q * 6.) * u * 0.14;
                        petal(
                            b,
                            p,
                            d,
                            u * 0.031,
                            if i % 12 == 0 { ROSE } else { PEARL },
                            fade,
                        );
                    } else {
                        b.spark(
                            p,
                            vel * 0.062,
                            u * (0.009 + 0.013 * k),
                            if i % 2 == 0 { ink.2 } else { GOLD.1 },
                            fade,
                        );
                    }
                }
            }
            if self == Sage {
                lotus(b, foot, u * if heal { 1.0 } else { 0.48 }, dt, a, ground);
            } else if heal {
                coronation(b, h.pos, u, dt, a, ground);
            } else if !ground {
                let center = foot - Vec2::Y * u * (0.07 + 0.35 * rise);
                for side in [-1., 1.] {
                    for i in 0..3 {
                        let f = i as f32 / 2.;
                        let v = vec2(side * (0.44 - 0.23 * f), -0.26 - 0.18 * f) * u;
                        petal(b, center + Vec2::Y * u * 0.18 * f, v, u * 0.046, GOLD, a);
                    }
                }
                b.glint(center, Vec2::Y * 0.34 * u, GOLD.2, a);
            }
        }
    }
}

// 一瓣沿弯曲的中脉铺出两张受光面，尖端反卷，边缘由深色过渡到金色。
fn petal(b: &mut Brush, p: Vec2, axis: Vec2, w: f32, ink: Palette, a: f32) {
    if a < 0.005 || axis.length() < 0.1 {
        return;
    }
    let n = axis.normalize().perp();
    let center = |q: f32| p + axis * q + Vec2::Y * (q * PI).sin() * w * 0.68;
    for side in [-1., 1.] {
        let rim = |q: f32| center(q) + n * side * w * (q * PI).sin().max(0.).powf(0.81);
        for i in 0..11 {
            let x = i as f32 / 11.;
            let y = (i + 1) as f32 / 11.;
            let mid = if side > 0. { ink.1 } else { ink.0 };
            b.facet(
                [center(x), rim(x), rim(y), center(y)],
                [mid, ink.2, ink.2, mid],
                [a * 0.68, a * 0.84, a * 0.84, a * 0.68],
            );
        }
        b.stroke(13, rim, w * 0.12, ink.2, a);
    }
    b.stroke(12, center, w * 0.14, ink.2, a * 0.86);
}

fn lotus(b: &mut Brush, p: Vec2, u: f32, dt: f32, a: f32, ground: bool) {
    let open = ease((dt + 0.25) / 0.45);
    let center = p - Vec2::Y * u * (0.04 + 0.076 * open);
    if ground {
        let halo = p - Vec2::Y * u * 0.76;
        b.bloom(halo, u * 1.64, u * 1.38, JADE.1, a * 0.59);
        orbit(
            b,
            halo,
            u * (0.32 + 0.76 * open),
            1.,
            dt * 1.31,
            GOLD,
            a * 0.75,
        );
        for i in 0..9 {
            let x = (i as f32 - 4.) / 4.;
            let d = vec2(
                x * (0.33 + 0.94 * open),
                -1.57 + 0.81 * x * x - 0.085 * (dt * 6. + x * 3.).sin(),
            ) * u;
            let age = ease((dt + 0.32 - 0.11 * x.abs()) / 0.33);
            petal(
                b,
                center,
                d * age,
                0.238 * u,
                if i % 2 == 0 { JADE } else { ROSE },
                a * 0.72,
            );
            b.spark(center + d * age, Vec2::ZERO, u * 0.029, GOLD.2, a);
        }
    }
    // 后半圈压在人物下面，前半圈降低，保留受术者的脸和飘字。
    for i in 0..12 {
        let f = TAU * i as f32 / 12. + dt * 0.86;
        if (f.sin() < 0.) != ground {
            continue;
        }
        let d = vec2(
            f.cos() * (0.23 + 0.92 * open),
            0.29 * f.sin() * open - 0.59 + 0.26 * open,
        ) * u;
        petal(b, center, d, 0.142 * u, JADE, 0.94 * a);
    }
    for i in -4..=4 {
        let x = i as f32 / 4.;
        let grow = ease((dt + 0.17 - 0.075 * x.abs()) / 0.31);
        let axis = vec2(x * (0.28 + 0.68 * grow), -0.96 + 0.48 * x * x + 0.06 * grow) * u;
        let scale = if ground { 1.34 } else { 0.27 + 0.53 * x.abs() };
        let base = center + Vec2::Y * 0.035 * u;
        petal(
            b,
            base,
            axis * scale,
            0.133 * u,
            if i % 2 == 0 { ROSE } else { PEARL },
            a * grow,
        );
        if !ground {
            b.glint(base + axis * scale, axis * 0.16, GOLD.2, a * grow);
        }
    }
    if !ground {
        b.star(center - Vec2::Y * u * 0.13, u * 0.29, GOLD, a, dt * 2.3);
    }
}

// 双凤从剑锋上方交会，授予治疗的一拍向两翼分飞，尾羽牵出两条金线。
fn twins(b: &mut Brush, center: Vec2, u: f32, dt: f32, a: f32) {
    let q = ease((dt + 0.36) / 0.95);
    let raise = ease((dt + 0.31) / 0.36);
    let spread = ease((dt + 0.22) / 0.57);
    let chest = center - Vec2::Y * u * (0.17 + 0.72 * raise + 0.13 * q);
    b.bloom(chest, 2.61 * u, 1.28 * u, GOLD.1, a * 0.65);
    let pearl = chest - Vec2::Y * u * 0.21;
    orbit(b, pearl, u * (0.43 + 0.26 * raise), 1., dt * 3.4, GOLD, a);
    b.star(pearl, u * 0.43, PEARL, a, dt);
    for side in [-1., 1.] {
        let p = chest + vec2(side * (0.59 + 1.04 * spread), -0.12 * (q * PI).sin()) * u;
        for i in 0..5 {
            let y = i as f32 * 0.12;
            let tail = |s: f32| {
                p.lerp(center + vec2(-side * y * 0.87, 0.22) * u, s)
                    + vec2(
                        side * (0.35 - y),
                        0.21 * (s * TAU + dt * 6. + y * 3.).sin() - 0.14,
                    ) * (s * PI).sin()
                        * u
            };
            b.fire(
                26,
                tail,
                u * (0.062 - y * 0.061),
                if i % 2 == 0 { GOLD } else { JADE },
                a,
            );
            for j in 0..5 {
                let k = (j as f32 * 0.2 + q + y).fract();
                b.spark(
                    tail(k),
                    Vec2::Y * u * 0.056,
                    u * 0.017,
                    GOLD.2,
                    a * (k * PI).sin(),
                );
            }
        }
        let width = u * (1.34 + 0.95 * raise);
        b.beast(
            p,
            vec2(1., 320. / 384.) * width,
            0.09 + 0.89 * q,
            -side * (0.14 + 0.25 * q),
            side < 0.,
            a,
        );
    }
}

fn coronation(b: &mut Brush, p: Vec2, u: f32, dt: f32, a: f32, ground: bool) {
    let k = ease((dt + 0.33) / 0.33);
    let seat = p - Vec2::Y * u * (0.98 + 0.36 * (1. - k) + 0.08 * (dt * 9.).sin());
    if ground {
        b.bloom(seat, 1.83 * u, 1.45 * u, VIOLET.1, a * 0.7);
        for i in -5..=5 {
            let x = i as f32 / 5.;
            let peak = vec2(x * (0.55 + 0.67 * k), -1.51 + 0.89 * x * x) * u;
            let root = p + vec2(x * 0.37, 0.32) * u;
            let tip = p + peak;
            b.mist(root.lerp(tip, 0.5), (tip - root) * 0.79, 0.112, VIOLET.1, a);
            b.fire(
                15,
                |s| root.lerp(tip, s),
                0.038 * u,
                if i % 2 == 0 { VIOLET } else { GOLD },
                a,
            );
            b.glint(tip, Vec2::Y * u * 0.23, GOLD.2, a);
        }
        orbit(b, seat, u * (0.39 + 0.36 * k), 1., dt * 2.68, GOLD, a);
        b.seal(5, seat, u * (0.69 + 0.61 * k), 0., a);
    } else {
        for side in [-1., 1.] {
            let silk = |q: f32| {
                seat.lerp(p + Vec2::Y * u * 0.32, q)
                    + vec2(side * (0.55 + 0.39 * (PI * q + dt * 2.).sin()), 0.) * u
            };
            b.fire(31, silk, 0.048 * u, GOLD, a);
            for i in 0..8 {
                let v = silk((i as f32 / 8. + dt).rem_euclid(1.));
                b.gem(
                    [
                        v - Vec2::Y * u * 0.063,
                        v + Vec2::X * u * 0.04,
                        v + Vec2::Y * u * 0.063,
                        v - Vec2::X * u * 0.04,
                    ],
                    GOLD,
                    a,
                );
            }
        }
    }
}

// 丝绸以旗杆为固定边，沿纬线传播波动，金边、纹样和旗穗共用同一曲面。
fn standard(b: &mut Brush, foot: Vec2, u: f32, f: f32, t: f32, k: f32, a: f32) {
    let base = foot;
    let top = base + vec2(f * 0.47, -0.94 - 1.19 * k) * u;
    let d = (top - base).normalize();
    let n = d.perp();
    let at = |x: f32, y: f32| {
        let wave = (5.1 * y - 9. * t + 1.62 * x + f).sin();
        let w = (0.31 + 0.14 * k) * (1. - y * 0.12);
        top + n * u * (x * w + y * wave * 0.13)
            - d * u * (0.13 + y * (1.23 - 0.21 * x.abs()) + 0.04 * wave * y)
    };
    b.mist(base.lerp(top, 0.5), top - base, 0.49, VIOLET.1, a * 0.6);
    b.fire(12, |s| base.lerp(top, s), 0.043 * u, GOLD, a);
    b.ray(at(-1.26, 0.), at(1.26, 0.), u * 0.043, GOLD.1, a);
    for i in 0..16 {
        let y = i as f32 / 16.;
        let z = y + 0.0625;
        for x in [-1., 1.] {
            b.facet(
                [at(x, y), at(0., y), at(0., z), at(x, z)],
                [0x350749, 0x922258, 0x9e2352, 0x42084b],
                [0.97 * a; 4],
            );
            b.ray(at(x, y), at(x, z), u * 0.024, GOLD.2, a);
            b.ray(at(0.87 * x, y), at(0.87 * x, z), u * 0.014, GOLD.1, a);
        }
    }
    for s in [-1., 1.] {
        b.fire(9, |q| at(q * s, 1.), 0.034 * u, GOLD, a);
        b.fire(
            18,
            |q| at(s * (1.18 + 0.48 * q), q * 0.79),
            0.032 * u,
            GOLD,
            a,
        );
    }
    b.gem(
        [
            top + d * 0.14 * u,
            top + n * 0.055 * u,
            top - d * 0.12 * u,
            top - n * 0.055 * u,
        ],
        GOLD,
        a,
    );
    b.glint(top, n * 0.31 * u, GOLD.2, a);
    let p = at(0., 0.39);
    b.seal(if f == 0. { 5 } else { 4 }, p, u * 0.63, f * 0.22, a);
}
