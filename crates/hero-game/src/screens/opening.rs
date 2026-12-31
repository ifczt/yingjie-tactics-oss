//! Story films for the opening and both ending timelines. The shipped film and caption tracks are data.
//! Evaluate camera and layer tracks on a 1920x1080 stage, in seconds. Particle,
//! light, colour grading and blur passes in the shipping renderer are not included.
use crate::app::{Ctx, Screen, Transition};
use crate::assets::AssetState;
use crate::gfx::{fill_rect, Align, TextStyle};
use macroquad::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Film {
    shot: Vec<Shot>,
}
#[derive(Deserialize)]
struct Shot {
    only: Option<String>,
    start: f32,
    length: f32,
    #[serde(default)]
    camera: Vec<Key>,
    #[serde(default)]
    layer: Vec<Layer>,
    #[serde(default)]
    caption: Vec<Caption>,
}
#[derive(Deserialize)]
struct Caption {
    lines: Option<[usize; 2]>,
    only: Option<String>,
    at: f32,
    to: f32,
    key: String,
}
#[derive(Deserialize)]
struct Layer {
    only: Option<String>,
    image: String,
    z: f32,
    at: [f32; 2],
    scale: Option<f32>,
    width: Option<f32>,
    height: Option<f32>,
    #[serde(default)]
    anchor: [f32; 2],
    #[serde(default)]
    flip: bool,
    parallax: Option<f32>,
    #[serde(default)]
    keys: Vec<Key>,
}
#[derive(Deserialize, Default)]
struct Key {
    t: f32,
    x: Option<f32>,
    y: Option<f32>,
    orbit_x: Option<f32>,
    zoom: Option<f32>,
    dx: Option<f32>,
    dy: Option<f32>,
    scale: Option<f32>,
    opacity: Option<f32>,
    exposure: Option<f32>,
    ease: Option<String>,
}

fn sample(keys: &[Key], time: f32, initial: f32, value: impl Fn(&Key) -> Option<f32>) -> f32 {
    let (mut last, mut t) = (initial, 0.);
    for k in keys {
        if let Some(v) = value(k) {
            if time < k.t {
                let mut w = ((time - t) / (k.t - t).max(0.001)).clamp(0., 1.);
                if k.ease.as_deref() != Some("linear") {
                    w = w * w * (3. - 2. * w)
                }
                return last + (v - last) * w;
            }
            last = v;
            t = k.t;
        }
    }
    last
}

pub struct Opening {
    film: Film,
    ending: Option<String>,
    music: String,
    captions: BTreeMap<String, Vec<String>>,
    index: usize,
    t: f32,
    playing: bool,
}

fn load_film(
    ctx: &Ctx,
    path: &str,
    variant: &str,
    ending: Option<String>,
    music: &str,
) -> Result<Opening, String> {
    let cap_path = if ending.is_some() {
        "text/ending_captions.toml"
    } else {
        "text/opening_captions.toml"
    };
    let text = |path| {
        crate::platform::memfs::read_text(&ctx.data_root.path(path)).map_err(|e| e.to_string())
    };
    let mut film: Film = toml::from_str(&text(path)?).map_err(|e| e.to_string())?;
    let include = |v: &Option<String>| v.as_deref().is_none_or(|key| key == variant);
    film.shot.retain(|s| include(&s.only));
    for s in &mut film.shot {
        s.layer.retain(|l| include(&l.only));
        s.caption.retain(|c| include(&c.only));
    }

    if film.shot.is_empty() {
        return Err("演出没有分镜".into());
    }
    for shot in &mut film.shot {
        shot.layer.sort_by(|a, b| a.z.total_cmp(&b.z));
        if shot.layer.iter().any(|l| {
            l.image.split('/').any(|s| {
                s.is_empty()
                    || !s
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            })
        }) {
            return Err("图层名称有误".into());
        }
    }
    let captions = toml::from_str(&text(cap_path)?).map_err(|e| e.to_string())?;
    Ok(Opening {
        film,
        ending,
        music: music.into(),
        captions,
        index: 0,
        t: 0.,
        playing: false,
    })
}
pub fn ending(ctx: &Ctx, id: &str, title: &str) -> Box<dyn Screen> {
    let (path, v, music) = match id {
        "orig_ending_0" => ("ending/remaster_victory.toml", "reunion", "ending"),
        "orig_ending_1" | "orig_ending_2" => {
            ("ending/remaster_victory.toml", "remembrance", "ending")
        }
        "orig_ending_3" => ("ending/remaster_baidi.toml", "", "ending_baidi"),
        "orig_game_over" => return Box::new(super::gameover::GameOverScreen::new()),
        _ => return Box::new(super::credits::CreditsScreen::ending(title.into())),
    };
    match load_film(ctx, path, v, Some(title.into()), music) {
        Ok(film) => Box::new(film),
        Err(e) => Box::new(super::error::ErrorScreen::recoverable(
            "无法载入终章",
            vec![e],
        )),
    }
}
pub fn play(ctx: &mut Ctx) -> Transition {
    match load_film(ctx, "opening/remaster.toml", "", None, "opening_theme") {
        Ok(screen) => Transition::push(screen),
        Err(e) => {
            eprintln!("Opening: {e}");
            ctx.toast("无法读取片头数据。");
            Transition::None
        }
    }
}

