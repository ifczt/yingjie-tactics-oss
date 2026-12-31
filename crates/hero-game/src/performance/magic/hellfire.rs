//! 业火。蓄势时地壳沿熔缝掀起，火柱外翻，浓烟中的怒目只在焰峰时显现。
use super::*;

impl Cast<'_> {
    pub(super) fn hellfire(&self, b: &mut Brush, ground: bool) {
        let dt = self.age - self.skill.contact();
        if !(-0.48..0.81).contains(&dt) {
            return;
        }
        let u = self.tile;
        let feet = self.to + Vec2::Y * u * 0.38;
        let rank = self.rank.min(4) as u32;
        if ground {
            fault(b, feet, u, dt, rank);
            return;
        }
        let heat = pulse(dt, -0.095, 0.08, 0.54);
        b.bloom(feet, u * 1.7, u * 0.44, 0xff4811, 0.81 * heat);
        if dt < -0.08 {
            return;
        }
        // 同一股热流在两侧经过不同的裂口，每个裂口分开起焰、折返和熄灭。
        for side in [-1., 1.] {
            for lane in 0..4 {
                plume(b, feet, u, dt, side, lane);
            }
        }
        wrath(b, feet, u, dt);
        // 升起的玄岩先在半空停留，失去热流支托后再分别砸回原有地面。
        for j in 0..10 + rank {
            let side = if j % 2 == 0 { -1. } else { 1. };
            let age = dt - noise(j + 37) * 0.12;
            let a = pulse(age, 0., 0.09, 0.58);
            if a <= 0. {
                continue;
            }
            let lift = (1. - (1. - age * 4.1).powi(2)).max(0.);
            let y = (0.16 + noise(j + 15) * 1.36) * lift;
            let x = side * (0.46 + noise(j + 93) * 0.54 + age * 1.34);
            let at = feet + vec2(x, -y) * u;
            let r = u * (0.034 + noise(j + 11) * 0.071);
            b.bloom(at, r * 2.6, r * 3.1, 0xfb3909, a * 0.54);
            wake::stone(b, at, r, side * age * 6.1, a);
            b.ray(
                at + vec2(-side, 0.2) * r,
                at + vec2(0., 1.) * r,
                r * 0.14,
                0xffad37,
                a,
            );
        }
        for i in 0..14 + rank * 3 {
            let phase = noise(i + 17);
            let age = (dt - 0.14 * phase) / (0.42 + 0.25 * noise(i + 101));
            if !(0.0..1.).contains(&age) {
                continue;
            }
            let s = if i % 2 == 0 { -1. } else { 1. };
            let x = s * (0.33 + 0.96 * noise(i + 23) + 0.3 * (age * 5. + phase * TAU).sin());
            let pos = feet + u * vec2(x, -age * (1.44 + noise(i + 62)));
            let dir = Vec2::from_angle(age * 4.2 + phase * TAU);
            b.glint(
                pos,
                dir * u * (0.045 + phase * 0.071),
                0xffcd5d,
                (age * PI).sin(),
            );
        }
    }
}

// 不同频率的扰动沿焰柱上行。笔触不随帧率抽动，停顿时炭边和内焰一起凝住。
fn eddy(x: f32) -> f32 {
    0.57 * x.sin() + 0.29 * (2.34 * x + 0.8).cos() + 0.14 * (4.07 * x - 1.4).sin()
}

