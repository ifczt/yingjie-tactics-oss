//! 武将动作、光效和命中共用一条时间轴。仅回放已结算的事件，不进行二次判定。
use super::*;
use crate::performance::magic::General;

pub(super) fn step_general(
    g: &General,
    beat: &mut Beat,
    dt: f32,
    scene: &mut Scene,
    cues: &mut Vec<Cue>,
) -> bool {
    let BeatKind::Strategy {
        target,
        skill: Some(skill),
        caster,
        caption,
        tactic,
        hits,
        mp,
        ..
    } = &mut beat.kind
    else {
        unreachable!()
    };
    beat.t += dt;
    let t = beat.t;
    let c = *caster;
    let pos = scene.views[c].tile();
    let centre = tile_pos(*target);
    let effective = |h: &StrategyHit| {
        h.success
            && (h.damage > 0
                || h.healed > 0
                || h.morale != 0
                || h.status.is_some()
                || g.id == "remount"
                || matches!(
                    tactic,
                    hero_core::data::Tactic::Ward
                        | hero_core::data::Tactic::Breach
                        | hero_core::data::Tactic::Inspire
                ))
    };
    let at = |v: &UnitView| g.arrival(v.pos.distance(centre));
    let axis = (centre - tile_pos(pos)).normalize_or_zero();
    if !beat.started {
        beat.started = true;
        hits.sort_by(|a, b| at(&scene.views[a.unit]).total_cmp(&at(&scene.views[b.unit])));
        let aim = if pos == *target {
            hits.first()
                .map(|h| scene.views[h.unit].tile())
                .unwrap_or(*target)
        } else {
            *target
        };
        let actor = &mut scene.views[c];
        actor.mp = (actor.mp - *mp).max(0);
        actor.pose = Pose::Attack;
        actor.special = Some(*skill);
        actor.facing = Dir::towards(pos, aim);
        scene.caption = Some(Caption {
            text: if hits.is_empty() {
                format!("{caption}　落空")
            } else {
                caption.clone()
            },
            age: 0.,
            life: g.life,
        });
        scene.techniques.push(TechniqueFx {
            caster: c,
            skill: *skill,
            from: tile_pos(pos) + Vec2::splat(0.5),
            to: centre + Vec2::splat(0.5),
            age: t,
            recipients: hits.iter().map(|h| (h.unit, effective(h))).collect(),
        });
        cues.push(Cue::Center(
            pos.offset((target.x - pos.x) / 2, (target.y - pos.y) / 2),
        ));
        cues.push(Cue::Sfx(g.sounds[0]));
    }
    let actor = &mut scene.views[c];
    actor.pose_time = t;
    actor.pose_frame = if t < g.wind {
        4
    } else if t < g.recover {
        5
    } else {
        6
    };
    actor.offset = axis * g.stride(t);
    if skill.is_sundering() {
        // 蹄离地后再前掠，落地与命中同拍。出手格和收势格保持原握点。
        let leap = ((t - g.release) / (g.impact - g.release)).clamp(0., 1.);
        actor.lift = 0.39 * leap * (1. - leap);
    }
    if beat.stage == 0 && t >= g.sound_start() {
        beat.stage = 1;
        cues.push(Cue::Sfx(g.sounds[1]));
    }
    // 同一波击中的多名敌人共用一次重音和停顿，跨帧快进也逐个结算。
    while let Some(h) = hits.get(beat.mark) {
        let d = h.unit;
        let age = t - at(&scene.views[d]);
        if age < 0. {
            break;
        }
        beat.mark += 1;
        if !h.success {
            scene.float(d, "失败", FloatKind::Miss);
            continue;
        }
        // 首位命中者可能排在落空目标之后，也可能只有军令收益。
        let first = effective(h) && !hits[..beat.mark - 1].iter().any(effective);
        if first {
            cues.push(Cue::Sfx(g.sounds[2]));
        }
        if h.healed > 0 {
            scene.float(d, format!("+{}", h.healed), FloatKind::Heal);
            drain(&mut beat.drains, scene, d, h.healed as f32);
        }
        if h.morale != 0 {
            scene.views[d].morale = (scene.views[d].morale + h.morale).clamp(0, 100);
        }
        if h.damage > 0 {
            let dp = scene.views[d].tile();
            let dir = if (skill.is_sundering() || g.id == hero_core::battle::PEERLESS_DANCE)
                && dp != *target
            {
                dir_vec(*target, dp)
            } else {
                dir_vec(pos, dp)
            };
            if beat.drains.is_empty() {
                scene.shake_dir = dir;
                scene.hold = scene.hold.max((0.068 - age).max(0.));
            }
            scene.damage_float(d, h.damage);
            drain(&mut beat.drains, scene, d, -(h.damage as f32));
            let room = scene.clearance(d, dir);
            let v = &mut scene.views[d];
            v.facing = Dir::towards(dp, pos);
            v.pose = Pose::Hurt;
            v.pose_time = 0.;
            v.clearance = room;
            v.reaction = Some(Reaction {
                direction: dir,
                force: if beat.drains.len() == 1 { 0.96 } else { 0.73 },
                weapon: g.weapon(),
                special: true,
            });
            if v.hp <= h.damage as f32 {
                v.knocked = Some(dir);
            }
        }
        if h.morale != 0 {
            scene.float(d, text::morale_text(h.morale), FloatKind::Morale);
        }
        use hero_core::data::Tactic;
        if scene.views[d].hp > h.damage as f32 {
            match tactic {
                Tactic::Ward => scene.float(d, "防御+15%", FloatKind::Info),
                Tactic::Breach => scene.float(d, "防御-15%", FloatKind::Info),
                Tactic::Inspire => scene.float(d, "攻击+15%", FloatKind::Info),
                _ => {}
            }
        }
    }
    let mut fall = false;
    for dr in &beat.drains {
        let v = &mut scene.views[dr.unit];
        let age = t - at(v);
        v.hp = dr.from + (dr.to - dr.from) * (age / DRAIN_SECONDS).clamp(0., 1.);
        if let Some(r) = v.reaction {
            fall |= v.knocked.is_some() && age >= 0.24 && v.pose_time < 0.24;
            v.pose_time = age;
            (v.offset, v.lift) = r.stagger(age, v.knocked.is_some());
            v.offset *= v.clearance;
        }
    }
    if fall {
        cues.push(Cue::Sfx("armor_fall"));
    }
    if beat.stage == 1 && t >= g.recover {
        beat.stage = 2;
        cues.push(Cue::Sfx(g.sounds[3]));
    }
    if t < g.life {
        return false;
    }
    let actor = &mut scene.views[c];
    actor.pose = Pose::Idle;
    actor.pose_time = 0.;
    actor.special = None;
    actor.offset = Vec2::ZERO;
    actor.lift = 0.;
    scene.techniques.retain(|e| e.caster != c);
    for dr in &beat.drains {
        let v = &mut scene.views[dr.unit];
        v.hp = dr.to;
        if v.knocked.is_none() {
            v.pose = Pose::Idle;
            v.pose_time = 0.;
            v.reaction = None;
            v.offset = Vec2::ZERO;
            v.lift = 0.;
        }
    }
    true
}