impl Screen for Opening {
    fn name(&self) -> &'static str {
        "opening"
    }
    fn update(&mut self, ctx: &mut Ctx) -> Transition {
        let shots = &self.film.shot;
        let shot = &shots[self.index];
        if ctx.input.confirm()
            || ctx.input.cancel()
            || ctx.input.pressed()
            || self.t >= shot.start + shot.length && self.index + 1 == shots.len()
        {
            for s in &shots[self.index..shots.len().min(self.index + 2)] {
                for l in &s.layer {
                    ctx.media.release_picture(&l.image);
                }
            }
            return if let Some(title) = self.ending.take() {
                Transition::Flow(crate::flow::Flow::Ending { title })
            } else {
                Transition::Pop
            };
        }
        if !self.playing {
            ctx.media
                .preload_textures(&shot.layer.iter().map(|l| &l.image).collect::<Vec<_>>());
            if shot
                .layer
                .iter()
                .any(|l| ctx.media.texture_state(&l.image) == AssetState::Loading)
            {
                return Transition::None;
            }
            ctx.audio.play_bgm(&self.music);
            self.playing = true;
        }
        self.t += ctx.dt;
        if let Some(next) = shots.get(self.index + 1) {
            if self.t + 2.0 >= next.start {
                for l in &next.layer {
                    ctx.media.texture_state(&l.image);
                }
            }
            if self.t >= next.start {
                for l in &shot.layer {
                    if !next.layer.iter().any(|n| n.image == l.image) {
                        ctx.media.release_picture(&l.image);
                    }
                }
                self.index += 1;
            }
        }
        Transition::None
    }
    fn draw(&self, ctx: &Ctx) {
        let shot = &self.film.shot[self.index];
        let t = self.t - shot.start;
        let screen = ctx.gfx.size();
        let cam = &shot.camera;
        let centre = vec2(sample(cam, t, 960., |k| k.x), sample(cam, t, 540., |k| k.y));
        let zoom = sample(cam, t, 1., |k| k.zoom) * screen.x / 1920.;
        let orbit = sample(cam, t, 0., |k| k.orbit_x);
        for l in &shot.layer {
            let Some(tex) = ctx.media.texture(&l.image) else {
                continue;
            };
            let mut p = Vec2::from(l.at);
            let track = &l.keys;
            p.x += sample(track, t, 0., |k| k.dx) + orbit * (1. - l.parallax.unwrap_or(1.));
            p.y += sample(track, t, 0., |k| k.dy);
            let scale = l
                .scale
                .or_else(|| l.width.map(|w| w / tex.width()))
                .or_else(|| l.height.map(|h| h / tex.height()))
                .unwrap_or(1.);
            let size =
                vec2(tex.width(), tex.height()) * scale * sample(track, t, 1., |k| k.scale) * zoom;
            let pos = screen * 0.5 + (p - centre) * zoom - Vec2::from(l.anchor) * size;
            let gain = sample(track, t, 1., |k| k.exposure).clamp(0., 1.);
            let tint = Color::new(
                gain,
                gain,
                gain,
                sample(track, t, 1., |k| k.opacity).clamp(0., 1.),
            );
            draw_texture_ex(
                &tex,
                pos.x,
                pos.y,
                tint,
                DrawTextureParams {
                    source: l
                        .image
                        .ends_with("/title_logo")
                        .then(|| Rect::new(0., 0., tex.width(), tex.height() * 0.756)),
                    dest_size: Some(if l.image.ends_with("/title_logo") {
                        vec2(size.x, size.y * 0.756)
                    } else {
                        size
                    }),
                    flip_x: l.flip,
                    ..Default::default()
                },
            );
        }
        for c in &shot.caption {
            if t < c.at || t >= c.to {
                continue;
            }
            if let Some(lines) = self.captions.get(&c.key) {
                let [start, count] = c.lines.unwrap_or([0, lines.len()]);
                let Some(lines) = lines.get(start..start.saturating_add(count)) else {
                    continue;
                };
                let parts = lines
                    .iter()
                    .flat_map(|line| {
                        ctx.gfx.wrap(
                            &line.replace(['{', '}', '[', ']'], ""),
                            crate::gfx::FontId::Main,
                            1,
                            screen.x - 42.,
                        )
                    })
                    .collect::<Vec<_>>();
                let lines = &parts;
                let y = screen.y - 22. - lines.len() as f32 * 17.;
                fill_rect(
                    Rect::new(0., y - 4., screen.x, screen.y - y),
                    BLACK.with_alpha(0.48),
                );
                for (i, line) in lines.iter().enumerate() {
                    ctx.gfx.text_aligned(
                        &line.replace(['{', '}', '[', ']'], ""),
                        0.,
                        y + i as f32 * 17.,
                        screen.x,
                        Align::Center,
                        TextStyle::main(WHITE).shadow(BLACK),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg_attr(not(feature = "local-campaign"), ignore = "需要本地中文战役数据")]
    #[test]
    fn film_tracks_resolve_images_and_chinese_captions() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (file, kind) in [
            ("opening/remaster", "opening"),
            ("ending/remaster_victory", "ending"),
            ("ending/remaster_baidi", "ending"),
        ] {
            let data =
                std::fs::read_to_string(root.join(format!("中文剧本/core/{file}.toml"))).unwrap();
            let film: Film = toml::from_str(&data).unwrap();
            let text = std::fs::read_to_string(
                root.join(format!("中文剧本/base/text/{kind}_captions.toml")),
            )
            .unwrap();
            let lines: BTreeMap<String, Vec<String>> = toml::from_str(&text).unwrap();
            assert!(!film.shot.is_empty());
            for shot in film.shot {
                for caption in shot.caption {
                    assert!(
                        lines.get(&caption.key).is_some_and(|v| !v.is_empty()),
                        "{}",
                        caption.key
                    );
                }
                for layer in shot.layer {
                    let path = root.join("资源/core/gfx").join(&layer.image);
                    assert!(
                        path.with_extension("webp").is_file()
                            || path.with_extension("png").is_file(),
                        "{}",
                        layer.image
                    );
                }
            }
        }
    }
}
