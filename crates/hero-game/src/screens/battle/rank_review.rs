//! 兵种校样用真实战役的兵模选择、战场绘制和弹道。只在本地冒烟入口调用。
use super::*;
use crate::performance::{Swing, Weapon, SHOT_RELEASE};
use hero_core::{campaign::CampaignState, geom::Dir};
use std::path::Path;

const LINES: [[&str; 4]; 21] = [
    [
        "short_infantry",
        "long_infantry",
        "chariot",
        "chariot_master",
    ],
    ["archer", "crossbow", "catapult", "catapult_master"],
    [
        "light_cavalry",
        "heavy_cavalry",
        "guard_cavalry",
        "guard_cavalry_master",
    ],
    ["band", "band_2", "band_3", "band_4"],
    ["sorcerer", "sorcerer_2", "sorcerer_3", "sorcerer_4"],
    ["supply", "supply_2", "supply_3", "supply_4"],
    ["martial", "martial_2", "martial_3", "martial_4"],
    ["beast", "beast_2", "beast_3", "beast_4"],
    ["tribe", "tribe_2", "tribe_3", "tribe_4"],
    ["bandit", "brigand", "outlaw", "outlaw_master"],
    [
        "light_cavalry",
        "heavy_cavalry",
        "guard_cavalry",
        "guard_cavalry_master",
    ],
    ["martial", "martial_2", "martial_3", "martial_4"],
    [
        "benevolent_guard",
        "benevolent_guard_elite",
        "benevolent_guard_banner",
        "benevolent_guard_banner_master",
    ],
    [
        "azure_dragon",
        "azure_dragon_elite",
        "azure_dragon_storm",
        "azure_dragon_storm_master",
    ],
    [
        "serpent_guard",
        "serpent_guard_elite",
        "serpent_guard_fury",
        "serpent_guard_fury_master",
    ],
    [
        "light_cavalry",
        "heavy_cavalry",
        "guard_cavalry",
        "guard_cavalry_master",
    ],
    [
        "light_cavalry",
        "heavy_cavalry",
        "guard_cavalry",
        "guard_cavalry_master",
    ],
    ["sorcerer", "sorcerer_2", "sorcerer_3", "sorcerer_4"],
    [
        "light_cavalry",
        "heavy_cavalry",
        "guard_cavalry",
        "guard_cavalry_master",
    ],
    [
        "light_cavalry",
        "heavy_cavalry",
        "guard_cavalry",
        "guard_cavalry_master",
    ],
    ["sorcerer", "sorcerer_2", "sorcerer_3", "sorcerer_4"],
];