fn plume(b: &mut Brush, feet: Vec2, u: f32, dt: f32, side: f32, lane: usize) {
    // 迟发的外焰从上一股的肩部脱出，主焰留下的暗部不能被后续亮线全盖住。
    let seed = lane as u32 * 19 + if side < 0. { 11 } else { 37 };
    let lag = [0., 0.036, 0.068, 0.126][lane] + 0.027 * (noise(seed) - 0.5);
    let age = dt - lag;
    let a = pulse(age, -0.032, 0.114, 0.43 + 0.046 * noise(seed + 1));
    if a < 0.005 {
        return;
    }
    let height = [2.14, 1.53, 1.92, 1.06][lane] * (0.96 + noise(seed + 3) * 0.076);
    let reach = [0.74, 1.14, 0.45, 1.21][lane] * (0.9 + noise(seed + 4) * 0.16);
    let grow = ease((age + 0.035) / (0.154 + 0.028 * noise(seed + 6)));
    let peel = ease((age - 0.12) / (0.28 + 0.074 * noise(seed + 8)));
    let phase = lane as f32 * 1.37 + side * 0.67;
    let pressure = |q: f32| eddy(18. * q - age * 32. + phase);
    let spread = 2.92 - noise(seed + 7) * 0.39;
    let root = 0.21 + 0.21 * noise(seed + 9);
    let center = |q: f32| {
        let v = grow * q + (1. - q) * peel * 0.61;
        let fold = (v * 8. - dt * 18. + phase).sin() * (0.061 + 0.114 * v);
        let rip = eddy(16. * v - age * 34. + phase) * (0.033 + v * 0.087);
        let shoulder = (v * spread).sin();
        let x = root + reach * shoulder + fold + rip + peel * 0.16;
        let y = v * height + fold * 0.35 + rip * 0.42 + peel * 0.18;
        feet + u * vec2(side * x, -y)
    };
    let width = u * [0.234, 0.157, 0.124, 0.095][lane];
    let heat = a * [1., 0.87, 0.96, 0.69][lane];
    let edge = |q: f32| {
        let sharp = (q * PI).sin().max(0.);
        center(q) - vec2(side, 0.06) * width * sharp * (0.16 + pressure(q) * 0.46)
    };
    b.stroke(32, center, width * 1.46, 0x4b071e, heat * 0.83);
    b.stroke(32, center, width * 1.09, 0xfc250b, heat);
    // 从粗焰根到尖端连续变细，碎金沿向内的折边断续流动。
    // 一段的尾截面直接继承给下一段，避免高速翻卷时产生断缝。
    let section = |q: f32| {
        let here = edge(q);
        let tangent = edge((q + 0.014).min(1.)) - edge((q - 0.014).max(0.));
        let turbulent = pressure(q);
        let taper = (q * PI).sin().max(0.).sqrt() * (1.17 - 0.6 * q);
        let half =
            tangent.normalize_or_zero().perp() * side * width * taper * (0.65 + turbulent * 0.37);
        let light = heat * (0.78 + 0.22 * eddy(q * 13. - age * 22. + phase));
        (
            [
                here - half,
                here - half * 0.19,
                here,
                here + half * 0.12,
                here + half * 0.76,
            ],
            [0., light, light, light * 0.92, 0.],
        )
    };
    let colors = [0xfb3907, 0xff9007, 0xfff7bb, 0xffbb1a, 0xff3507];
    let (mut prev, mut fade) = section(0.);
    for i in 1..=36 {
        let (next, alpha) = section(i as f32 / 36.);
        for j in 0..4 {
            b.facet(
                [prev[j], next[j], next[j + 1], prev[j + 1]],
                [colors[j], colors[j], colors[j + 1], colors[j + 1]],
                [fade[j], alpha[j], alpha[j + 1], fade[j + 1]],
            );
        }
        prev = next;
        fade = alpha;
    }
    // 撕裂的外缘被上升气流带走，每片只亮一小段。
    for j in 0..4 {
        let id = seed + j * 107;
        let t = (age * (2.2 + 0.5 * noise(id)) + noise(id + 27)).rem_euclid(1.);
        let w = heat * (t * PI).sin() * grow;
        let length = (0.23 + noise(id + 2) * 0.27) * (1. - 0.61 * t);
        let point = center(t);
        let split = |q: f32| {
            let v = (t + q * 0.21).min(1.);
            let slip = 0.48 * q + 0.23 * (q * 5.3 + phase + dt * 17.).sin() * q;
            point.lerp(center(v), 1. - q * 0.74) + u * length * vec2(side * slip, -q * q)
        };
        b.stroke(11, split, width * 0.56, 0xe91f08, w * 0.84);
        b.stroke(11, split, width * 0.17, 0xff9821, w);
        b.mist(
            point,
            vec2(side * 0.12, -0.31) * u,
            0.59,
            0xff4912,
            w * 0.66,
        );
        b.spark(
            edge(t),
            edge(t) - edge((t - 0.045).max(0.)),
            u * 0.014,
            0xffef86,
            w,
        );
    }
}

