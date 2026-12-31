//! Keep the embedded duel on the game thread until @duel_end, skip or screen removal.
use crate::app::Ctx;
#[cfg(ink_webview)]
mod webview;
#[cfg(any(target_os = "macos", ink_webview))]
use std::time::Instant;
#[cfg(target_os = "macos")]
extern "C" {
    fn ink_begin(page: *const std::ffi::c_char, scene: *const std::ffi::c_char, gain: f32) -> i32;
    fn ink_status() -> i32;
    fn ink_pause();
    fn ink_close();
}

pub struct Ink {
    music: Option<String>,
    #[cfg(ink_webview)]
    view: webview::View,
    #[cfg(any(target_os = "macos", ink_webview))]
    opened: Instant,
    #[cfg(any(target_os = "macos", ink_webview))]
    paused: bool,
    #[cfg(any(target_os = "macos", ink_webview))]
    started: bool,
}

impl Ink {
    #[cfg(any(target_os = "macos", ink_webview))]
    pub fn open(ctx: &mut Ctx, scene: &str) -> Option<Self> {
        if !scene
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return None;
        }
        let data = ctx.data_root.path(&format!("ink/{scene}.json"));
        if !std::path::Path::new(&data).is_file() {
            macroquad::logging::warn!("未找到水墨单挑剧本 {scene}");
            return None;
        }
        let page = ctx.data_root.path("ink/stage.html");
        let gain = if cfg!(feature = "sound") {
            ctx.settings.sfx_gain()
        } else {
            0.
        };
        #[cfg(ink_webview)]
        let view = webview::View::open(&page, &data, gain)
            .map_err(|e| {
                macroquad::logging::warn!("无法打开水墨单挑 {scene}: {e}");
            })
            .ok()?;
        #[cfg(target_os = "macos")]
        {
            let page = std::ffi::CString::new(page).ok()?;
            let script = std::ffi::CString::new(data).ok()?;
            if unsafe { ink_begin(page.as_ptr(), script.as_ptr(), gain) } != 1 {
                macroquad::logging::warn!("无法创建水墨单挑窗口 {scene}");
                return None;
            }
        }
        let music = ctx.audio.bgm().map(String::from);
        ctx.audio.play_bgm("duel");
        Some(Self {
            music,
            #[cfg(ink_webview)]
            view,
            opened: Instant::now(),
            paused: false,
            started: false,
        })
    }
    #[cfg(not(any(target_os = "macos", ink_webview)))]
    pub fn open(_: &mut Ctx, _: &str) -> Option<Self> {
        None
    }

    pub fn running(&mut self, ctx: &mut Ctx) -> Result<bool, ()> {
        #[cfg(any(target_os = "macos", ink_webview))]
        {
            use macroquad::prelude::*;
            #[cfg(target_os = "macos")]
            let status = unsafe { ink_status() };
            #[cfg(ink_webview)]
            let status = self.view.poll().map_err(|e| {
                macroquad::logging::warn!("水墨单挑失败: {e}");
            })?;
            if is_key_pressed(KeyCode::Escape) {
                return Ok(false);
            }
            if status == 2 && !self.started {
                ctx.sfx("duel_intro");
                self.started = true;
            }
            if (status == 2 && is_key_pressed(KeyCode::Space)) || status == 4 {
                #[cfg(target_os = "macos")]
                unsafe {
                    ink_pause()
                };
                #[cfg(ink_webview)]
                self.view.pause().map_err(|_| ())?;
                self.paused = !self.paused;
                self.opened = Instant::now();
                return Ok(true);
            }
            match status {
                3 => Ok(false),
                1 if self.opened.elapsed().as_secs() < 30 => Ok(true),
                2 if self.paused || self.opened.elapsed().as_secs() < 180 => Ok(true),
                _ => Err(()),
            }
        }
        #[cfg(not(any(target_os = "macos", ink_webview)))]
        {
            let _ = ctx;
            Err(())
        }
    }
    pub fn restore_music(&self, ctx: &mut Ctx) {
        if let Some(key) = self.music.as_deref() {
            ctx.audio.play_bgm(key)
        } else {
            ctx.audio.stop_bgm()
        }
    }
}
impl Drop for Ink {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        unsafe {
            ink_close()
        }
    }
}