pub(crate) async fn capture(ctx: &mut Ctx, out: &Path, mut raw: Option<&mut std::fs::File>) {
    let pack = ctx.pack.clone().unwrap();
    let state =
        BattleState::new(&pack, "c0_s0_b7_f0_f1", &CampaignState::new_game(&pack), 1).unwrap();
    let mut screen = BattleScreen::new(pack.clone(), state, false, ctx.gfx.size());
    screen.stage = Stage::Battle;
    if std::env::var_os("SHIN_DEV_ATTACKS").is_some() {
        return attacks(ctx, &mut screen, out, raw).await;
    }
    for (page, file) in [
        "投石车发射",
        "步弓骑升阶",
        "军乐术士输送升阶",
        "武道猛兽异族升阶",
        "游侠骑兵武道升阶",
        "三英升阶",
        "骑将军师升阶",
        "群英升阶",
    ]
    .iter()
    .enumerate()
    {
        let siege = page == 0;
        let tile = if siege { 70. } else { 59. };
        screen.map.tile = tile;
        screen.camera = Camera::new(Rect::new(0., 0., 640., 360.), vec2(640., 360.), tile);
        let mut sheets = vec![
            officers::ARMOR.to_owned(),
            officers::GUARDS.to_owned(),
            ranks::CLOAKS.to_owned(),
            ranks::BANNERS.to_owned(),
            insignia::ATLAS.to_owned(),
        ];
        let mut labels = Vec::new();
        for i in 0..screen.scene.views.len() {
            let (row, col) = (i / 4, i % 4);
            let v = &mut screen.scene.views[i];
            v.visible = row < if siege { 2 } else { 3 };
            if !v.visible {
                continue;
            }
            let class = if siege {
                ["catapult", "catapult_master"][row]
            } else {
                LINES[3 * (page - 1) + row][col]
            };
            let left = siege && row == 1;
            let side = if left { Side::Enemy } else { Side::Player };
            let u = &mut screen.state.units[i];
            u.commander = false;
            u.lord = false;
            u.name = pack.class(class).unwrap().name.clone();
            u.officer = if page == 5 {
                Some(["liu_bei", "guan_yu", "zhang_fei"][row].into())
            } else if page == 6 {
                Some(["zhao_yun", "lu_bu", "zhuge_liang"][row].into())
            } else if page == 7 {
                Some(["cao_cao", "ma_chao", "xun_yu"][row].into())
            } else if class.starts_with("catapult") {
                Some("liu_ye".into())
            } else if class.starts_with("chariot") {
                Some("fa_zheng".into())
            } else {
                None
            };
            u.equip.weapon = None;
            u.side = side;
            v.side = side;
            v.acted = false;
            v.alpha = 1.;
            v.class = class.into();
            v.facing = if left { Dir::Left } else { Dir::Right };
            let x = 80. + 160. * col as f32;
            let y = if siege {
                163. + row as f32 * 147.
            } else {
                107. + row as f32 * 106.
            };
            v.pos = vec2(x, y) / tile - vec2(0.5, 1.);
            v.pose = sprites::Pose::Idle;
            v.pose_time = 0.;
            v.special = None;
            v.casting = false;
            v.swing = None;
            v.offset = Vec2::ZERO;
            if siege && col > 0 {
                v.pose = sprites::Pose::Attack;
                v.pose_time = [
                    0.,
                    SHOT_RELEASE * 0.65,
                    SHOT_RELEASE + 0.006,
                    SHOT_RELEASE + 0.054,
                ][col];
                let d = if left { -Vec2::X } else { Vec2::X };
                v.swing = Some(Swing {
                    heavy: false,
                    weapon: Weapon::Stone,
                    target: v.pos + Vec2::splat(0.5) + d * 2.7,
                });
                v.offset = Weapon::Stone.step(d, v.pose_time);
            }
            if !siege {
                let label = if page >= 5 {
                    format!(
                        "{} · {}",
                        pack.speaker_name(u.officer.as_deref().unwrap()),
                        u.name
                    )
                } else {
                    u.name.clone()
                };
                labels.push((x, y + 5., label));
            }
            let art = screen.field_art(i, &ctx.models);
            if page >= 5 {
                let hero = art.officer.expect(class);
                assert_eq!(art.tier as usize, col + 1);
                assert_eq!(hero.field_sheet(art.tier) != hero.sheet(), col > 0);
                hero.preload_tier(art.tier, &mut sheets);
            } else {
                assert!(art.troop(), "{class}");
                sheets.push(troops::sheet(art.troop_sprite(), side).unwrap());
            }
        }
        sheets.sort_unstable();
        sheets.dedup();
        ctx.media.preload_textures(&sheets);
        while ctx.media.pending() != 0 {
            next_frame().await;
            ctx.media.pump();
        }
        for key in &sheets {
            assert!(ctx.media.texture(key).is_some(), "{key}");
        }
        for variant in 0..if siege { 1 } else { 3 } {
            if variant == 2 {
                for v in screen.scene.views.iter_mut().filter(|v| v.visible) {
                    v.pose = sprites::Pose::Attack;
                    v.pose_time = 0.275;
                    v.facing = Dir::Left;
                }
            }
            ctx.gfx.canvas.begin();
            clear_background(Color::from_hex(0x122b2f));
            let ink = Color::from_hex(0xffe9bc);
            let gold = Color::from_hex(0xeac278);
            let label = |text: &str, x: f32, y: f32, color: Color| {
                ctx.gfx.text_aligned(
                    text,
                    x - 78.,
                    y,
                    156.,
                    Align::Center,
                    TextStyle::small(color),
                );
            };
            let headings = if siege {
                ["待机", "蓄力", "离斗", "飞石"]
            } else {
                ["一阶", "二阶", "三阶", "四阶"]
            };
            for (j, name) in headings.iter().enumerate() {
                let x = 160. * j as f32;
                draw_rectangle(x + 4., 30., 152., 324., Color::from_hex(0x1f3b3e));
                draw_line(x + 6., 28., x + 154., 28., 0.8, gold);
                label(name, x + 80., 7., gold);
            }
            for (x, y, name) in &labels {
                label(name, *x, *y, ink);
            }
            if siege {
                for j in 0..4 {
                    let x = 80. + 160. * j as f32;
                    label("三阶  ·  发石车  →", x, 173., ink);
                    label("←  四阶  ·  神机营", x, 321., ink);
                }
            }
            screen.prepare_lights(ctx);
            screen.draw_formation(ctx, variant == 0);
            screen.draw_fx(ctx);
            ctx.gfx.canvas.present(BLACK);
            let suffix = ["", "-去背饰", "-镜像出手"][variant];
            get_screen_data().export_png(out.join(format!("{file}{suffix}.png")).to_str().unwrap());
            next_frame().await;
        }
        if siege {
            if let Some(file) = raw.as_mut() {
                record(ctx, &mut screen, file).await;
            }
        }
    }
}

