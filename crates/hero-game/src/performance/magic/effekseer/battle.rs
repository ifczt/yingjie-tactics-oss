//! Shared emitters, fitted to the actual reach, aim, rank and clock of each cast.
use super::*;

macro_rules! track {
    ($name:ident) => {
        include_bytes!(concat!("cast_", stringify!($name), ".bin"))
    };
}

// The three original projects are selected before entering this table.
pub(super) fn track(skill: Skill) -> &'static [u8] {
    use Form::*;
    match skill {
        Skill::Sweep => track!(sweep),
        Skill::Spear => track!(spear),
        Skill::Heal => track!(bloom),
        Skill::Rally => track!(phoenix),
        Skill::Spell(s) => match s.form {
            Flame if s.power == 1 => track!(conflagration),
            Flame => track!(inferno),
            Dragon if s.wide => track!(rising_dragon),
            Dragon => track!(dragon),
            Blast => track!(blast),
            Wave if s.power == 1 => track!(torrent),
            Wave => track!(tsunami),
            Whirlpool => track!(whirlpool),
            Rock if s.power == 1 => track!(rockfall),
            Rock => track!(landslide),
            Quake => track!(mud),
            Restore => match s.power {
                1 => track!(restore),
                2 => track!(bloom),
                3 => track!(granary),
                4 => track!(rebirth),
                5 => track!(ward),
                _ => track!(cleanse),
            },
            Rally if s.power == 2 => track!(banner),
            Rally => track!(muster),
            Fear if s.power == 1 => track!(curse),
            Fear if s.power == 2 => track!(chain),
            Fear => track!(fear),
            Delusion if s.power == 1 => track!(curse),
            Delusion if s.power == 3 => track!(disguise),
            Delusion => track!(illusion),
            Officer(i) => match timing::ARTS[i].0 {
                Art::Banner => track!(banner),
                Art::Bless => track!(bloom),
                Art::Boulder => track!(landslide),
                Art::Chain => track!(chain),
                Art::Curse => track!(curse),
                Art::Dragon => track!(serpent),
                Art::Flare => match skill.general().map(|g| g.id) {
                    Some("art_orig_p150") => track!(campfire),
                    Some("art_zhou_yu") => track!(red_cliffs),
                    _ => track!(blast),
                },
                Art::Orbit => track!(orbit),
                Art::Slash => track!(slash),
                Art::Stampede => track!(stampede),
                Art::Thrust => track!(thrust),
                Art::Twin => track!(twin),
                Art::Volley => track!(volley),
                Art::Ward => track!(ward),
            },
            Flank => track!(flank),
            Roar => track!(roar),
            Command => track!(command),
            Pincer => track!(pincer),
            LetterArrow => track!(letter),
            TwinArrows => track!(twin_arrow),
            Remount => track!(remount),
            WhiteHorse => track!(riders),
            Granary => track!(granary),
            Peerless | Sundering => unreachable!("individually timed project"),
        },
    }
}

fn release_time(skill: Skill) -> f32 {
    match skill {
        Skill::Spell(_) => skill.launch(),
        Skill::Heal | Skill::Rally => 0.18,
        Skill::Sweep | Skill::Spear => skill.weapon_wind(),
    }
}

pub(super) fn frame(c: &Cast, impact: f32) -> i32 {
    let contact = c.skill.contact();
    let release = release_time(c.skill);
    // Retiming stops at impact. Gravity and dissipation always run at 60 Hz.
    let dt = c.age - impact;
    let phase = if dt >= 0. {
        dt * 60.
    } else if dt >= release - contact {
        dt * 18. / (contact - release)
    } else {
        -18. + (dt + contact - release) * 18. / release
    };
    phase.floor() as i32
}