fn fault(b: &mut Brush, feet: Vec2, u: f32, dt: f32, rank: u32) {
    let width = pulse(dt, -0.45, 0.01, 0.76);
    b.glow(feet, u * 1.86, u * 0.74, 0x170615, 0.96 * width);
    b.glow(feet, u * 1.32, u * 0.44, 0x9b1209, 0.87 * width);
    // 预先定下折点，再让裂隙沿石缝生长。露出的岩壁一侧受光，另一侧留焦黑色。
    let total = 12 + rank;
    let stone = |i: u32| {
        let i = i % total;
        let angle = (i as f32 + noise(i * 19 + 13) * 0.65) * TAU / total as f32;
        let ray = Vec2::from_angle(angle);
        let span = 0.94 + noise(i * 7 + 1) * 0.91;
        let p = |j: u32, x: f32| {
            let step = 0.34 * (noise(17 * i + j * 7 + 3) - 0.5) * (0.48 + x);
            feet + u * (ray * span * x + ray.perp() * step) * vec2(1., 0.42)
        };
        [
            feet,
            p(0, 0.22),
            p(1, 0.39),
            p(2, 0.49),
            p(3, 0.67),
            p(4, 0.76),
            p(5, 1.),
        ]
    };
    for i in 0..total {
        let t = dt - 0.12 * noise(i + 14);
        let a = pulse(t, -0.46, -0.02, 0.67);
        if a < 0.005 {
            continue;
        }
        let k = ease((t + 0.46) / 0.52);
        let lift = Vec2::Y * u * (0.045 + 0.20 * noise(i + 32)) * pulse(t, -0.11, 0.052, 0.47);
        let path = stone(i);
        let next = stone(i + 1);
        let plate = a * ease((k - 0.22) / 0.54);
        let p = path[2] - lift;
        let q = next[2] - lift * 0.61;
        let lip = p.lerp(q, 0.56) + vec2(0.09 * (noise(i + 42) - 0.5), 0.042) * u;
        b.facet(
            [p, lip, q, next[4]],
            [0x8f2312, 0x370e11, 0x541014, 0x181126],
            [plate, plate, plate, 0.],
        );
        b.facet(
            [p, lip, next[4], path[4]],
            [0x75200d, 0x3a0d1a, 0x170b12, 0x211118],
            [plate, plate, 0., 0.],
        );
        for (left, right) in [(p, lip), (lip, q)] {
            b.facet(
                [left, left + lift, right + lift, right],
                [0xff6110, 0x3f080d, 0x220917, 0xb7270c],
                [plate; 4],
            );
            b.ray(left, right, 0.026 * u, 0xff9f41, plate);
        }
        // 熔液顺着新裂口脉动，接近末梢时只留下猩红细丝。
        let crack = |q: f32| {
            let v = q * k;
            let j = ((v * 6.) as usize).min(5);
            path[j].lerp(path[j + 1], v * 6. - j as f32) - lift * (v * PI).sin()
        };
        let pressure = 0.91 + 0.18 * eddy(t * 24. + i as f32);
        let w = u * pressure;
        b.stroke(18, crack, 0.083 * w, 0x260819, a);
        b.stroke(18, crack, 0.048 * w, 0xfa340c, a);
        b.stroke(18, crack, 0.015 * w, 0xffc63f, a);
        let cover = ease((k - 0.66) / 0.21);
        if cover > 0. && i % 3 != 0 {
            let start = crack(0.66 / k);
            let branch = (path[5] - path[4]).perp().normalize_or_zero() * u * 0.16;
            let end = start + (branch + (path[6] - path[4]) * 0.34) * cover;
            b.ray(start, end, w * 0.019, 0xe85215, a * 0.87);
        }
        let tip = crack(0.96);
        b.bloom(tip, w * 0.14, w * 0.064, 0xff6412, a * 0.72);
        b.spark(
            tip,
            (tip - crack(0.89)) * 0.61,
            0.013 * u,
            0xffbf2b,
            a * (1. - k),
        );
    }
}