async fn record(ctx: &mut Ctx, screen: &mut BattleScreen, file: &mut std::fs::File) {
    use std::io::Write;
    let tile = 98.;
    screen.map.tile = tile;
    screen.camera = Camera::new(Rect::new(0., 0., 640., 360.), vec2(640., 360.), tile);
    for (i, v) in screen.scene.views.iter_mut().enumerate() {
        v.visible = i == 0 || i == 4;
        v.swing = None;
        let x = if i == 0 { 130. } else { 510. };
        v.pos = vec2(x, 274.) / tile - vec2(0.5, 1.);
    }
    // 30 fps 输出，每帧推进 1/120 秒，两个方向各一次。
    for frame in 0..180 {
        let active = if frame < 90 { 0 } else { 4 };
        let t = ((frame % 90) as f32 - 12.) / 120.;
        let target = screen.scene.views[4 - active].pos + Vec2::splat(0.5);
        for i in [0, 4] {
            let v = &mut screen.scene.views[i];
            v.offset = Vec2::ZERO;
            v.swing = None;
            v.pose = sprites::Pose::Idle;
            if active == i && t >= 0. {
                let dir = (target - v.pos - Vec2::splat(0.5)).normalize_or_zero();
                v.swing = Some(Swing {
                    heavy: false,
                    weapon: Weapon::Stone,
                    target,
                });
                v.offset = Weapon::Stone.step(dir, t);
                v.pose = sprites::Pose::Attack;
                v.pose_time = t;
            } else if active != i && t >= crate::performance::CONTACT {
                v.pose = sprites::Pose::Hurt;
                v.pose_time = t - crate::performance::CONTACT;
            }
        }
        ctx.gfx.canvas.begin();
        clear_background(Color::from_hex(0x11292f));
        let gold = Color::from_hex(0xeac278);
        for y in [46., 298.] {
            draw_line(26., y, 614., y, 0.65, gold);
        }
        draw_rectangle(26., 47., 588., 250., Color::from_hex(0x1f3b3e));
        ctx.gfx.text_aligned(
            "发石车演武    ·    四倍慢放",
            0.,
            13.,
            640.,
            Align::Center,
            TextStyle::main(gold),
        );
        for (x, label) in [(130., "三阶   ·   发石车"), (510., "四阶   ·   神机营")] {
            ctx.gfx.text_aligned(
                label,
                x - 100.,
                312.,
                200.,
                Align::Center,
                TextStyle::main(gold),
            );
        }
        screen.prepare_lights(ctx);
        screen.draw_units(ctx);
        screen.draw_fx(ctx);
        ctx.gfx.canvas.present(BLACK);
        let im = get_screen_data();
        if frame == 0 {
            eprintln!("画幅 {}x{}", im.width, im.height);
        }
        file.write_all(&im.bytes).unwrap();
        next_frame().await;
    }
}