fn path(c: &Cast, start: Vec2, sprite: &Sprite, k: f32) -> Vec2 {
    let second = sprite.layer == 5;
    if let Skill::Spell(s) = c.skill {
        if let Form::Officer(i) = s.form {
            let count = Cast::field_count(i);
            let j = if second {
                count - 1
            } else if count == 2 {
                0
            } else {
                (sprite.seed * count as f32) as usize % count
            };
            return c.field_path(start, i, j, k);
        }
        let arc = |v: f32| (v * PI).sin() * c.tile;
        let side = if second { 1. } else { -1. };
        match s.form {
            Form::Roar => {
                return start.lerp(c.to, k)
                    + Vec2::from_angle(sprite.seed * TAU) * c.tile * 0.52 * k
            }
            Form::Command => {
                let v = ease(k * 2.7);
                return start.lerp(c.to - Vec2::Y * c.tile * 1.54, v) - Vec2::Y * arc(v) * 0.37;
            }
            Form::Flank => return c.flank(start, k, side),
            Form::LetterArrow => return start.lerp(c.to, k) - Vec2::Y * arc(k) * 0.66,
            Form::TwinArrows => {
                let v = if second {
                    ((k - 0.26) / 0.74).max(0.)
                } else {
                    k
                };
                return start.lerp(c.to, v)
                    + c.dir().perp() * arc(v) * if second { 0.23 } else { -0.39 };
            }
            Form::WhiteHorse => return start.lerp(c.to, ease(k)) - Vec2::Y * arc(ease(k)) * 0.22,
            Form::Pincer => return c.to + c.dir() * c.tile * side * (0.87 - ease(k) * 1.12),
            Form::Granary | Form::Remount => {
                let v = ease(k);
                return start.lerp(c.to, v) - Vec2::Y * (0.48 * v * c.tile + 0.74 * arc(v));
            }
            Form::Dragon => return c.swoop(if second { (k - 0.19).max(0.) } else { k }),
            _ => {}
        }
    }
    let target = Target {
        id: 7,
        landed: true,
        pos: c.to,
    };
    let h = if c.skill.friendly() {
        let n = c.targets.len();
        c.targets
            .get(((sprite.seed * n as f32) as usize).min(n.saturating_sub(1)))
            .filter(|h| h.landed)
            .or_else(|| c.targets.iter().find(|h| h.landed))
            .unwrap_or(&target)
    } else {
        &target
    };
    c.link_point(start, h, k)
}

