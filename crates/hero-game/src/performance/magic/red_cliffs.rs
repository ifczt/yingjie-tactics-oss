//! 周瑜·赤壁烈焰。赤凤从施术者肩后飞向目标，俯冲到最低处时地火沿十字蔓延。
use super::phoenix::{fire_plume, Flight};
use super::*;

// dev/effekseer/birds.py 导出每帧相对胸口的近翼、长尾羽和喙尖坐标。
const CHEST: [i16; 2] = [212, 156];
const MARKS: [[[i16; 2]; 3]; 64] = [
    [[-18, 14], [-41, 7], [16, -6]],
    [[-23, 17], [-51, 11], [21, -8]],
    [[-39, 14], [-69, 17], [28, -12]],
    [[-62, 8], [-91, 26], [38, -17]],
    [[-91, -3], [-115, 37], [49, -23]],
    [[-116, -21], [-140, 49], [60, -30]],
    [[-128, -47], [-162, 61], [70, -37]],
    [[-126, -79], [-179, 71], [78, -43]],
    [[-115, -110], [-189, 78], [83, -47]],
    [[-105, -130], [-191, 79], [85, -48]],
    [[-111, -132], [-192, 77], [86, -49]],
    [[-123, -117], [-192, 69], [87, -49]],
    [[-140, -88], [-193, 59], [88, -49]],
    [[-156, -53], [-193, 49], [89, -48]],
    [[-154, -14], [-193, 38], [90, -46]],
    [[-120, 30], [-193, 23], [91, -44]],
    [[-71, 76], [-193, 9], [92, -42]],
    [[-29, 113], [-192, -1], [93, -40]],
    [[7, 132], [-191, -5], [94, -37]],
    [[14, 134], [-191, 1], [95, -35]],
    [[-18, 127], [-190, 13], [97, -31]],
    [[-66, 114], [-189, 29], [99, -27]],
    [[-105, 90], [-188, 45], [100, -22]],
    [[-132, 49], [-187, 56], [102, -16]],
    [[-152, 0], [-186, 63], [103, -10]],
    [[-159, -43], [-186, 68], [104, -4]],
    [[-147, -77], [-185, 72], [105, 3]],
    [[-123, -105], [-185, 73], [106, 10]],
    [[-109, -123], [-185, 71], [106, 17]],
    [[-116, -125], [-185, 64], [106, 23]],
    [[-129, -109], [-186, 53], [106, 28]],
    [[-146, -85], [-186, 40], [106, 33]],
    [[-162, -55], [-187, 26], [105, 38]],
    [[-159, -19], [-188, 15], [104, 42]],
    [[-127, 29], [-188, 4], [102, 45]],
    [[-80, 82], [-189, -8], [101, 48]],
    [[-39, 123], [-190, -19], [100, 51]],
    [[-8, 140], [-191, -28], [100, 52]],
    [[-2, 138], [-192, -33], [101, 53]],
    [[-31, 123], [-192, -35], [102, 51]],
    [[-74, 100], [-193, -34], [105, 47]],
    [[-110, 72], [-193, -31], [106, 42]],
    [[-140, 37], [-193, -27], [106, 36]],
    [[-165, -3], [-193, -21], [107, 28]],
    [[-174, -38], [-192, -15], [107, 20]],
    [[-165, -68], [-192, -4], [106, 11]],
    [[-145, -96], [-191, 11], [106, 2]],
    [[-123, -120], [-190, 26], [105, -5]],
    [[-109, -136], [-189, 39], [104, -12]],
    [[-117, -134], [-188, 44], [102, -19]],
    [[-122, -109], [-188, 42], [100, -25]],
    [[-109, -64], [-187, 36], [97, -31]],
    [[-91, -8], [-186, 27], [95, -37]],
    [[-72, 47], [-186, 17], [93, -41]],
    [[-59, 89], [-185, 8], [92, -45]],
    [[-54, 106], [-185, -1], [91, -48]],
    [[-59, 101], [-185, -6], [90, -49]],
    [[-68, 83], [-185, -6], [90, -51]],
    [[-80, 55], [-186, -1], [89, -52]],
    [[-95, 22], [-186, 9], [89, -52]],
    [[-110, -13], [-187, 22], [89, -52]],
    [[-125, -47], [-188, 36], [89, -53]],
    [[-137, -74], [-189, 51], [89, -53]],
    [[-138, -75], [-190, 63], [88, -54]],
];

// 第一拍在施术者肩后完成，第二拍扑到主目标。前摇和余势只影响图集播放。
const WINDUP: f32 = 0.40;
const EXIT: f32 = 0.636;
const TAKEOFF: f32 = 18.;
const CONTACT: usize = 37;

