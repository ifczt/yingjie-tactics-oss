//! Application core: the shared [`Ctx`], the [`Screen`] trait and the screen stack.
//!
//! # Writing a screen
//!
//! A screen is a struct implementing [`Screen`]. Every frame the app calls
//! [`Screen::update`] on the **top** screen only, then [`Screen::draw`] on the visible screens
//! (the top screen, plus the screens below it while the top ones are overlays). `update` returns
//! a [`Transition`]:
//!
//! * [`Transition::Push`] a screen on top (e.g. settings from the title screen),
//!   [`Transition::Pop`] back, [`Transition::Replace`] the top screen;
//! * [`Transition::Flow`] to move through the game flow ([`crate::flow::Flow`]: title, new game,
//!   next campaign node, ...), which replaces the whole stack;
//! * [`Transition::Quit`] (native only);
//! * [`Transition::QuickSave`] / [`Transition::QuickLoad`], what the F5 / F9 keys do
//!   ([`crate::quicksave`]), for menus that offer them.
//!
//! Stack changes fade to black and back ([`FADE_SECONDS`] each way) unless the screen being
//! pushed or popped is an overlay ([`Screen::is_overlay`]), which appears instantly on top of
//! the screen below it. [`Screen::on_enter`] runs when a screen becomes the top screen: after it
//! was pushed ([`Enter::Fresh`]) or when the screen above it was popped ([`Enter::Resumed`]) —
//! the place to (re)start music or refresh data.
//!
//! Screens draw in virtual canvas coordinates — the canvas size is the pack's presentation
//! profile, read from [`crate::gfx::Gfx::size`] (see [`crate::gfx`]) — and read input from
//! [`Ctx::input`]. Widgets from [`crate::ui`] take `&mut Ctx` in their `update` (they play UI
//! sounds) and `&Ctx` in `draw`.

use crate::assets::Media;
use crate::audio::{sfx, Audio};
use crate::flow::{Flow, Session};
use crate::gfx::{fill_rect, Gfx, TextStyle};
use crate::input::Input;
use crate::platform::storage::KeyValueStore;
use crate::platform::{DataRoot, LaunchOptions};
use crate::quicksave::{self, ResumePoint};
use crate::settings::Settings;
use crate::ui::theme;
use crate::ui::toast::Toasts;
use hero_core::pack::Pack;
use macroquad::prelude::*;
use std::rc::Rc;

/// Duration of each half of a screen transition fade.
pub const FADE_SECONDS: f32 = 0.18;
/// Longest frame time fed to the game (avoids huge jumps after a stall).
pub const MAX_FRAME_TIME: f32 = 0.1;

/// The new art's battle-map pictures (D27) in this launch's converted original-mode pack.
///
/// The game converts the original mode at every launch (`PackOptions::remake_maps`) and draws the
/// new maps only while the "그림" setting asks for the new art, so choosing 새 그림 mid-launch
/// leaves them for the next launch — unless the conversion could not draw them at all, which a
/// restart would not fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RemakeMaps {
    /// Every map picture is there (or there is no original-mode pack to speak of).
    #[default]
    Ready,
    /// The conversion left them out: the setting asked for the original art when it ran, so the
    /// next launch, with 새 그림, draws them.
    NotDrawn,
    /// The conversion ran with the pictures asked for and could not draw them (or there was no
    /// readable map to draw): the "maps" report says why, and a restart does not change it.
    Failed,
}

/// Everything screens share. Created once at startup.
pub struct Ctx {
    pub gfx: Gfx,
    pub input: Input,
    pub audio: Audio,
    pub media: Media,
    pub(crate) models: crate::models::Models,
    pub settings: Settings,
    fullscreen_applied: bool,
    pub storage: Box<dyn KeyValueStore>,
    pub toasts: Toasts,
    /// The loaded data pack (`None` before loading finishes and in the UI gallery).
    pub pack: Option<Rc<Pack>>,
    /// The campaign being played (`None` on the title screen).
    pub session: Option<Session>,
    pub options: LaunchOptions,
    pub data_root: DataRoot,
    /// Seconds since the previous frame (clamped to [`MAX_FRAME_TIME`]).
    pub dt: f32,
    /// The original mode's songs being rendered (added to the mounted pack as they finish).
    #[cfg(not(target_arch = "wasm32"))]
    pub music: Option<crate::original::MusicRender>,
    /// Seconds since startup.
    pub time: f64,
    pub frame: u64,
    /// The new art's battle maps in this launch's converted original-mode pack (D27): whether
    /// choosing 새 그림 mid-launch has to wait for a restart, or the pictures are missing for good.
    pub remake_maps: RemakeMaps,
}

impl Ctx {
    /// Build the context: platform storage, settings, canvas, media and audio.
    pub fn new(options: LaunchOptions) -> Ctx {
        let data_root = DataRoot::resolve(&options);
        let storage = crate::platform::storage::open_default();
        let (settings, warning) = Settings::load(storage.as_ref());
        if let Some(w) = warning {
            macroquad::logging::warn!("{}", w);
        }
        Ctx {
            gfx: Gfx::new(),
            input: Input::new(),
            audio: Audio::new(&settings),
            models: crate::models::Models::load(&data_root),
            media: Media::for_settings(data_root.clone(), &settings),
            settings,
            fullscreen_applied: false,
            storage,
            toasts: Toasts::default(),
            pack: None,
            session: None,
            options,
            data_root,
            dt: 0.0,
            #[cfg(not(target_arch = "wasm32"))]
            music: None,
            time: 0.0,
            frame: 0,
            remake_maps: RemakeMaps::Ready,
        }
    }

    /// Play a UI sound effect by key (see [`crate::audio::sfx`]).
    pub fn sfx(&mut self, key: &str) {
        self.audio.sfx(&self.media, key);
    }

