//! 刘备·鼓舞。金凤展翼时恢复生效。每位友军的光环和数值由各自的命中层处理。
use super::*;

// 正面和侧面两套动画共用同一种坐标系。图集里的胸口固定在 pivot 像素。
// 先定位胸口再按相同的比例和朝向还原挂点，脱落的羽毛仅取出生瞬间的姿势。
pub(super) struct Flight {
    pub(super) chest: Vec2,
    pub(super) frame: usize,
    pixel: f32,
    flip: bool,
}

impl Flight {
    pub(super) fn new(chest: Vec2, width: f32, frame: f32, flip: bool) -> Self {
        Self {
            chest,
            frame: frame.round().clamp(0., 63.) as usize,
            pixel: width / 384.,
            flip,
        }
    }

    pub(super) fn at(&self, [x, y]: [i16; 2]) -> Vec2 {
        let dx = if self.flip { -x } else { x };
        self.chest + vec2(dx as f32, y as f32) * self.pixel
    }

    pub(super) fn draw(&self, b: &mut Brush, [x, y]: [i16; 2], a: f32) {
        b.beast(
            self.at([192 - x, 160 - y]),
            vec2(384., 320.) * self.pixel,
            self.frame as f32 / 63.,
            0.,
            self.flip,
            a,
        );
    }
}

// dev/effekseer/birds.py 导出每帧相对胸口的左翼、右翼、主尾羽坐标。
const CHEST: [i16; 2] = [192, 145];
const MARKS: [[[i16; 2]; 3]; 64] = [
    [[-18, -4], [19, -4], [0, 6]],
    [[-23, -5], [24, -5], [0, 8]],
    [[-33, -7], [34, -7], [0, 11]],
    [[-47, -10], [48, -11], [0, 15]],
    [[-63, -13], [64, -15], [0, 20]],
    [[-81, -17], [82, -20], [0, 26]],
    [[-100, -22], [100, -25], [0, 32]],
    [[-119, -26], [117, -30], [0, 38]],
    [[-135, -31], [133, -34], [0, 43]],
    [[-149, -36], [145, -38], [0, 47]],
    [[-157, -42], [153, -43], [0, 51]],
    [[-160, -49], [155, -49], [0, 53]],
    [[-156, -55], [152, -53], [0, 53]],
    [[-151, -62], [147, -59], [0, 53]],
    [[-145, -69], [142, -64], [0, 53]],
    [[-139, -76], [138, -71], [0, 53]],
    [[-133, -83], [133, -78], [0, 53]],
    [[-128, -90], [129, -85], [0, 53]],
    [[-122, -96], [125, -92], [0, 53]],
    [[-118, -102], [121, -99], [0, 53]],
    [[-114, -107], [118, -105], [0, 53]],
    [[-111, -112], [116, -111], [0, 53]],
    [[-109, -115], [114, -116], [0, 53]],
    [[-108, -117], [113, -119], [0, 53]],
    [[-109, -118], [113, -121], [0, 53]],
    [[-111, -117], [114, -121], [0, 53]],
    [[-114, -115], [115, -120], [0, 53]],
    [[-117, -111], [118, -116], [0, 53]],
    [[-122, -106], [121, -111], [0, 53]],
    [[-127, -100], [124, -105], [0, 53]],
    [[-131, -94], [128, -98], [0, 53]],
    [[-136, -87], [132, -89], [0, 53]],
    [[-141, -80], [136, -81], [0, 53]],
    [[-145, -73], [140, -72], [0, 53]],
    [[-149, -66], [144, -64], [0, 53]],
    [[-152, -59], [148, -56], [0, 53]],
    [[-155, -53], [152, -49], [0, 53]],
    [[-157, -48], [155, -43], [0, 53]],
    [[-158, -45], [158, -40], [0, 53]],
    [[-158, -43], [160, -38], [0, 53]],
    [[-157, -43], [160, -38], [0, 53]],
    [[-155, -44], [159, -41], [0, 53]],
    [[-153, -47], [158, -45], [0, 53]],
    [[-150, -52], [155, -52], [0, 53]],
    [[-146, -58], [152, -59], [0, 53]],
    [[-143, -65], [147, -67], [0, 53]],
    [[-139, -72], [143, -76], [0, 53]],
    [[-135, -80], [138, -85], [0, 53]],
    [[-131, -89], [132, -94], [0, 53]],
    [[-127, -97], [127, -102], [0, 53]],
    [[-123, -104], [122, -109], [0, 53]],
    [[-120, -111], [117, -115], [0, 53]],
    [[-117, -117], [113, -120], [0, 53]],
    [[-115, -120], [110, -122], [0, 53]],
    [[-113, -122], [108, -123], [0, 53]],
    [[-112, -123], [107, -122], [0, 53]],
    [[-111, -123], [107, -121], [0, 53]],
    [[-110, -123], [107, -120], [0, 53]],
    [[-109, -123], [107, -118], [0, 53]],
    [[-108, -122], [107, -117], [0, 53]],
    [[-107, -122], [108, -116], [0, 53]],
    [[-107, -121], [109, -116], [0, 53]],
    [[-107, -119], [110, -115], [0, 53]],
    [[-107, -118], [111, -115], [0, 53]],
];

