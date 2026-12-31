//! 独立测试军帐的真实点击、取消、扣除、激发、跳过和返回，使用临时军团。
use super::*;
use crate::screens::camp::{equip::EquipScreen, tools::ToolsScreen};
use hero_core::{campaign::CampaignState, career::Line};
use std::io::Write;

async fn tick(app: &mut App, tap: Option<Vec2>) {
    app.ctx.input.scripted = tap.map(Some);
    assert!(app.tick_frame(1. / 30.));
    next_frame().await;
}
pub(super) async fn capture(
    app: &mut App,
    mut raw: Option<&mut std::fs::File>,
    shot: impl Fn(&str),
) {
    eprintln!(
        "转职粒子引擎 {}",
        if app.ctx.gfx.effekseer.is_some() {
            "Effekseer"
        } else {
            "兼容画笔"
        }
    );
    let p = app.ctx.pack.clone().unwrap();
    let mut c = CampaignState::new_game(&p);
    c.join(&p, "zhao_yun").unwrap();
    c.officer_mut("zhao_yun").unwrap().level = 30;
    c.add_item("tiger_bronze", 1);
    app.ctx.session = Some(Session::new(c));
    app.apply(Transition::push(ToolsScreen::new()));
    for _ in 0..16 {
        tick(app, None).await;
    }
    app.draw();
    shot("转职-道具");
    let item = Some(vec2(70., 54.));
    let zhao = Some(vec2(289., 129.));
    for tap in [item, zhao, Some(vec2(356., 199.))] {
        tick(app, tap).await;
    }
    assert_eq!(
        app.ctx
            .session
            .as_ref()
            .unwrap()
            .campaign
            .item_count("tiger_bronze"),
        1
    );
    tick(app, zhao).await;
    app.ctx.input.scripted = Some(None);
    assert!(app.tick_frame(1. / 30.));
    let c = &app.ctx.session.as_ref().unwrap().campaign;
    assert_eq!(c.item_count("tiger_bronze"), 0);
    assert_eq!(c.officer("zhao_yun").unwrap().class, "heavy_cavalry");
    shot("转职-赵云");
    next_frame().await;

    app.apply(Transition::replace(EquipScreen::training()));
    tick(app, Some(vec2(61., 144.))).await;
    app.draw();
    shot("转职-普通路线");
    // 展示张飞两项已成但反击还差一队的状态，实点路线必须被拦截。
    let mut trial_camp = CampaignState::new_game(&p);
    trial_camp.officer_mut("zhang_fei").unwrap().level = 30;
    let trial = Line::Zhang.trial(1).unwrap();
    for (index, task) in trial.tasks.iter().enumerate() {
        let amount = task.goal - i64::from(index == 0);
        trial_camp.flags.insert(task.key.into(), amount);
    }
    app.ctx.session = Some(Session::new(trial_camp));
    app.apply(Transition::replace(EquipScreen::training()));
    tick(app, Some(vec2(67., 116.))).await;
    for _ in 0..24 {
        tick(app, None).await;
    }
    app.draw();
    shot("转职-张飞-背水一战");
    tick(app, Some(vec2(270., 198.))).await;
    tick(app, Some(vec2(282., 199.))).await;
    let c = &app.ctx.session.as_ref().unwrap().campaign;
    assert_eq!(c.officer("zhang_fei").unwrap().class, "serpent_guard");
    for (index, line) in [Line::Liu, Line::Guan, Line::Zhang].into_iter().enumerate() {
        let id = line.officer();
        let mut c = CampaignState::new_game(&p);
        let start = [
            "benevolent_guard",
            "azure_dragon_elite",
            "serpent_guard_fury",
        ][index];
        c.set_class(&p, id, start).unwrap();
        c.officer_mut(id).unwrap().level = [30, 90, 120][index];
        let task = line.trial(index as u8 + 1).unwrap();
        for item in task.tasks {
            c.flags.insert(item.key.into(), item.goal);
        }
        let expected = c.courses(&p, id)[0].target.clone();
        app.ctx.session = Some(Session::new(c));
        app.apply(Transition::replace(EquipScreen::training()));
        app.ctx
            .media
            .preload_textures(&crate::screens::battle::ceremony::sheets(line));
        tick(app, Some(vec2(67., 60. + index as f32 * 28.))).await;
        for _ in 0..90 {
            tick(app, None).await;
            if app.ctx.media.pending() == 0 {
                break;
            }
        }
        // 取消不扣道具、不切兵种，不重复计算已获试炼。
        for tap in [vec2(270., 198.), vec2(358., 199.)] {
            tick(app, Some(tap)).await;
        }
        assert_eq!(
            app.ctx
                .session
                .as_ref()
                .unwrap()
                .campaign
                .officer(id)
                .unwrap()
                .class,
            start
        );
        app.ctx.toasts.update(3.);
        // 录制时按 Effekseer 的 60 帧时钟取样，点击与静帧验收沿用原来的时间点。
        let rate = if raw.is_some() { 2 } else { 1 };
        for frame in 0..156 * rate {
            let n = frame / rate;
            let tap = match (frame % rate, n) {
                (0, 9) => Some(vec2(270., 198.)),
                (0, 21) => Some(vec2(282., 199.)),
                (0, 131) => Some(vec2(300., 320.)),
                _ => None,
            };
            app.ctx.input.scripted = tap.map(Some);
            assert!(app.tick_frame(1. / (30 * rate) as f32));
            if frame % rate == 0
                && [
                    2, 15, 27, 39, 51, 62, 68, 73, 79, 91, 107, 122, 135, 145, 154,
                ]
                .contains(&n)
            {
                shot(&format!("转职-{}-{n:02}", p.speaker_name(id)));
            }
            if let Some(file) = raw.as_mut() {
                let image = get_screen_data();
                if frame == 0 {
                    eprintln!("转职录制 {}x{}", image.width, image.height);
                }
                // 与 export_png 一致，录制文件从顶行开始。
                let mut bytes = image.bytes;
                let row = image.width as usize * 4;
                let (top, bottom) = bytes.split_at_mut((image.height as usize / 2) * row);
                for (a, b) in top.chunks_exact_mut(row).zip(bottom.rchunks_exact_mut(row)) {
                    a.swap_with_slice(b);
                }
                file.write_all(&bytes).unwrap();
            }
            next_frame().await;
        }
        let c = &app.ctx.session.as_ref().unwrap().campaign;
        assert_eq!(c.officer(id).unwrap().class, expected);
        tick(app, None).await;
        if index == 2 {
            let target = app.ctx.session.as_ref().unwrap().campaign.courses(&p, id)[0]
                .target
                .clone();
            for pos in [
                vec2(270., 198.),
                vec2(282., 199.),
                vec2(320., 180.),
                vec2(320., 180.),
            ] {
                tick(app, Some(pos)).await;
            }
            for _ in 0..21 {
                tick(app, None).await;
            }
            let c = &app.ctx.session.as_ref().unwrap().campaign;
            assert_eq!(c.officer(id).unwrap().class, target);
            app.draw();
            shot("转职-跳过与切换");
        }
    }
    eprintln!("转职道具、三英试炼与演出验收通过");
}