    /// Show a short message at the top of the screen.
    pub fn toast(&mut self, text: impl Into<String>) {
        self.toasts.push(text);
    }

    /// Id of the loaded pack.
    pub fn pack_id(&self) -> Option<&str> {
        self.pack.as_deref().map(|p| p.manifest.id.as_str())
    }

    fn apply_display_mode(&mut self) {
        if self.settings.fullscreen == self.fullscreen_applied
            || !crate::platform::can_toggle_fullscreen()
        {
            return;
        }
        self.fullscreen_applied = self.settings.fullscreen;
        set_fullscreen(self.fullscreen_applied);
        // Miniquad otherwise retains the full desktop dimensions when restoring the window.
        #[cfg(windows)]
        if !self.fullscreen_applied {
            let (w, h) = crate::platform::windowed_size();
            macroquad::miniquad::window::set_window_size(w as u32, h as u32);
        }
    }

    /// Apply the current settings (volumes, fullscreen) and persist them. Storage failures are
    /// reported with a toast.
    pub fn commit_settings(&mut self) {
        self.audio.apply_settings(&self.settings);
        self.apply_display_mode();
        if let Err(e) = self.settings.save(self.storage.as_mut()) {
            macroquad::logging::error!("cannot save settings: {}", e);
            self.toast(format!("无法保存设置，{e}"));
        }
    }
}

/// How a screen became the top screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enter {
    /// Just pushed (or installed by a flow change).
    Fresh,
    /// The screen above it was popped.
    Resumed,
}

/// What the app should do after a screen's update.
pub enum Transition {
    None,
    Push(Box<dyn Screen>),
    Pop,
    Replace(Box<dyn Screen>),
    Flow(Flow),
    /// Close the game (ignored on the web).
    Quit,
    /// Write the quick save slot now (the F5 key), without any transition.
    QuickSave,
    /// Load the quick save slot (the F9 key): replaces the whole stack like [`Transition::Flow`].
    QuickLoad,
}

impl Transition {
    pub fn push(screen: impl Screen + 'static) -> Transition {
        Transition::Push(Box::new(screen))
    }

    pub fn replace(screen: impl Screen + 'static) -> Transition {
        Transition::Replace(Box::new(screen))
    }
}

