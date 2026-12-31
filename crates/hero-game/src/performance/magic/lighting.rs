//! 同一个移动光源供地形与人物采样，屏幕坐标随相机移动。
//! 不使用系统时间或战斗随机数，暂停和变速时光源与施法动作同步。
use super::*;
use macroquad::prelude::*;

pub(crate) use crate::performance::lighting::Lamp;

impl Skill {
    pub(crate) fn lamp(
        self,
        from: Vec2,
        to: Vec2,
        tile: f32,
        age: f32,
        landed: bool,
    ) -> Option<Lamp> {
        if age <= 0. || age >= self.life() {
            return None;
        }
        let release = self.launch();
        let impact = self.contact();
        let dt = age - impact;
        let charge = pulse(age, 0., release * 0.86, release + 0.16);
        let flight = if release < impact {
            ease((age - release) / (impact - release))
        } else {
            ease((dt + 0.11) / 0.11)
        };
        let arrive = if landed {
            pulse(dt, -0.09, 0.028, 0.61)
        } else {
            0.
        };
        let kind = match self {
            Self::Spell(s) => Some(s.form),
            _ => None,
        };
        let fire = matches!(kind, Some(Form::Flame | Form::Dragon | Form::Blast))
            || matches!(kind,Some(Form::Officer(i)) if timing::ARTS[i].0==Art::Flare);
        let rock = matches!(kind, Some(Form::Rock | Form::Quake));
        let airborne = (flight * PI).sin();
        let flicker = if fire {
            0.88 + 0.08 * (dt * 39.).sin() + 0.04 * (dt * 78.).cos()
        } else {
            1.
        };
        let cast = 0.47 * charge + if landed && !rock { 0.57 * airborne } else { 0. };
        let power = (cast + arrive * flicker * if rock { 0.43 } else { 1. }).min(1.);
        if power < 0.006 {
            return None;
        }
        let pos = if self.is_rising_dragon() || self.is_hellfire() || self.is_disguise() {
            if landed && age >= release {
                to
            } else {
                from
            }
        } else if self.is_rockfall() {
            if arrive > 0. {
                to - Vec2::Y * tile * 0.52
            } else {
                from
            }
        } else if landed {
            from.lerp(to, flight)
        } else {
            from
        };
        let pos = pos + Vec2::Y * tile * (0.24 * arrive - 0.35 * airborne - 0.14 * charge);
        Some(Lamp {
            pos,
            height: tile * (0.5 + 0.35 * airborne + 0.14 * charge - 0.24 * arrive),
            radius: tile * (1.64 + 1.32 * arrive + airborne * 0.6),
            power,
            rgb: if fire {
                0xff741a
            } else if rock {
                0xf3914b
            } else {
                self.palette().1
            },
        })
    }
}
impl Lamp {
    pub fn ground(self, b: &mut Brush) {
        let p = self.ground_point();
        b.bloom(
            p,
            self.radius * 1.4,
            self.radius * 1.08,
            self.rgb,
            self.power * 0.42,
        );
        b.bloom(
            p,
            self.radius * 0.78,
            self.radius * 0.3,
            self.rgb,
            self.power * 0.38,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn light_follows_release_and_does_not_illuminate_missed_targets() {
        let start = vec2(50., 60.);
        let end = vec2(300., 60.);
        let at_chest = |lamp: Lamp, centre: Vec2| lamp.exposure(centre + Vec2::Y * 20., 20.);
        for key in ["scorch", "rockfall", "great_whirlpool", "rally_army"] {
            let skill = Skill::strategy(key).unwrap();
            let sample = |time, hit| skill.lamp(start, end, 40., time, hit);
            let prep = sample(skill.launch() * 0.8, true).unwrap();
            assert!(at_chest(prep, start) > 0.1 && at_chest(prep, end) == 0.);
            let hit = sample(skill.contact() + 0.04, true).unwrap();
            assert!(at_chest(hit, end) > 0.2 && at_chest(hit, start) == 0.);
            assert!(
                sample(skill.contact() + 0.04, false).is_none_or(|lamp| at_chest(lamp, end) == 0.)
            );
            assert!(sample(skill.life(), true).is_none());
        }
    }
}