// Direct rehearsal of weapon, hit and facing combinations. No campaign input or save writes.
async fn attacks(
    ctx: &mut Ctx,
    screen: &mut BattleScreen,
    out: &Path,
    mut raw: Option<&mut std::fs::File>,
) {
    use crate::performance::{Reaction, CONTACT};
    use std::io::Write;
    let mut frame = 0;
    let selection = std::env::var("SHIN_DEV_ATTACKS").unwrap_or_default();
    for (j, (class, officer, label)) in [
        ("benevolent_guard", "liu_bei", "刘备   ·   直剑"),
        ("azure_dragon", "guan_yu", "关羽   ·   长刀"),
        ("serpent_guard", "zhang_fei", "张飞   ·   蛇矛"),
        ("long_infantry", "", "长兵   ·   突刺"),
        ("light_cavalry", "", "轻骑   ·   冲锋"),
        ("archer", "", "弓兵   ·   抛射"),
        ("crossbow", "", "弩兵   ·   直射"),
        ("catapult", "", "发石车   ·   投石"),
        ("beast", "", "猛兽兵   ·   鞭击"),
        ("martial", "", "武道家   ·   近击"),
        ("pass_warlord", "hua_xiong", "华雄   ·   裂关斩"),
    ]
    .into_iter()
    .enumerate()
    {
        let special = officer == "hua_xiong";
        if (selection == "hua" && !special)
            || (selection == "guan_zhang" && !matches!(officer, "guan_yu" | "zhang_fei"))
        {
            continue;
        }
        let w = Weapon::of(class, false);
        let left = j % 2 == 1;
        let axis = if left { -Vec2::X } else { Vec2::X };
        let tile = if special {
            81.
        } else if matches!(w, Weapon::Blade | Weapon::Glaive | Weapon::Stone) {
            88.
        } else {
            101.
        };
        let distance = if special {
            4.
        } else if w.projectile() {
            3.5
        } else {
            1.18
        };
        let centre = vec2(320., 183.) / tile;
        let from = centre - axis * distance * 0.5;
        let to = centre + axis * distance * 0.5;
        screen.map.tile = tile;
        screen.camera = Camera::new(Rect::new(0., 0., 640., 360.), vec2(640., 360.), tile);
        let mut sheets = vec![officers::ARMOR.into(), officers::GUARDS.into()];
        for i in 0..screen.scene.views.len() {
            let v = &mut screen.scene.views[i];
            v.visible = i < 2;
            if !v.visible {
                continue;
            }
            let u = &mut screen.state.units[i];
            u.commander = false;
            u.lord = false;
            u.name = String::new();
            u.officer = (i == 0 && !officer.is_empty()).then(|| officer.into());
            u.side = if i == 0 { Side::Player } else { Side::Enemy };
            u.equip.weapon = None;
            v.class = if i == 0 { class } else { "short_infantry" }.into();
            v.side = u.side;
            v.pos = if i == 0 { from } else { to } - Vec2::splat(0.5);
            v.facing = if left == (i == 0) {
                Dir::Left
            } else {
                Dir::Right
            };
            v.acted = false;
            v.alpha = 1.;
            v.special = None;
            v.casting = false;
            let art = screen.field_art(i, &ctx.models);
            if let Some(h) = art.officer {
                h.preload_tier(art.tier, &mut sheets);
            } else {
                sheets.push(troops::sheet(art.troop_sprite(), screen.scene.views[i].side).unwrap());
            }
        }
        ctx.media.preload_textures(&sheets);
        while ctx.media.pending() != 0 {
            next_frame().await;
            ctx.media.pump();
        }
        for key in sheets {
            assert!(ctx.media.texture(&key).is_some(), "{key}");
        }
        let impact = if special {
            cleave::arrival(distance)
        } else {
            CONTACT
        };
        let rate = if special { 60. } else { 120. };
        let (lead, sound) = w.lead();
        for (time, key) in [
            (if special { cleave::RELEASE } else { lead }, sound),
            (impact, w.bite()),
        ] {
            eprintln!("录音点 {} {key}", frame + 15 + (time * rate).round() as i32);
        }
        let mark = 15 + (impact * rate).round() as i32;
        for n in 0..if special { 120 } else { 110 } {
            let t = (n - 15) as f32 / rate;
            if raw.is_none() && ![mark - 6, mark + 4, mark + 16].contains(&n) {
                continue;
            }
            for i in 0..2 {
                let v = &mut screen.scene.views[i];
                v.pose = sprites::Pose::Idle;
                v.swing = None;
                v.reaction = None;
                v.offset = Vec2::ZERO;
                v.lift = 0.;
                v.pose_time = 0.;
                if i == 0 && (0.0..if special { cleave::LIFE } else { 0.68 }).contains(&t) {
                    v.pose = sprites::Pose::Attack;
                    v.pose_time = t;
                    if !special {
                        let swing = Swing {
                            heavy: false,
                            weapon: w,
                            target: to,
                        };
                        v.swing = Some(swing);
                        v.offset = swing.step(axis, t);
                        v.lift = swing.lift(t);
                    }
                }
                if i == 1 && (0.0..0.44).contains(&(t - impact)) {
                    let hit = Reaction {
                        direction: axis,
                        force: 0.78,
                        weapon: w,
                        special,
                    };
                    v.pose = sprites::Pose::Hurt;
                    v.pose_time = t - impact;
                    v.reaction = Some(hit);
                    (v.offset, v.lift) = hit.stagger(t - impact, false);
                }
            }
            screen.scene.cleave =
                (special && (0.0..cleave::LIFE).contains(&t)).then_some(cleave::CleaveFx {
                    caster: 0,
                    from,
                    end: to,
                    age: t,
                });
            ctx.gfx.canvas.begin();
            clear_background(Color::from_hex(0x0e191e));
            let gold = Color::from_hex(0xe8bf77);
            draw_rectangle(22., 46., 596., 264., Color::from_hex(0x183439));
            for y in [45., 310.] {
                draw_line(22., y, 618., y, 0.7, gold);
            }
            for i in -4..=4 {
                let x = 320. + i as f32 * tile;
                if (22.0..618.).contains(&x) {
                    draw_line(x, 47., x, 309., 0.5, Color::new(0.6, 0.82, 0.77, 0.11));
                }
            }
            ctx.gfx.text_aligned(
                label,
                0.,
                14.,
                640.,
                Align::Center,
                TextStyle::main(Color::from_hex(0xffe7b6)),
            );
            ctx.gfx.text_aligned(
                if special {
                    "专属战技    /    原速"
                } else {
                    "普通攻击    /    半速"
                },
                0.,
                326.,
                640.,
                Align::Center,
                TextStyle::small(gold),
            );
            if let Some(fx) = screen.scene.cleave {
                fx.draw(&screen.camera, tile, true, None, &ctx.gfx, 0);
            }
            screen.prepare_lights(ctx);
            screen.draw_formation(ctx, false);
            if let Some(fx) = screen.scene.cleave {
                let tip = screen.cast_tip(0, officers::Officer::Hua);
                fx.draw(&screen.camera, tile, false, tip, &ctx.gfx, 0);
            }
            screen.draw_fx(ctx);
            ctx.gfx.canvas.present(BLACK);
            let im = get_screen_data();
            if frame == 0 {
                eprintln!("画幅 {}x{}", im.width, im.height);
            }
            if let Some(file) = &mut raw {
                file.write_all(&im.bytes).unwrap();
            } else {
                im.export_png(out.join(format!("attack-{j}-{n}.png")).to_str().unwrap());
            }
            frame += 1;
            next_frame().await;
        }
    }
    eprintln!("兵器演武完成 {frame} 帧");
}