/// A full screen or overlay. See the module docs.
pub trait Screen {
    #[cfg(not(target_arch = "wasm32"))]
    fn smoke_action(&mut self, _ctx: &mut Ctx) -> bool {
        false
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn smoke_pose(&self) -> Option<&'static str> {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn smoke_enemy_turn(&self) -> Option<u32> {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn smoke_cast(&self) -> Option<&'static str> {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn smoke_forge(&self) -> Option<usize> {
        None
    }
    /// Short name for logs.
    fn name(&self) -> &'static str;

    /// The screen became the top screen.
    fn on_enter(&mut self, _ctx: &mut Ctx, _how: Enter) {}

    /// Handle input and advance animations. Called once per frame while on top.
    fn update(&mut self, ctx: &mut Ctx) -> Transition;

    /// Draw in virtual coordinates.
    fn draw(&self, ctx: &Ctx);

    /// Overlays are pushed/popped without a fade and the screen below keeps being drawn.
    fn is_overlay(&self) -> bool {
        false
    }

    /// A camp screen: with the pack's camp frame it is laid out in the frame's view as if that
    /// were the whole canvas, and the frame is drawn around it (`screens::camp::frame`).
    fn in_camp_frame(&self) -> bool {
        false
    }

    /// Where this screen is, for a quick save ([`crate::quicksave`]). Called on **every** screen
    /// of the stack, bottom to top; the default reports nothing, which is right for every screen
    /// whose state is fully in the session's campaign (camp, menus, settings). A screen with
    /// state of its own that the campaign lacks (a scene half-way, a battle) reports it, or
    /// [`ResumePoint::Unavailable`] when it cannot be saved at this instant.
    fn resume_point(&self, _ctx: &Ctx) -> Option<ResumePoint> {
        None
    }
}

/// The loaded pack's camp frame's view, where camp screens are laid out
/// ([`Screen::in_camp_frame`]).
fn camp_view(ctx: &Ctx) -> Option<Rect> {
    let frame = ctx
        .pack
        .as_deref()?
        .manifest
        .presentation
        .camp_frame
        .as_ref()?;
    Some(crate::screens::camp::frame::area(frame.view))
}

/// Run `f` with the canvas and the input in the camp frame's view when `framed` and the pack has
/// a camp frame (see [`Screen::in_camp_frame`]): layout, drawing and hit tests of a camp screen
/// then all see the view as the whole canvas. Drawing needs the canvas begun again afterwards.
fn in_camp_view<R>(ctx: &mut Ctx, framed: bool, f: impl FnOnce(&mut Ctx) -> R) -> R {
    let view = camp_view(ctx).filter(|_| framed);
    let canvas = ctx.gfx.canvas.full_size();
    if let Some(v) = view {
        ctx.gfx.canvas.set_view(Some(v));
        ctx.input.enter_view(v);
    }
    let result = f(ctx);
    if let Some(v) = view {
        ctx.input.leave_view(v, canvas);
        ctx.gfx.canvas.set_view(None);
    }
    result
}

/// [`Screen::on_enter`] in the camp frame's view for a camp screen.
fn enter_screen(ctx: &mut Ctx, screen: &mut dyn Screen, how: Enter) {
    let framed = screen.in_camp_frame();
    in_camp_view(ctx, framed, |ctx| screen.on_enter(ctx, how));
}

enum Fade {
    Idle,
    Out { t: f32, pending: Transition },
    In { t: f32 },
}

/// The screen stack and main loop body.
pub struct App {
    ctx: Ctx,
    stack: Vec<Box<dyn Screen>>,
    fade: Fade,
    quit: bool,
    presented: bool,
    show_fps: bool,
}

impl App {
    pub fn new(mut ctx: Ctx, mut first: Box<dyn Screen>) -> App {
        ctx.apply_display_mode();
        enter_screen(&mut ctx, first.as_mut(), Enter::Fresh);
        App {
            ctx,
            stack: vec![first],
            fade: Fade::In { t: 0.0 },
            quit: false,
            presented: false,
            show_fps: false,
        }
    }

    /// Run one frame: input, update, draw. Returns `false` when the game should exit.
    pub fn frame(&mut self) -> bool {
        self.tick_frame(get_frame_time().clamp(0.0, MAX_FRAME_TIME))
    }

    fn tick_frame(&mut self, dt: f32) -> bool {
        let ctx = &mut self.ctx;
        ctx.dt = dt;
        ctx.time += f64::from(dt);
        ctx.frame += 1;
        ctx.gfx.canvas.update();
        ctx.input.update(dt, &ctx.gfx.canvas);
        ctx.media.pump();
        // A view-only setting (D25 X2): follows the settings screen at once (a rebuilt media
        // store starts with it, `Media::for_settings`).
        ctx.media
            .set_public_portraits(ctx.settings.portraits == crate::settings::PortraitStyle::Public);
        ctx.media
            .set_remake_art(ctx.settings.art == crate::settings::ArtStyle::Remake);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(music) = ctx.music.as_mut() {
            if music.poll(&ctx.media, &mut ctx.audio) {
                ctx.music = None;
            }
        }
        ctx.audio.update(dt, &ctx.media, ctx.input.any_activity());
        ctx.toasts.update(dt);
        if let Some(session) = ctx.session.as_mut() {
            session.tick(dt);
        }
        self.global_keys();
        self.report_media_failures();

        match std::mem::replace(&mut self.fade, Fade::Idle) {
            Fade::Out { t, pending } => {
                self.ctx.input.consume();
                let t = t + dt / FADE_SECONDS;
                if t >= 1.0 {
                    self.apply(pending);
                    self.fade = Fade::In { t: 0.0 };
                } else {
                    self.fade = Fade::Out { t, pending };
                }
            }
            Fade::In { t } => {
                self.ctx.input.consume();
                let t = t + dt / FADE_SECONDS;
                if t < 1.0 {
                    self.fade = Fade::In { t };
                }
            }
            Fade::Idle => {
                if let Some(top) = self.stack.last_mut() {
                    let framed = top.in_camp_frame();
                    let transition = in_camp_view(&mut self.ctx, framed, |ctx| top.update(ctx));
                    self.handle(transition);
                }
            }
        }

        self.draw();
        if !self.presented {
            self.presented = true;
            crate::platform::notify_ready();
        }
        !self.quit
    }

    fn global_keys(&mut self) {
        // F1: the controls list over whatever is on screen (the game below keeps its state).
        if is_key_pressed(crate::screens::controls::HELP_KEY)
            && matches!(self.fade, Fade::Idle)
            && !self.stack.last().is_some_and(|s| {
                // Not over the loading screen (its update drives the pack load) nor on itself.
                matches!(s.name(), "controls" | "loading")
            })
        {
            self.ctx.input.consume();
            self.handle(Transition::push(
                crate::screens::controls::ControlsScreen::overlay(),
            ));
            return;
        }
        // While the controls list is up, the keys it lists are being tried out, not fired at the
        // game underneath: a player reading F5's line and pressing it should not save the game
        // they were only looking up the keys for. Only F1 (above, handled by the list itself)
        // and closing the list stay live.
        if self.stack.last().is_some_and(|s| s.name() == "controls") {
            return;
        }
        if is_key_pressed(KeyCode::F3) {
            self.show_fps = !self.show_fps;
        }
        let alt_enter = is_key_pressed(KeyCode::Enter)
            && (is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt));
        if (is_key_pressed(KeyCode::F11) || alt_enter) && crate::platform::can_toggle_fullscreen() {
            self.ctx.settings.fullscreen = !self.ctx.settings.fullscreen;
            self.ctx.commit_settings();
            self.ctx.input.consume();
        }
        if is_key_pressed(quicksave::SAVE_KEY) {
            self.handle(Transition::QuickSave);
        }
        if is_key_pressed(quicksave::LOAD_KEY) {
            self.handle(Transition::QuickLoad);
        }
        if is_key_pressed(quicksave::SLOT_KEY) {
            self.ctx.settings.next_quick_slot();
            self.ctx.commit_settings();
            let slot = self.ctx.settings.quick_save_slot();
            self.ctx.sfx(sfx::CURSOR);
            self.ctx.toast(format!("F5·F9: {}", slot.name()));
        }
    }

    /// Say what media failed to load after the game started.
    ///
    /// The loading screen reports the failures of its own startup wait ([`Media::take_failures`]
    /// clears the list as it goes), so this one only speaks for what failed later: a picture or
    /// sound a scene asks for minutes in, or the media of a pack swapped under a running game. The
    /// store already logs each key and draws a fallback; without this line the player would only
    /// see the fallback and never learn why.
    fn report_media_failures(&mut self) {
        // While the loading screen is on the stack it does the reporting (the app's report would
        // otherwise take the list before the screen's own, at the end of the media wait).
        if self.stack.iter().any(|s| s.name() == "loading") {
            return;
        }
        let failed = self.ctx.media.take_failures();
        if failed.is_empty() {
            return;
        }
        macroquad::logging::warn!("media: {} files failed to load", failed.len());
        let mut shown = failed
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        if failed.len() > 3 {
            shown.push_str(&format!("等 {} 个", failed.len() - 3));
        }
        self.ctx
            .toast(format!("部分文件加载失败，{shown}（使用默认图像和音效）"));
    }

    /// Write the quick save slot. Ignored during a fade (the stack is about to change and would
    /// be saved half-way); the result is reported with a toast.
    fn quick_save(&mut self) {
        // No game running (title, loading ...): there is nothing to save, so F5 does nothing.
        if !matches!(self.fade, Fade::Idle) || self.ctx.session.is_none() {
            return;
        }
        match quicksave::save(&mut self.ctx, &self.stack) {
            Ok(()) => {
                self.ctx.sfx(sfx::CONFIRM);
                let slot = self.ctx.settings.quick_save_slot();
                self.ctx.toast(format!("已保存至{}。", slot.name()));
            }
            Err(why) => {
                macroquad::logging::warn!("quick save failed: {}", why);
                self.ctx.sfx(sfx::ERROR);
                self.ctx.toast(format!("无法快速保存，{why}"));
            }
        }
    }

    /// Load the quick save slot: fades out and continues the save like 이어하기. `None` (and a
    /// toast) when there is nothing to load, so a stray F9 never costs the current progress.
    fn quick_load(&mut self) -> Option<Transition> {
        if !matches!(self.fade, Fade::Idle) {
            return None;
        }
        match quicksave::read(&self.ctx) {
            Ok(save) => {
                let slot = self.ctx.settings.quick_save_slot();
                self.ctx.toast(format!("正在读取{}。", slot.name()));
                Some(Transition::Flow(Flow::Continue(Box::new(save))))
            }
            Err(why) => {
                self.ctx.sfx(sfx::ERROR);
                self.ctx.toast(format!("无法快速读取，{why}"));
                None
            }
        }
    }

    fn handle(&mut self, transition: Transition) {
        match transition {
            Transition::None => {}
            Transition::Quit => {
                if crate::platform::can_quit() {
                    self.quit = true;
                }
            }
            Transition::QuickSave => self.quick_save(),
            Transition::QuickLoad => {
                if let Some(flow) = self.quick_load() {
                    self.handle(flow);
                }
            }
            Transition::Push(screen) if screen.is_overlay() => self.apply(Transition::Push(screen)),
            Transition::Pop if self.stack.last().is_some_and(|s| s.is_overlay()) => {
                self.apply(Transition::Pop)
            }
            other => {
                self.fade = Fade::Out {
                    t: 0.0,
                    pending: other,
                };
            }
        }
    }

    fn apply(&mut self, transition: Transition) {
        let ctx = &mut self.ctx;
        match transition {
            Transition::None | Transition::Quit => {}
            // Both are resolved in `handle` before a transition can be applied.
            Transition::QuickSave | Transition::QuickLoad => {}
            Transition::Push(mut screen) => {
                enter_screen(ctx, screen.as_mut(), Enter::Fresh);
                self.stack.push(screen);
            }
            Transition::Pop => {
                if self.stack.len() <= 1 {
                    macroquad::logging::error!("screen stack: cannot pop the last screen");
                    return;
                }
                self.stack.pop();
                if let Some(top) = self.stack.last_mut() {
                    enter_screen(ctx, top.as_mut(), Enter::Resumed);
                }
            }
            Transition::Replace(mut screen) => {
                self.stack.pop();
                enter_screen(ctx, screen.as_mut(), Enter::Fresh);
                self.stack.push(screen);
            }
            Transition::Flow(flow) => {
                let mut screen = crate::flow::enter(flow, ctx);
                self.stack.clear();
                enter_screen(ctx, screen.as_mut(), Enter::Fresh);
                self.stack.push(screen);
            }
        }
        // The new top screen starts with a clean input frame.
        ctx.input.consume();
    }

    fn draw(&mut self) {
        let ctx = &mut self.ctx;
        let stack = &self.stack;
        crate::ui::frames::bind(ctx);
        ctx.gfx.canvas.begin();
        clear_background(BLACK);
        let base = stack.iter().rposition(|s| !s.is_overlay()).unwrap_or(0);
        let frame = ctx
            .pack
            .as_deref()
            .and_then(|p| p.manifest.presentation.camp_frame.clone());
        for screen in &stack[base..] {
            match &frame {
                Some(frame) if screen.in_camp_frame() => {
                    // Hover tests while drawing see the view too.
                    in_camp_view(ctx, true, |ctx| {
                        ctx.gfx.canvas.begin();
                        screen.draw(ctx);
                    });
                    ctx.gfx.canvas.begin();
                    crate::screens::camp::frame::draw_camp_frame(ctx, frame);
                }
                _ => screen.draw(ctx),
            }
        }
        ctx.toasts.draw(&ctx.gfx);

        let fade = match &self.fade {
            Fade::Idle => 0.0,
            Fade::Out { t, .. } => t.clamp(0.0, 1.0),
            Fade::In { t } => 1.0 - t.clamp(0.0, 1.0),
        };
        if fade > 0.0 {
            fill_rect(ctx.gfx.screen(), Color::new(0.0, 0.0, 0.0, fade));
        }
        if self.show_fps {
            let top = self.stack.last().map(|s| s.name()).unwrap_or("-");
            let text = format!(
                "{} fps  S={}  {}x{}  {}  media:{}",
                get_fps(),
                ctx.gfx.scale(),
                ctx.gfx.size().x,
                ctx.gfx.size().y,
                top,
                ctx.media.pending()
            );
            fill_rect(
                Rect::new(0.0, 0.0, ctx.gfx.size().x, 13.0),
                Color::new(0.0, 0.0, 0.0, 0.6),
            );
            ctx.gfx.text(&text, 3.0, 0.0, TextStyle::small(theme::TEXT));
        }
        ctx.gfx.canvas.present(theme::LETTERBOX);
    }
}

/// Run the game until it quits: the entry point used by `main.rs`.
pub async fn run(options: LaunchOptions) {
    for w in &options.warnings {
        macroquad::logging::warn!("{}", w);
    }
    let ctx = Ctx::new(options);
    let target = if ctx.options.gallery {
        crate::screens::loading::Target::Gallery
    } else {
        crate::screens::loading::Target::Game
    };
    let first = Box::new(crate::screens::loading::LoadingScreen::new(target));
    let mut app = App::new(ctx, first);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(out) = std::env::var_os("SHIN_DEV_SMOKE") {
        return smoke_test(&mut app, std::path::Path::new(&out)).await;
    }
    while app.frame() {
        next_frame().await;
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod career_review;

/// Exercise the production screen stack, using the normal campaign runner and input handler.
#[cfg(not(target_arch = "wasm32"))]
async fn smoke_test(app: &mut App, out: &std::path::Path) {
    std::fs::create_dir_all(out).unwrap();
    let capture = |key: &str| {
        get_screen_data().export_png(out.join(format!("{key}.png")).to_str().unwrap());
        eprintln!("保存画面 {key}")
    };
    let start = get_time();
    let mut idle = 0;
    let mut node = String::new();
    let mut frames = 0;
    let mut duel = 0;
    let mut entered = false;
    let mut step = 0usize;
    let mut forge_frame = 0u32;
    let mut forged = std::collections::BTreeSet::new();
    let expected_gold = 180;
    let smith_test = std::env::var_os("SHIN_DEV_SMITH").is_some();
    let mut tapped = false;
    // Enter camp without simulating a click on 演武 unless explicitly testing the drill.
    let test_drill = std::env::var_os("SHIN_DEV_DRILL").is_some_and(|v| v == "1");
    let enemy_turns = std::env::var("SHIN_DEV_ENEMY_TURNS").ok().map(|turns| {
        turns
            .split(',')
            .filter_map(|t| t.trim().parse::<u32>().ok())
            .collect::<Vec<_>>()
    });
    let casts = std::env::var_os("SHIN_DEV_CASTS").is_some_and(|v| v == "1");
    let mut captured_casts = std::collections::BTreeSet::new();
    let mut active_cast = None;
    let mut exercise = 0;
    let mut field_frames = 0;
    let field_limit = std::env::var("SHIN_DEV_FIELD_FRAMES")
        .ok()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(470);
    let mut recorded_frames = 0;
    let mut reel = std::env::var_os("SHIN_DEV_REEL").map(|p| std::fs::File::create(p).unwrap());
    let mut cel = 0;
    // Optional, silent, fixed-step gameplay capture for regression review.
    let mut raw =
        std::env::var_os("SHIN_DEV_RECORD").map(|path| std::fs::File::create(path).unwrap());
    let mut proofs = std::collections::BTreeSet::new();
    let entry = std::env::var("SHIN_DEV_ENTRY").ok();
    loop {
        let regular = raw.is_some()
            && ((smith_test && (1..=356).contains(&forge_frame))
                || (exercise > 0 && exercise <= 173)
                || (entered
                    && field_frames < field_limit
                    && app.stack.last().is_some_and(|s| {
                        s.name() == "battle"
                            && enemy_turns.as_ref().map_or(!casts, |turns| {
                                s.smoke_enemy_turn()
                                    .is_some_and(|turn| turns.contains(&turn))
                            })
                    })));
        let fine = smith_test || (casts && (regular || active_cast.is_some()));
        assert!(app.tick_frame(if entry.is_some() {
            get_frame_time().min(MAX_FRAME_TIME)
        } else if fine {
            1. / 60.
        } else if regular {
            1. / 30.
        } else {
            0.1
        }));
        if casts && raw.is_some() {
            let next = app.stack.last().and_then(|s| s.smoke_cast());
            if next != active_cast {
                if let Some(name) = active_cast.take() {
                    captured_casts.insert(name);
                    eprintln!("收势 {recorded_frames} {name}");
                }
                if let Some(name) = next.filter(|v| !captured_casts.contains(v)) {
                    eprintln!("起手 {recorded_frames} {name}");
                    active_cast = Some(name);
                }
            }
        }
        let recording = regular || (active_cast.is_some() && field_frames < field_limit);
        if recording {
            use std::io::Write;
            let frame = get_screen_data();
            if field_frames == 0 && exercise <= 173 && exercise == 1 {
                eprintln!("演武录像 {}x{}", frame.width, frame.height);
            }
            raw.as_mut().unwrap().write_all(&frame.bytes).unwrap();
            for sound in app.ctx.audio.frame_sounds() {
                eprintln!("录音点 {recorded_frames} {sound}");
            }
            recorded_frames += 1;
            if entered {
                field_frames += 1;
            }
        }
        let screen = app.stack.last().unwrap().name();
        let here = app
            .ctx
            .session
            .as_ref()
            .map_or("标题", |s| s.campaign.node.as_str());
        if node != here {
            node = here.into();
            frames = 0;
            eprintln!("节点 {node} 画面 {screen}");
        }
        assert_ne!(screen, "error");
        assert_ne!(screen, "gameover");
        assert!(
            get_time() - start < if raw.is_some() { 600. } else { 300. },
            "验收超时 {node} {screen} {step}"
        );
        if !matches!(app.fade, Fade::Idle) {
            next_frame().await;
            continue;
        }
        frames += 1;
        if node == "c0_s0_b6" && frames == 1 {
            let campaign = &app.ctx.session.as_ref().unwrap().campaign;
            let level = campaign
                .roster
                .iter()
                .find(|o| o.id == "guan_yu")
                .unwrap()
                .level;
            assert!(duel > 0 && level >= 2);
            eprintln!("已回到主线，关羽等级 {level}");
            duel = 0;
        }
        if node == "c0_s0_b8" && frames == 1 {
            eprintln!("虎牢关已过，单挑播放帧数 {duel}");
        }
        if screen == "title" && app.ctx.media.pending() == 0 && frames > 20 {
            if let Some(id) = &entry {
                return smoke_entry(app, id, raw.as_mut(), capture).await;
            }
            if std::env::var_os("SHIN_DEV_CAREER").is_some() {
                return career_review::capture(app, raw.as_mut(), capture).await;
            }
            if std::env::var_os("SHIN_DEV_UNITS").is_some_and(|v| v == "1") {
                return crate::screens::battle::rank_review::capture(&mut app.ctx, out, raw.as_mut()).await;
            }
            if std::env::var_os("SHIN_DEV_GENERALS").is_some_and(|v| v == "1") {
                return crate::screens::battle::general_review::capture(
                    &mut app.ctx,
                    out,
                    raw.as_mut(),
                )
                .await;
            }
            if let Some(output) = reel.as_mut() {
                use std::io::Write;
                if cel < 306 {
                    if crate::performance::contact_sheet(&app.ctx, cel as f32 / 30.) {
                        let frame = get_screen_data();
                        if cel == 0 {
                            eprintln!("三英逐帧记录 {}x{}", frame.width, frame.height)
                        }
                        output.write_all(&frame.bytes).unwrap();
                        cel += 1;
                    }
                    next_frame().await;
                    continue;
                }
            }
            if smith_test {
                // 单独的铁匠界面验收存档，直接从平原进入，常规冒烟测试仍从序章起步。
                let mut c =
                    hero_core::campaign::CampaignState::new_game(app.ctx.pack.as_ref().unwrap());
                c.node = "c1_s0_b0".into();
                c.gold = 2400;
                c.flags.insert(hero_core::gear::SOUL.into(), 2);
                // 保留主线新档自带的专武。第一次完整播放，另一次点按跳过。
                for (id, key) in [
                    ("liu_bei", "twin_swords"),
                    ("guan_yu", "green_dragon_blade"),
                ] {
                    let u = c.officer_mut(id).unwrap();
                    assert_eq!(u.equip.weapon.as_deref(), Some(key));
                    u.level = 30;
                }
                c.flags.insert("smith_iron".into(), 24);
                c.flags.insert("smith_steel".into(), 5);
                app.ctx.session = Some(crate::flow::Session::new(c));
                step = 5;
                app.apply(Transition::Flow(Flow::Node));
            } else {
                capture("01-标题");
                app.apply(Transition::Flow(Flow::NewGame(
                    hero_core::campaign::GameOptions {
                        difficulty: hero_core::campaign::Difficulty::Easy,
                        ..Default::default()
                    },
                )));
            }
        } else if screen == "place" {
            let point = app.stack.last().unwrap().resume_point(&app.ctx);
            if let Some(ResumePoint::Place(s)) = point {
                let cp: serde_json::Value = serde_json::from_str(&s).unwrap();
                let actors = &cp["state"]["actors"];
                let marching = node == "c0_s0_b3"
                    && cp["state"]["map"] == "campaign"
                    && !cp["motion"].is_null();
                if app.ctx.media.pending() == 0 {
                    for (condition, key) in [
                        (
                            node == "c0_s0_b3"
                                && actors["p3"].is_object()
                                && actors["p27"].is_object()
                                && actors["p5"].is_object(),
                            "02c-洛阳军议",
                        ),
                        (
                            node == "c0_s0_b4" && actors["p368"]["at"][0] == 14,
                            "02d-陈留军帐",
                        ),
                        (
                            marching && actors["p5"]["at"][0].as_i64().unwrap_or(0) >= 9,
                            "02e-沿路行军",
                        ),
                    ] {
                        if condition && proofs.insert(key) {
                            capture(key);
                        }
                    }
                }
                if marching {
                    app.ctx.input.scripted = None;
                    next_frame().await;
                    continue;
                }
                if exercise > 0 && exercise <= (if raw.is_some() { 173 } else { 58 }) {
                    let frame = if raw.is_some() {
                        exercise
                    } else {
                        exercise * 3
                    };
                    for (tick, name) in [
                        (39, "03a-刘备进剑"),
                        (81, "03b-关羽横扫"),
                        (123, "03c-张飞突刺"),
                    ] {
                        if frame == tick {
                            capture(name)
                        }
                    }
                    exercise += 1;
                    next_frame().await;
                    continue;
                }
                if cp["scene"].is_null() {
                    if idle >= 5 {
                        idle = 0;
                    }
                    if cp["motion"].is_null()
                        && cp["route"].as_array().unwrap().is_empty()
                        && app.ctx.media.pending() == 0
                    {
                        idle += 1;
                        if idle == 5 {
                            eprintln!(
                                "军帐空闲 {} 位置 {} 军资 {}",
                                step,
                                cp["state"]["actors"]["p0"]["at"],
                                app.ctx.session.as_ref().unwrap().campaign.gold
                            );
                            if node == "c1_s0_b0" {
                                let map = cp["state"]["map"].as_str().unwrap();
                                if smith_test && step > 5 {
                                    let dest = if step == 6 {
                                        capture("铁匠-01平原");
                                        vec2(213.5, 116.5)
                                    } else {
                                        capture("铁匠-02进店");
                                        let at = &cp["state"]["actors"]["smith"]["at"];
                                        if at.is_null() {
                                            panic!("未找到铁匠，当前为 {map}")
                                        }
                                        vec2(
                                            27.5 + 15.5 * at[0].as_i64().unwrap() as f32,
                                            8. + 15.5 * at[1].as_i64().unwrap() as f32,
                                        )
                                    };
                                    step += 1;
                                    app.ctx.input.scripted = Some(Some(dest));
                                    idle = 0;
                                    next_frame().await;
                                    continue;
                                }
                                let dest = match step {
                                    5 => {
                                        assert_eq!(map, "room 2");
                                        vec2(27.5, 318.)
                                    }
                                    6 => {
                                        assert_eq!(map, "town 0");
                                        capture("11-平原");
                                        vec2(353., 222.)
                                    }
                                    7 => {
                                        assert_eq!(map, "room 8");
                                        capture("12-集会所");
                                        vec2(27.5, 318.)
                                    }
                                    8 => {
                                        assert_eq!(map, "town 0");
                                        vec2(446., 101.)
                                    }
                                    _ => panic!("城镇触发失败"),
                                };
                                step += 1;
                                app.ctx.input.scripted = Some(Some(dest));
                                idle = 0;
                                next_frame().await;
                                continue;
                            }
                            if node == "c1_s0_b1" {
                                capture("13-简雍来访");
                                eprintln!("平原主线接续成功");
                                break;
                            }
                            if step == 0 {
                                if exercise == 0 {
                                    capture("03-大营");
                                }
                                if test_drill && exercise == 0 {
                                    app.ctx.input.scripted = Some(Some(vec2(462., 337.)));
                                    exercise = 1;
                                    idle = 0;
                                    next_frame().await;
                                    continue;
                                }
                                if forge_frame == 0 {
                                    let p = app.ctx.pack.clone().unwrap();
                                    let c = &mut app.ctx.session.as_mut().unwrap().campaign;
                                    c.buy(&p, "camp_charm").unwrap();
                                    c.equip(&p, "liu_bei", "camp_charm").unwrap();
                                    forge_frame = 1;
                                    app.apply(Transition::push(
                                        crate::screens::camp::equip::EquipScreen::new(),
                                    ));
                                    idle = 0;
                                    next_frame().await;
                                    continue;
                                }
                                assert_eq!(
                                    app.ctx.session.as_ref().unwrap().campaign.gold,
                                    expected_gold
                                );
                            }
                            if step == 1 {
                                capture("04-移动");
                                quicksave::save(&mut app.ctx, &app.stack).unwrap();
                                let save = quicksave::read(&app.ctx).unwrap();
                                assert_eq!(save.campaign.gold, expected_gold);
                                let eq = &save.campaign.officer("liu_bei").unwrap().equip;
                                assert_eq!(eq.weapon.as_deref(), Some("twin_swords"));
                                for (hero, key) in [
                                    ("guan_yu", "green_dragon_blade"),
                                    ("zhang_fei", "serpent_spear"),
                                ] {
                                    assert_eq!(
                                        save.campaign
                                            .officer(hero)
                                            .unwrap()
                                            .equip
                                            .weapon
                                            .as_deref(),
                                        Some(key)
                                    );
                                }
                                assert!(eq.armor.is_none());
                                assert_eq!(eq.accessory.as_deref(), Some("camp_charm"));
                                app.apply(Transition::Flow(Flow::Continue(Box::new(save))));
                            }
                            let dest = match step {
                                0 => vec2(306.5, 256.),
                                1 => vec2(260., 163.),
                                2 => vec2(353., 178.),
                                3 => vec2(244.5, 210.),
                                4 => vec2(213.5, 194.),
                                _ => panic!("未进入备战"),
                            };
                            app.ctx.input.scripted = Some(Some(dest));
                            tapped = true;
                            idle = 0;
                            step += 1;
                        }
                    }
                } else {
                    if node == "c0_s0_b1" && frames == 24 {
                        capture("02-洛阳")
                    }
                    if node == "c0_s0_b2" && frames == 65 {
                        capture("02b-军议")
                    }
                    if node == "c0_s0_b9" && frames == 38 {
                        capture("10c-联军议事")
                    }
                    if tapped && step == 4 && idle >= 12 && app.ctx.media.pending() == 0 {
                        capture("05-张飞");
                        tapped = false
                    }
                    idle += 1;
                    if !tapped || step != 4 || idle > 25 {
                        app.ctx.input.scripted = Some(None)
                    }
                }
            } else {
                app.ctx.input.scripted = Some(None)
            }
        } else if screen == "city-smith" && smith_test {
            let fx = app.stack.last().and_then(|s| s.smoke_forge());
            if forge_frame < 330 {
                if let Some(n) = fx.filter(|&n| n < 228 && forged.insert(n)) {
                    match n {
                        34 => capture("铁匠-05起锤"),
                        44 => capture("铁匠-06落锤"),
                        84 => capture("铁匠-07轻锤"),
                        135 => capture("铁匠-08蓄力"),
                        150 => capture("铁匠-09重锤"),
                        157 => capture("铁匠-10火星"),
                        190 => capture("铁匠-11验刃"),
                        _ => {}
                    }
                }
            }
            if forge_frame == 302 && fx.is_some_and(|n| n < 228) {
                next_frame().await;
                continue;
            }
            forge_frame += 1;
            match forge_frame {
                30 => {
                    capture("铁匠-03强化");
                    app.ctx.input.scripted = Some(Some(vec2(532., 310.)))
                }
                58 => {
                    capture("铁匠-04确认");
                    app.ctx.input.scripted = Some(None)
                }
                65 => capture("铁匠-04a开炉"),
                335 => {
                    assert_eq!(fx, Some(228));
                    assert_eq!(forged.len(), 228);
                    capture("铁匠-12完成");
                    app.ctx.input.scripted = Some(None)
                }
                355 => {
                    assert_eq!(fx, None);
                    capture("铁匠-13上限");
                    app.ctx.input.scripted = Some(Some(vec2(532., 310.)))
                }
                374 => app.ctx.input.scripted = Some(Some(vec2(68., 96.))),
                399 => {
                    capture("铁匠-14青龙刀");
                    app.ctx.input.scripted = Some(Some(vec2(532., 310.)))
                }
                419 => app.ctx.input.scripted = Some(None),
                445 => {
                    assert!(fx.is_some_and(|n| n < 228));
                    app.ctx.input.scripted = Some(None)
                }
                464 => {
                    assert_eq!(fx, Some(228));
                    capture("铁匠-15跳过");
                    app.ctx.input.scripted = Some(None)
                }
                488 => {
                    assert_eq!(fx, None);
                    let c = &app.ctx.session.as_ref().unwrap().campaign;
                    assert_eq!(c.gold, 1700);
                    assert_eq!(c.flag(hero_core::gear::SOUL), 0);
                    assert_eq!(c.flag("smith_iron"), 16);
                    assert_eq!(c.flag("smith_steel"), 5);
                    for (id, key) in [
                        ("liu_bei", "twin_swords_forge1"),
                        ("guan_yu", "green_dragon_blade_forge1"),
                        ("zhang_fei", "serpent_spear"),
                    ] {
                        assert_eq!(c.officer(id).unwrap().equip.weapon.as_deref(), Some(key));
                        assert_eq!(c.item_count(key), 0);
                    }
                    capture("铁匠-16返回");
                    eprintln!(
                        "平原铁匠 228 帧通过。双剑和青龙刀各强化一次，跳过、返回与城池上限通过。"
                    );
                    break;
                }
                _ => {}
            }
        } else if screen == "camp-equip" {
            forge_frame += 1;
            match forge_frame {
                16 => {
                    capture("03a-军械所");
                    app.ctx.input.scripted = Some(Some(vec2(426., 121.)))
                }
                26 => {
                    capture("03c-升阶");
                    app.ctx.input.scripted = Some(Some(vec2(358., 121.)))
                }
                36 => {
                    capture("03d-佩戴");
                    app.ctx.input.scripted = Some(Some(vec2(581., 121.)))
                }
                58 => app.ctx.input.scripted = Some(Some(vec2(600., 348.))),
                110 => panic!("军械所未返回"),
                _ => {}
            }
        } else if screen == "camp-shop" {
            forge_frame += 1;
            if forge_frame == 50 {
                capture("03e-军需铺");
                app.ctx.input.scripted = Some(Some(vec2(600., 348.)))
            }
            assert!(forge_frame < 110);
        } else if screen == "camp" {
            if frames == 20 {
                if node.starts_with("c0_s0_b5") {
                    capture("06-整军");
                }
                assert!(node.contains("_f0_f1_"), "援军标记未写入");
            }
            if frames > 20 && frames % 5 == 0 {
                app.ctx.input.scripted = Some(None)
            }
        } else if screen == "ink" {
            duel += 1;
        } else if screen == "duel" {
            duel += 1;
            if duel == 12 {
                capture("单挑-原生");
            }
            app.ctx.input.scripted = Some(None)
        } else if screen == "drama" {
            app.ctx.input.scripted = Some(None)
        } else if screen == "battle" {
            if let Some(key) = app.stack.last().unwrap().smoke_pose() {
                if proofs.insert(key) {
                    if recording {
                        eprintln!("动作帧 {recorded_frames} {key}");
                    }
                    capture(key)
                }
            }
            let acted = app.stack.last_mut().unwrap().smoke_action(&mut app.ctx);
            if acted && !entered {
                capture("07-战场");
                entered = true
            }
            // 虎牢关已直接下令，额外确认会在下一帧打开菜单或重复操作。
            if !acted || !node.starts_with("c0_s0_b7") {
                app.ctx.input.scripted = Some(None);
            }
        }
        next_frame().await;
    }
}

/// Replay a cold battle entry without the regular smoke driver's repeated
/// confirms. Keep readback out of the timing run, including PNG compression.
#[cfg(not(target_arch = "wasm32"))]
async fn smoke_entry(
    app: &mut App,
    id: &str,
    mut raw: Option<&mut std::fs::File>,
    capture: impl Fn(&str),
) {
    use std::io::Write;
    let mut campaign = hero_core::campaign::CampaignState::new_game(app.ctx.pack.as_ref().unwrap());
    campaign.node = format!("{id}_battle");
    campaign.deployed = ["guan_yu", "zhang_fei", "liu_bei"]
        .map(String::from)
        .to_vec();
    app.ctx.session = Some(crate::flow::Session::new(campaign));
    let start = get_time();
    let mut times = Vec::new();
    let mut max_interval = 0_f32;
    let mut last = None;
    let shots = std::env::var_os("SHIN_DEV_ENTRY_SHOTS").is_some();
    app.handle(Transition::Flow(Flow::Node));
    loop {
        next_frame().await;
        let tick = get_time();
        assert!(tick - start < 30., "入场超时 {id}");
        let dt = get_frame_time();
        max_interval = max_interval.max(dt);
        assert!(app.tick_frame(if raw.is_some() {
            1. / 60.
        } else {
            dt.min(MAX_FRAME_TIME)
        }));
        times.push((get_time() - tick) * 1000.);
        let pose = app.stack.last().unwrap().smoke_pose();
        if shots && last != pose {
            if let Some(key) = pose {
                capture(key);
            }
            last = pose;
        }
        if let Some(output) = raw.as_mut() {
            let frame = get_screen_data();
            if times.len() == 1 {
                eprintln!("入场录像 {}x{} RGBA 60 fps", frame.width, frame.height);
            }
            output.write_all(&frame.bytes).unwrap();
        }
        if pose == Some("目标") {
            break;
        }
    }
    if raw.is_none() && !shots {
        times.sort_by(f64::total_cmp);
        let n = times.len();
        eprintln!("入场 {id} {:.2}s  共 {n} 帧  主线程 P95 {:.2}ms  峰值 {:.2}ms  超 16.7ms 共 {} 帧  最大帧间隔 {:.2}ms",
            get_time() - start, times[n * 95 / 100], times[n-1], times.iter().filter(|&&ms| ms > 16.7).count(), max_interval * 1000.);
    }
}