fn wrath(b: &mut Brush, feet: Vec2, u: f32, dt: f32) {
    let a = pulse(dt, 0.045, 0.182, 0.442);
    if a <= 0. {
        return;
    }
    // 眉骨先从暗烟里浮起，眼光压向中心后随烟散开。亮部始终在伤害数字上方。
    let rise = ease((dt - 0.053) / 0.37);
    let resolve = pulse(dt, 0.065, 0.176, 0.392);
    let drift = 0.064 * (dt * 14. - 1.94).sin();
    let o = feet + u * vec2(drift, -1.59 - rise * 0.14);
    let u = u * (0.91 + 0.15 * rise);
    for side in [-1., 1.] {
        let f = |q: f32| eddy(12.2 * q - dt * 21. + side * 0.94);
        let v = |x: f32, y: f32| o + vec2(side * x, y + side * x * drift) * u;
        let smoke = v(0.26, 0.06);
        b.vapour(
            smoke,
            vec2(side * 0.59, -0.07) * u,
            0.87,
            0x180515,
            a * 0.98,
        );
        b.vapour(
            v(0.28, 0.03),
            vec2(side * 0.42, -0.12) * u,
            0.63,
            0x270614,
            a * 0.93,
        );
        let brow = |q: f32| {
            let sway = f(q) * q;
            v(
                0.041 + 0.77 * q - 0.23 * q * q + 0.036 * sway,
                0.051 - 0.58 * q + 0.075 * (q * PI * 3.).sin() + 0.072 * sway,
            )
        };
        let ridge = |q: f32| brow(q) + vec2(side * 0.044, -0.04) * u * (1. - q) * (q * PI).sin();
        b.stroke(23, brow, 0.157 * u, 0x5b081b, a);
        b.stroke(23, brow, 0.094 * u, 0xff320e, a);
        b.stroke(23, ridge, 0.031 * u, 0xffc141, a);
        // 眉梢分叉随烟上卷，笔锋伸出外焰时不形成封闭的圆角。
        let wisp = |q: f32| {
            let untwist = 0.073 * (q * 5.6 - dt * 14. + side).sin();
            brow(0.38 + q * 0.48) + u * q * vec2(side * (0.11 + untwist), 0.088 - q * 0.16)
        };
        b.stroke(15, wisp, 0.047 * u, 0xec350b, a * 0.87);
        b.stroke(15, wisp, 0.013 * u, 0xffbf3f, a);
        let slit = |q: f32| {
            v(
                0.073 + 0.404 * q,
                0.088 - 0.214 * q - 0.023 * (q * PI).sin(),
            )
        };
        let lower = |q: f32| slit(q) + Vec2::Y * u * (q * PI).sin() * (0.054 + 0.076 * resolve);
        let k = resolve * (0.91 + 0.09 * (dt * 42. + side).sin());
        b.bloom(v(0.247, 0.023), 0.34 * u, 0.18 * u, 0xff5207, a);
        b.stroke(16, slit, 0.072 * u, 0x3b0613, a);
        for j in 0..12 {
            let x = j as f32 / 12.;
            let y = (j + 1) as f32 / 12.;
            b.facet(
                [slit(x), slit(y), lower(y), lower(x)],
                [0xff6813, 0xff6813, 0xffc843, 0xffc843],
                [k; 4],
            );
        }
        b.stroke(14, lower, 0.026 * u, 0xff6912, a);
        let light = |q: f32| slit(q).lerp(lower(q), 0.42);
        b.stroke(14, light, 0.042 * u, 0xfff5ae, k);
        // 瞳缝从两端收窄。眼角只留一道飞白，不画脸谱外框。
        let iris = 0.386 + side * drift * 0.4;
        let gaze = light(iris);
        b.ray(
            slit(iris) - Vec2::Y * u * 0.02,
            lower(iris),
            0.033 * u,
            0x6e0814,
            k,
        );
        b.spark(gaze, Vec2::Y * u * 0.061, 0.011 * u, 0xfff5bb, k);
        let cheek = |q: f32| {
            let fold = f(q) * 0.039;
            v(
                0.67 - 0.47 * q * q + fold + 0.091 * (q * 6.4).sin(),
                -0.26 + 0.72 * q - 0.16 * q * q + 0.082 * (q * 6.2).sin() + fold,
            )
        };
        b.stroke(22, cheek, 0.102 * u, 0x681018, a * 0.81);
        b.stroke(22, cheek, 0.047 * u, 0xde2308, a);
        b.stroke(22, |q| cheek(q * 0.84), 0.014 * u, 0xffb23a, a);
    }
    let mark = |q: f32| o + u * vec2(eddy(q * 7. - dt * 21.) * q * 0.103, -0.01 - q * 0.554);
    b.stroke(17, mark, u * 0.117, 0x990612, a);
    b.stroke(17, mark, u * 0.072, 0xff5112, a);
    b.stroke(17, mark, u * 0.026, 0xffd34d, a);
    b.glint(mark(0.37), Vec2::Y * u * 0.209, 0xffe36d, resolve);
}