impl Cast<'_> {
    fn gold_flight(&self, dt: f32) -> Flight {
        // 从选定格的正中心升起，第 24 帧展翼，按原有时刻触发治疗。
        let frame = if dt <= 0. {
            24. * (1. + dt / 0.45)
        } else {
            24. + 39. * dt / 0.745
        };
        let rise = ease((dt + 0.42) / 0.254);
        let beat = pulse(dt, -0.08, 0.225, 0.52);
        let depart = ease((dt - 0.37) / 0.375);
        let height = 0.235 - 1.17 * rise - 0.073 * beat - 0.096 * depart;
        let chest = self.to + Vec2::Y * (self.tile * height);
        let width =
            self.tile * (1.05 + 2.14 * ease((dt + 0.356) / 0.337) + 0.21 * beat - 0.34 * depart);
        Flight::new(chest, width, frame, false)
    }

    pub(super) fn phoenix_anchor(&self, dt: f32, right: bool) -> Vec2 {
        let bird = self.gold_flight(dt);
        bird.chest
            .lerp(bird.at(MARKS[bird.frame][right as usize]), 0.82)
    }

    pub(super) fn rally_phoenix(&self, b: &mut Brush, ground: bool) {
        let dt = self.age - self.skill.contact();
        let u = self.tile;
        if ground {
            bonfire(b, self.to + Vec2::Y * u * 0.365, u, dt);
        }
        // 火芯脱离地面、越过头顶后才显出完整轮廓，避免蓄力白闪遮住刘备。
        let a = ease((dt + 0.318) / 0.132) * (1. - ease((dt - 0.48) / 0.265));
        if a < 0.005 {
            return;
        }
        let bird = self.gold_flight(dt);
        if ground {
            b.bloom(bird.chest, u * 1.18, u * 0.85, 0xff510b, a * 0.35);
        } else {
            let tail = bird.at(MARKS[bird.frame][2]);
            b.mist(
                tail.lerp(bird.chest, 0.39),
                (bird.chest - tail) * 0.65,
                0.45,
                0xff5306,
                a * 0.36,
            );
            bird.draw(b, CHEST, a);
        }
    }
}

