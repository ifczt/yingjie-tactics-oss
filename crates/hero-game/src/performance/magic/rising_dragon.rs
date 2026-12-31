//! 盘龙在战场单位的前后分层绘制。发射器沿离线火焰的同一条螺旋取样。
//! 见 dev/effekseer/dragon_raster.cpp 的 Dragon::path 和 Dragon::frame。
use super::*;

fn ascent_phase(dt: f32) -> f32 {
    ((dt + 0.245) / 1.04).clamp(0., 1.)
}

fn turns(dt: f32) -> f32 {
    let t = (ascent_phase(dt) / 0.81).min(1.);
    2.108 * (1. - (1. - t).powf(1.38))
}

// 飞龙在第 35 帧合颚，之前的两次摆动要在出手时就能看清。
const FLIGHT_LEAD: f32 = 0.565;
const FLIGHT_HIT: f32 = 35. / 63.;

impl Cast<'_> {
    fn coil(&self, q: f32, dt: f32) -> (Vec2, f32) {
        let sign = if self.to.x < self.from.x { -1. } else { 1. };
        let t = ascent_phase(dt);
        let e = ease(q / 0.215);
        let a = q * TAU;
        let z = -a.cos() * e;
        let radius = (0.30 + 0.70 * e) * (1.148 - 0.121 * q + 0.048 * (10. * t - 4. * q).sin());
        let x = radius * a.sin() + 0.239 * ease((q - 1.67) / 0.4);
        let bank = 0.128 * a.sin() * e * (4. * t - 2. * q).cos();
        let y =
            0.39 - 0.737 * q - 0.09 * e + 0.256 * z + bank - 0.051 * e * (12. * q - 6.7 * t).sin();
        (self.to + self.tile * vec2(sign * x, y), z)
    }

    pub(super) fn dragon_anchor(&self, dt: f32, spine: bool) -> Vec2 {
        let q = (turns(dt) - if spine { 0.23 } else { 0. }).max(0.);
        self.coil(q, dt).0
    }

    pub(super) fn rising_dragon(&self, b: &mut Brush, ground: bool) {
        let u = self.tile;
        let dt = self.age - self.skill.contact();
        let flip = self.to.x < self.from.x;
        let sign = if flip { -1. } else { 1. };
        let feet = self.to + Vec2::Y * u * 0.39;
        if ground {
            // 破土前，火星先走完地面一圈，短焰向中心收紧。
            let open = pulse(dt, -0.41, -0.227, 0.183);
            if open > 0.0 {
                let r = u * (0.71 + 0.25 * ease((dt + 0.41) / 0.22));
                b.bloom(feet, r * 1.4, r * 0.63, 0xff3207, open * 0.66);
                b.ring(feet, r, 0.4, FLAME, open, dt * 4.);
                for i in 0..39 {
                    let k = i as f32 / 39.;
                    let a = TAU * k + sign * dt * 6.3;
                    let pos = Vec2::from_angle(a) * vec2(1., 0.4) * r;
                    let rise = u * (0.045 + 0.144 * noise(i + 99));
                    let flow = Vec2::Y * rise + pos.perp() * (sign * 0.074);
                    b.mist(feet + pos - flow * 0.42, -flow, 0.47, 0xff6309, open);
                }
            }
            for h in self.targets.iter().filter(|h| h.landed) {
                let onset = pulse(dt, -0.074, 0.05, 0.38);
                b.bloom(
                    h.pos + Vec2::Y * 0.35 * u,
                    u * 0.77,
                    u * 0.28,
                    0xff4e0c,
                    onset * 0.77,
                );
            }
        }
        let phase = ascent_phase(dt);
        let alpha = ease(phase / 0.078) * (1. - ease((phase - 0.832) / 0.168));
        if alpha <= 0.002 {
            return;
        }
        if ground {
            b.bloom(
                self.dragon_anchor(dt, false),
                0.77 * u,
                0.58 * u,
                0xff4705,
                alpha * 0.55,
            );
        }
        let pixel = u / 94.;
        b.beast(
            self.to - Vec2::Y * 72. * pixel,
            vec2(416., 320.) * pixel,
            phase,
            0.,
            flip,
            alpha,
        );
    }

    // 先在扇尖蓄势抬首，再加速下扑。Effekseer 以原释放时刻为零取样。
    pub(super) fn swoop(&self, k: f32) -> Vec2 {
        let trip = self.skill.contact() - self.skill.launch();
        self.flight_head((k - 1.) * trip)
    }

    fn flight_head(&self, dt: f32) -> Vec2 {
        let d = self.dir();
        let sign = if self.to.x < self.from.x { -1. } else { 1. };
        let u = self.tile;
        let k = (1. + dt / FLIGHT_LEAD).clamp(0., 1.);
        let start = self.from + d * (0.43 * u);
        let end = self.to - d * (0.315 * u);
        let arch = vec2(sign * d.y.abs() * 0.94, d.x.abs().max(0.16));
        let reach = k * (0.64 + 0.36 * k * k);
        let recoil = 0.074 * (TAU * k).sin() * (1. - k);
        // 首部只随水平方向的推进轻轻起伏。主要的横波由关节向尾梢传递。
        let cycle = k * FLIGHT_HIT * 3.38 + 0.23 * ease((k * FLIGHT_HIT - 0.32) / 0.26);
        let nod = (TAU * (cycle - 0.24)).cos() * 0.113 * pulse(k, 0., 0.41, 1.);
        let lift = 0.16 + 0.10 * k + 0.84 * (PI * k).sin() + nod;
        let p = start.lerp(end, reach) + (d * recoil - arch * lift) * u;
        // 命中后保持切线速度，龙首掠过盾面。最后一段脊背稍后才追到落点。
        let after = dt.max(0.);
        let forward = (end - start) * (1.72 / FLIGHT_LEAD);
        p + forward * (0.072 * (1. - (-after / 0.072).exp()))
            + arch
                * u
                * (((PI * 0.84 - 0.1) / FLIGHT_LEAD) * after * (-after / 0.081).exp()
                    - 0.15 * ease(after / 0.28))
    }

    pub(super) fn flying_dragon(&self, b: &mut Brush, ground: bool) {
        let dt = self.age - self.skill.contact();
        let u = self.tile;
        if ground {
            let h = pulse(dt, -0.12, 0.072, 0.48);
            let foot = self.to + Vec2::Y * u * 0.38;
            b.bloom(foot, 1.05 * u, 0.45 * u, 0xff3c0a, 0.63 * h);
            b.ring(
                foot,
                u * (0.25 + 0.64 * ease((dt + 0.10) / 0.37)),
                0.40,
                FLAME,
                h,
                dt * 4.,
            );
            return;
        }
        let phase = ((1. + dt / FLIGHT_LEAD) * FLIGHT_HIT).clamp(0., 1.);
        let fade = ease(phase / 0.154) * (1. - ease((phase - 0.717) / 0.283));
        if fade <= 0.003 {
            return;
        }
        let flip = self.to.x < self.from.x;
        let sign = if flip { -1. } else { 1. };
        let dir = self.dir();
        // 旋转只随战场方向改变。首、身、尾按各自的时间差在图集中拐弯。
        let yaw = sign * dir.y.atan2(dir.x.abs());
        let scale = (self.from.distance(self.to) / u * 0.168 + 0.5).clamp(0.69, 1.0)
            * (0.58 + 0.42 * ease(phase / 0.31));
        let pixel = u * scale / 104.;
        let head = self.flight_head(dt);
        let center = head - Vec2::from_angle(yaw).rotate(vec2(sign * 60., 0.)) * pixel;
        b.bloom(head, u * 0.44, u * 0.31, 0xff6204, fade * 0.64);
        b.beast(center, vec2(448., 352.) * pixel, phase, yaw, flip, fade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fire_rework_dragon_emerges_at_feet_and_circles_on_both_sides() {
        let cast = |x| Cast {
            skill: Skill::strategy("great_fire_dragon").unwrap(),
            rank: 0,
            from: vec2(x, 0.),
            to: Vec2::ZERO,
            tile: 64.,
            age: 0.,
            targets: &[],
        };
        let (left, right) = (cast(-130.), cast(130.));
        assert_eq!(left.dragon_anchor(-0.245, false), Vec2::Y * 64. * 0.39);
        for q in [0.14, 0.37, 0.56, 0.97, 1.26] {
            let (p, z) = left.coil(q, 0.28);
            let (r, d) = right.coil(q, 0.28);
            assert_eq!(p, vec2(-r.x, r.y));
            assert_eq!(z, d);
        }
        let (back, z) = left.coil(0.17, 0.31);
        let (_, front) = left.coil(0.50, 0.31);
        let (high, far) = left.coil(2.08, 0.59);
        assert!(z < 0. && front > 0. && far < 0.);
        assert!(high.y + left.tile < back.y);
        assert!(turns(0.31) > 1. && turns(0.59) > 2.);
    }

    #[test]
    fn summon_momentum_dragon_carries_through_impact() {
        for x in [-192., 192.] {
            let cast = Cast {
                skill: Skill::strategy("fire_dragon").unwrap(),
                rank: 0,
                from: Vec2::ZERO,
                to: vec2(x, 0.),
                tile: 64.,
                age: 0.,
                targets: &[],
            };
            let position = |dt| cast.flight_head(dt);
            let incoming = position(0.) - position(-1. / 60.);
            let outgoing = position(1. / 60.) - position(0.);
            assert!(incoming.x * x > 0. && outgoing.x * x > 0.);
            assert!(outgoing.length() > incoming.length() * 0.55);
            assert!(incoming.normalize().dot(outgoing.normalize()) > 0.92);
        }
    }
}