pub(super) fn sprites(b: &mut Brush, c: &Cast, ground: bool, trail: Option<Trail>) {
    let skill = c.skill;
    let source = track(skill);
    let n = c.targets.iter().filter(|h| h.landed).count();
    // Physical sweeps receive their first recipient at contact, not on release.
    let melee = matches!(skill, Skill::Sweep | Skill::Spear);
    let pending = c.targets.is_empty() && melee && c.age < skill.contact();
    let fade = ease((skill.life() - c.age) / 0.14)
        * if n == 0 && !pending {
            ease((skill.contact() - c.age) / 0.16)
        } else {
            1.
        };
    if fade <= 0. {
        return;
    }
    let pal = skill.palette();
    let sign = if c.to.x < c.from.x { -1. } else { 1. };
    let scale = vec2(sign, 1.) * (c.tile / 4096.);
    let (size, phase) = match skill {
        Skill::Spell(Spell {
            form: Form::Officer(i),
            ..
        }) => (0.87 + 0.25 * noise(i as u32 * 73), noise(i as u32 * 139)),
        Skill::Spell(s) => (
            0.85 + 0.046 * s.power as f32 + if s.wide { 0.21 } else { 0. },
            s.power as f32 * 0.17,
        ),
        _ => (1., 0.5),
    };
    let size = size + c.rank.min(4) as f32 * 0.037;
    let at = frame(c, skill.contact());
    if melee && !ground {
        steel::technique(b, c, trail, None);
    }
    let hand = trail.map_or(c.from - Vec2::Y * c.tile * 0.2, |t| t.at(1.));
    let start = trail.map_or(c.from + (c.dir() * 0.2 - Vec2::Y * 0.23) * c.tile, |t| t.1);
    // 掠过的火星留在出生时的翼尖或脊线上，之后只沿导出速度飞散。
    let red_cliffs = skill.general().is_some_and(|g| g.id == "art_zhou_yu");
    let moving = skill.is_rising_dragon() || skill == Skill::Rally || red_cliffs;
    for p in baked_frame(source, 36 + at).chunks_exact(20) {
        let layer = p[0] / 16;
        if layer >= 6
            || matches!(layer, 0 | 2) != ground
            || melee && matches!(layer, 1 | 4 | 5)
            || n == 0 && !matches!(layer, 2 | 3)
        {
            continue;
        }
        let mut s = Sprite::decode(p, scale * if layer < 2 { size } else { 1. });
        if skill == Skill::Spear && layer == 0 {
            s.rotate(c.dir() * sign);
        }
        let anchor = match layer {
            4 | 5 if moving => {
                let born = at as f32 - s.age * 60.;
                let seconds = if born < 0. {
                    born * (skill.contact() - release_time(skill)) / 18.
                } else {
                    born / 60.
                };
                if skill == Skill::Rally {
                    c.phoenix_anchor(seconds, layer == 5)
                } else if red_cliffs {
                    c.red_cliffs_anchor(seconds, layer == 5)
                } else {
                    c.dragon_anchor(seconds, layer == 5)
                }
            }
            0 | 1 => c.centre(),
            2 => c.from,
            3 => hand,
            _ => path(
                c,
                start,
                &s,
                (1. + (at as f32 - s.age * 60.) / 18.).clamp(0., 1.),
            ),
        };
        if layer < 2 && matches!(s.brush, 5 | 6 | 10) {
            s.rotate(Vec2::from_angle((phase - 0.5) * 0.76 * sign));
        }
        s.palette(pal);
        // 图集自带随速度卷起的焰尾。减弱离开轨迹的旧火团，保留飞散的火星。
        s.opacity = fade
            * if layer >= 4 && (moving || skill.is_flying_dragon()) {
                match s.brush {
                    1 | 8 if skill.is_flying_dragon() => 0.046,
                    12 | 13 if skill.is_flying_dragon() || red_cliffs => 0.075,
                    1 => 0.18,
                    _ => 0.48,
                }
            } else {
                1.
            };
        s.draw(b, anchor);
    }
    for h in c.targets.iter().filter(|h| h.landed) {
        let distance = c.to.distance(h.pos) / c.tile;
        let impact = match skill.general() {
            Some(g) => g.arrival(distance),
            None if skill == Skill::Sweep => skill.contact() + wave_delay(distance),
            _ => skill.contact(),
        };
        let at = frame(c, impact);
        let radius = if n > 1 { 0.84 } else { 1. };
        for p in baked_frame(source, 36 + at).chunks_exact(20) {
            if p[0] / 16 != if ground { 6 } else { 7 } {
                continue;
            }
            let mut s = Sprite::decode(p, scale * radius);
            if skill == Skill::Spear && !ground {
                s.rotate(c.dir() * sign);
            }
            // Thin the secondary spray deterministically. Never omit a body, ring or shadow.
            if n > 3
                && matches!(s.brush, 2 | 3 | 11..=15)
                && (s.seed + noise(h.id)).fract() > 3. / n as f32
            {
                continue;
            }
            let born = at - (s.age * 60.).round() as i32;
            let mut anchor = h.pos;
            if skill.is_rockfall() && !ground && born < 0 {
                anchor = c.rock_position(h, (1. + born as f32 / 18.).clamp(0., 1.));
            }
            if s.brush == 2 && s.offset.y > 0.4 * c.tile {
                let fall = (s.offset.y / c.tile - 0.4) * 2.8;
                if fall >= 1. {
                    continue;
                }
                s.offset.y = (0.4 - 0.08 * (fall * PI).sin()) * c.tile;
                s.opacity *= 1. - ease(fall);
            }
            s.seed = (s.seed + phase + noise(h.id)).fract();
            s.palette(pal);
            s.opacity *= fade;
            s.draw(b, anchor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(c: &Cast) -> u64 {
        let mut b = Brush::new(None);
        for ground in [true, false] {
            if let Some(effect) = Effect::select(c.skill) {
                effect.sprites(&mut b, c, ground, None);
            } else {
                sprites(&mut b, c, ground, None);
            }
            b.flush();
        }
        b.signature
    }

    #[test]
    fn fire_rework_samples_independent_tracks_and_suppresses_missed_hits() {
        let mut tracks = std::collections::HashSet::new();
        for id in [
            "fire_dragon",
            "great_fire_dragon",
            "hellfire",
            "disguise",
            "rally_army",
            "art_zhou_yu",
            "art_orig_p150",
        ] {
            let skill = Skill::strategy(id).unwrap();
            assert!(tracks.insert(track(skill)), "共用了其他招式的粒子 {id}");
            let to = vec2(233., 179.);
            let hit = [Target {
                pos: to,
                id: 1,
                landed: true,
            }];
            let miss = [Target {
                landed: false,
                ..hit[0]
            }];
            let mut cast = Cast {
                skill,
                rank: 0,
                tile: 64.,
                age: skill.contact() + 0.094,
                from: if skill == Skill::Rally {
                    to
                } else {
                    vec2(103., 179.)
                },
                to,
                targets: &hit,
            };
            assert_ne!(sample(&cast), 0, "{id}");
            cast.targets = &miss;
            assert_eq!(sample(&cast), 0, "{id}");
        }
    }

    #[cfg(feature = "local-campaign")]
    #[test]
    fn effekseer_full_catalogue_has_hits_and_no_ghost_impacts() {
        let catalogue = include_str!("../../../../../../中文剧本/base/rules/strategies.toml");
        let spells = catalogue
            .lines()
            .filter_map(|s| s.strip_prefix("id = \"")?.strip_suffix('"'))
            .map(|id| (id, Skill::strategy(id).unwrap_or_else(|| panic!("{id}"))));
        let mut count = 0;
        for (id, skill) in spells.chain([("blade_sweep", Skill::Sweep)]) {
            let to = vec2(220., 160.);
            let target = Target {
                pos: to,
                id: 7,
                landed: true,
            };
            let hit = [target];
            let miss = [Target {
                landed: false,
                ..target
            }];
            let mut cast = Cast {
                rank: 1,
                skill,
                from: to - Vec2::X * 120.,
                to,
                tile: 60.,
                age: skill.contact() + 0.12,
                targets: &hit,
            };
            let impact = sample(&cast);
            assert_ne!(impact, 0, "{id}");
            assert_eq!(impact, sample(&cast), "{id}");
            cast.targets = &miss;
            assert_eq!(sample(&cast), 0, "{id}");
            cast.targets = &hit;
            cast.age = skill.life();
            assert_eq!(sample(&cast), 0, "{id}");
            cast.age = skill.contact() - 0.08;
            assert_ne!(sample(&cast), 0, "{id} flight");
            if matches!(skill, Skill::Spear | Skill::Sweep) {
                cast.targets = &[];
                assert_ne!(sample(&cast), 0, "{id} before receiving the first hit");
            }
            if Effect::select(skill).is_none() {
                let data = track(skill);
                assert_eq!(u16::from_le_bytes([data[0], data[1]]), 85);
                assert!(frame(&cast, skill.contact()).is_negative());
                cast.age = skill.contact();
                assert_eq!(frame(&cast, skill.contact()), 0);
            }
            count += 1;
        }
        assert!(count >= 245);
    }

    #[test]
    fn effekseer_rockfall_falls_vertically_for_each_landed_recipient() {
        let targets = [
            Target {
                pos: vec2(140., 200.),
                id: 4,
                landed: true,
            },
            Target {
                pos: vec2(300., 120.),
                id: 6,
                landed: true,
            },
        ];
        for id in ["rockfall", "great_rockfall"] {
            let skill = Skill::strategy(id).unwrap();
            let mut c = Cast {
                skill,
                age: skill.contact() - 0.11,
                tile: 64.,
                rank: 0,
                from: vec2(0., 128.),
                to: targets[0].pos,
                targets: &targets,
            };
            for h in &targets {
                let [start, mid, end] = [0., 0.5, 1.].map(|k| c.rock_position(h, k));
                assert!([start, mid, end]
                    .iter()
                    .all(|p| p.x == h.pos.x && p.y < h.pos.y));
                assert!(mid.y > start.y && end.y - mid.y > mid.y - start.y);
                assert!((0.5..0.8).contains(&((h.pos.y - end.y) / c.tile)));
            }
            assert_ne!(sample(&c), 0);
            let centres = targets.map(|h| c.rock_position(&h, 0.73));
            c.from = vec2(530., 275.);
            c.to = targets[1].pos;
            assert_eq!(centres, targets.map(|h| c.rock_position(&h, 0.73)));
            let source = track(skill);
            for f in 0..36 {
                assert!(baked_frame(source, f)
                    .chunks_exact(20)
                    .all(|p| p[0] / 16 >= 6 && p[0] % 16 != 2));
            }
            assert!(baked_frame(source, 36)
                .chunks_exact(20)
                .any(|p| p[0] % 16 == 2));
        }
    }
}