// 地火从余烬聚拢到短暂白热。白光只落在火堆，波前贴地越过剑尖。
fn bonfire(b: &mut Brush, p: Vec2, u: f32, dt: f32) {
    let t = dt + 0.409;
    let gather = ease((t + 0.31) / 0.31);
    let flash = pulse(t, -0.081, 0., 0.129);
    let a = ease((t + 0.34) / 0.082) * (1. - ease((t - 0.56) / 0.45));
    if a < 0.005 {
        return;
    }
    let heat = pulse(t, -0.29, 0.012, 0.49);
    let span = u * (0.39 + 0.43 * heat);
    b.bloom(
        p,
        span * 1.86,
        span * 0.69,
        0xff3915,
        a * (0.49 + 0.24 * heat),
    );
    b.bloom(p, span, span * 0.21, 0xff951d, a * 0.88);
    for i in 0..9 {
        let x = (i as f32 - 4.) / 4.;
        let w = t * 20. + TAU * noise(i + 121);
        let size = u * (0.095 + 0.25 * heat) * (0.6 + 0.63 * noise(i + 38)) * (1. + 0.25 * w.sin());
        let flame = p + vec2(x * span * 0.81, u * 0.018 * w.cos());
        let flow = vec2(0.19 * w.cos() - 0.23 * x, -1.) * size;
        fire_plume(b, flame, flow, a * (1. - 0.42 * x.abs()));
    }
    // 火星先沿弧线卷入焰心，骤亮后小股熔金沿惯性飞散。
    for i in 0..36 {
        let delay = noise(97 + i);
        let r = noise(203 + i);
        if t < 0. {
            let k = ease((gather - 0.43 * delay) / (1. - 0.43 * delay));
            let v = Vec2::from_angle(i as f32 * 2.4 + k * 1.36) * vec2(1., 0.38);
            let spark = p + u * (v * (1. - k) * (0.54 + r * 0.78) - Vec2::Y * (1. - k) * 0.46);
            b.spark(
                spark,
                -v * u * (0.021 + 0.109 * k),
                u * 0.013,
                0xffb541,
                (PI * k).sin() * 0.85,
            );
        } else {
            let k = (t - 0.064 * delay) / (0.29 + 0.39 * r);
            if !(0.0..1.0).contains(&k) {
                continue;
            }
            let h =
                Vec2::from_angle(PI * (0.053 + delay * 0.894)) * vec2(1., -1.) * (0.67 + 1.03 * r);
            let path = |s: f32| p + u * (h * s + Vec2::Y * s * s * 0.54);
            b.spark(
                path(k),
                path(k) - path(k - 0.054),
                u * (0.007 + 0.009 * delay),
                0xff9b1f,
                pulse(k, 0., 0.08, 1.) * 0.79,
            );
        }
    }
    if flash > 0. {
        let core = p - Vec2::Y * u * 0.18;
        b.bloom(core, u * 0.97, u * 1.06, 0xff8c27, flash);
        b.bloom(core, u * 0.48, u * 0.59, 0xffffd0, flash);
    }
    let shock = pulse(t, -0.011, 0.057, 0.345);
    if shock > 0. {
        let radius = u * (0.16 + 1.22 * (1. - (1. - (t / 0.345).clamp(0., 1.)).powi(2)));
        let rim = |s: f32| p + Vec2::from_angle(TAU * s) * vec2(1., 0.28) * radius;
        b.stroke(52, rim, u * 0.092, 0xff5e07, shock * 0.57);
        b.stroke(52, rim, u * 0.019, 0xffcb4f, shock * 0.89);
    }
}

// 深红根部、翻卷的焰身与短促黄芯。金凤的火堆和赤凤的火海用同一股上升气流。
pub(super) fn fire_plume(b: &mut Brush, p: Vec2, flow: Vec2, a: f32) {
    let h = flow.length();
    b.glow(p + flow * 0.31, h * 0.44, h * 0.72, 0xb31d0e, a * 0.8);
    b.mist(p + flow * 0.46, flow * 0.94, 0.37, 0xff4206, a * 0.92);
    b.bloom(p + flow * 0.2, h * 0.22, h * 0.46, 0xff9a13, a * 0.71);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn golden_phoenix_rises_from_selected_tile() {
        let cast = Cast {
            skill: Skill::Rally,
            rank: 0,
            from: vec2(64., 128.),
            to: vec2(192., 256.),
            tile: 64.,
            age: 0.,
            targets: &[],
        };
        let start = cast.gold_flight(-0.45).chest;
        let peak = cast.gold_flight(0.).chest;
        assert_eq!(start.x, cast.to.x);
        assert_eq!(peak.x, cast.to.x);
        assert!(start.y > cast.to.y && peak.y < cast.to.y);
    }
}