impl Cast<'_> {
    fn red_flight(&self, dt: f32) -> Flight {
        let u = self.tile;
        let trip = self.skill.contact() - self.skill.launch();
        let pull = ease((dt + trip + WINDUP) / WINDUP);
        let k = (1. + dt / trip).clamp(0., 1.);
        let after = dt.max(0.);
        let frame = if dt < -trip {
            TAKEOFF * (1. + (dt + trip) / WINDUP)
        } else if dt < 0. {
            TAKEOFF + (CONTACT as f32 - TAKEOFF) * k
        } else {
            CONTACT as f32 + (63. - CONTACT as f32) * after / EXIT
        };
        let flip = self.to.x < self.from.x;
        let s = if flip { -1. } else { 1. };
        let impact_width = 3.67 * u;

        // 屏幕坐标从胸口反推，喙尖在结算的同一帧啄到主目标身前。
        let [x, y] = MARKS[CONTACT][2];
        let strike =
            self.to - vec2(x as f32 * s, y as f32) * (impact_width / 384.) - Vec2::Y * (0.065 * u);
        let retreat = 0.50 + 0.80 * (1. - (self.to.x - self.from.x).abs() / u).max(0.);
        let launch = self.from + u * vec2(-s * retreat, -0.515);
        let recoil = vec2(s * (retreat + 0.19), 0.34) * u * (1. - pull);

        // 翼尖在第 9、28、48 帧抬到最高。胸口随下拍抬升，再让出举翼的空间。
        // 第二拍先探头，只稍抬胸便顺势扎下，掠过目标后再拍翼拔起。
        let lift = 0.46 * pulse(frame, 8., 19., 28.)
            + 0.081 * pulse(frame, 28., 33., 37.)
            + 0.114 * pulse(frame, 48., 56., 63.);
        let bow = (PI * k).sin().powi(2);
        let run = k * k * (0.89 + 0.11 * k) + 0.085 * bow;
        let height = lift + 0.102 * bow + 2.35 * k.powi(5) * (1. - k);
        let curve = vec2(run, ease(k)) * (strike - launch) - Vec2::Y * height * u;

        // 取上式在 k=1 的切线速度，过接触点时不重置。下落先受阻，随后掠地拔起。
        let tangent = vec2(2.11 * (strike.x - launch.x), 2.35 * u) / trip;
        let glide = tangent
            * vec2(
                0.19 * (1. - (-after / 0.19).exp()),
                after * (-after / 0.091).exp(),
            );
        let climb = ease((after - 0.16) / 0.33);
        let chest = launch + recoil + curve + glide - Vec2::Y * (0.117 * u * climb);
        let width = u
            * (1.66 + 1.21 * ease(frame / 11.) + 0.18 * ease(k / 0.44) - 0.67 * ease(after / 0.32))
            + (impact_width - u * 3.05) * ease((k - 0.67) / 0.33);
        Flight::new(chest, width, frame, flip)
    }

    pub(super) fn red_cliffs_anchor(&self, dt: f32, second: bool) -> Vec2 {
        let bird = self.red_flight(dt);
        let [wing, tail, _] = MARKS[bird.frame];
        if second {
            bird.at(tail)
        } else {
            // 上举时火星贴近翼根，随下拍扫向外侧飞羽。
            let depth = 0.74 - 0.26 * ease((12. - wing[1] as f32) / 105.);
            bird.chest.lerp(bird.at(wing), depth)
        }
    }

    pub(super) fn red_cliffs(&self, b: &mut Brush, ground: bool) {
        if !self.targets.iter().any(|h| h.landed) {
            return;
        }
        let dt = self.age - self.skill.contact();
        let u = self.tile;
        let aim = self.to + Vec2::Y * u * 0.31;
        if !ground {
            // 喙尖触地前吐出一股流焰。火头先落下，根部仍随飞行方向扫过。
            let strike = pulse(dt, -0.084, 0.009, 0.112);
            if strike > 0.004 {
                let bird = self.red_flight(dt);
                let beak = bird.at(MARKS[bird.frame][2]);
                let ember = beak.lerp(aim, ease((dt + 0.084) / 0.088));
                let bend = Vec2::Y * u * 0.067;
                b.mist(
                    beak.lerp(ember, 0.49) - bend,
                    (ember - beak) * 0.91,
                    0.33,
                    0xff4909,
                    strike * 0.99,
                );
                b.bloom(ember, u * 0.45, u * 0.29, 0xff9325, strike * 0.86);
                b.spark(ember, (ember - beak) * 0.48, u * 0.029, 0xffcd72, strike);
            }
            return;
        }
        if dt >= 0. {
            self.fire_cross(b, dt);
        }
        let a = ease((self.age - self.skill.launch() + WINDUP) / 0.10)
            * (1. - ease((dt - 0.402) / (EXIT - 0.402)));
        if a < 0.005 {
            return;
        }
        let bird = self.red_flight(dt);
        let tail = bird.at(MARKS[bird.frame][1]);
        b.bloom(bird.chest, u * 1.18, u * 0.71, 0xff2f0a, 0.35 * a);
        b.mist(
            tail.lerp(bird.chest, 0.29),
            (bird.chest - tail) * 0.64,
            0.42,
            0xff3b07,
            0.59 * a,
        );
        bird.draw(b, CHEST, a);
        let sign = if self.to.x < self.from.x { -1. } else { 1. };
        for i in 0..26 {
            let seed = noise(i + 7);
            let k = (dt - 0.057 * noise(i + 127)) / (0.19 + seed * 0.25);
            if !(0.0..1.0).contains(&k) {
                continue;
            }
            let v = vec2(sign * (2.96 * noise(i + 191) - 0.81), -0.36 - 1.7 * seed);
            let path = |t: f32| aim + u * (v * t + Vec2::Y * t * t * 1.22);
            b.spark(
                path(k),
                path(k) - path(k - 0.097),
                u * (0.009 + 0.014 * seed),
                0xff9d2a,
                pulse(k, 0., 0.076, 1.),
            );
        }
    }

    // 沿十字逐格引燃。靠近阵心先喷发，远端的流火晚半拍才落下。
    fn fire_cross(&self, b: &mut Brush, dt: f32) {
        let Some(g) = self.skill.general() else {
            return;
        };
        let u = self.tile;
        let foot = self.to + Vec2::Y * u * 0.36;
        let a = pulse(dt, 0., 0.074, 0.75);
        if a < 0.005 {
            return;
        }
        let spread = g.arrival(1.) - g.arrival(0.);
        b.bloom(foot, u * 1.42, u * 0.56, 0xfe350a, a * 0.59);
        for j in 0..4 {
            let dir = Vec2::from_angle(j as f32 * TAU / 4.);
            let reach = (dt / spread.max(0.01)).min(1.27);
            let span = dir * u * reach;
            b.mist(foot + span * 0.51, span, 0.26, 0xff3b08, a);
            for i in 0..8 {
                let t = (i as f32 + 0.38) / 6.;
                let local = dt - t * spread;
                let seed = i + j * 8;
                let alpha = pulse(local, 0., 0.078, 0.53 + 0.19 * noise(seed + 9));
                if alpha < 0.005 {
                    continue;
                }
                let phase = local * 21. + TAU * noise(seed);
                let h = u * (0.35 + 0.16 * phase.sin()) * (0.44 + alpha + 0.31 * noise(seed + 41));
                let base = foot + dir * u * t + dir.perp() * u * (0.23 * noise(seed + 52) - 0.115);
                let flow = dir * u * 0.22 + vec2(0.32 * phase.cos(), -1.) * h;
                fire_plume(b, base, flow, alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn red_phoenix_beats_above_and_below_the_chest_twice() {
        let cast = Cast {
            skill: Skill::strategy("art_zhou_yu").unwrap(),
            rank: 0,
            from: Vec2::ZERO,
            to: vec2(192., 0.),
            tile: 64.,
            age: 0.,
            targets: &[],
        };
        let trip = cast.skill.contact() - cast.skill.launch();
        for (dt, direction) in [
            (-trip - WINDUP * 0.5, -1.),
            (-trip, 1.),
            (-trip * 9. / 19., -1.),
            (0., 1.),
            (EXIT * 11. / 26., -1.),
        ] {
            let bird = cast.red_flight(dt);
            let wing = bird.at(MARKS[bird.frame][0]);
            assert!((wing.y - bird.chest.y) * direction > 0.65 * cast.tile);
        }
        let contact = cast.red_flight(0.);
        assert_eq!(contact.frame, CONTACT);
        assert!(contact.at(MARKS[CONTACT][2]).distance(cast.to) < 0.1 * cast.tile);
    }

    #[test]
    fn summon_momentum_phoenix_carries_through_impact() {
        for x in [-192., 192.] {
            let cast = Cast {
                skill: Skill::strategy("art_zhou_yu").unwrap(),
                rank: 0,
                from: Vec2::ZERO,
                to: vec2(x, 0.),
                tile: 64.,
                age: 0.,
                targets: &[],
            };
            let position = |dt| cast.red_flight(dt).chest;
            let incoming = position(0.) - position(-1. / 60.);
            let outgoing = position(1. / 60.) - position(0.);
            assert!(incoming.x * x > 0. && outgoing.x * x > 0.);
            assert!(outgoing.length() > incoming.length() * 0.55);
            assert!(incoming.normalize().dot(outgoing.normalize()) > 0.92);
        }
    }
}
