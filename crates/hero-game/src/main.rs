//! `eiketsuden` — the game executable (native) and `eiketsuden.wasm` (browser).
//!
//! Native command line: `eiketsuden [--data <pack dir>] [--original <overlay dir>] [--gallery]`;
//! web: `index.html#gallery`.
//! Everything else lives in the `hero_game` library (see its crate docs).

// Release builds on Windows are GUI applications without a console window; panics are then
// reported in `crash.log` in the user data directory (see `platform::report_panic`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use hero_game::platform::{self, LaunchOptions};
use macroquad::miniquad::conf::Icon;
use macroquad::prelude::*;

/// Window title (also the browser tab title is set by `web/index.html`).
const TITLE: &str = "新英杰传 · 高清中文版";

fn window_conf() -> Conf {
    #[cfg(windows)]
    let (width, height) = platform::windowed_size();
    #[cfg(not(windows))]
    let (width, height) = (1280, 720);
    Conf {
        window_title: TITLE.to_owned(),
        window_width: width,
        window_height: height,
        window_resizable: true,
        high_dpi: true,
        icon: Some(window_icon()),
        ..Default::default()
    }
}

/// The window and taskbar icon (exported by `dev/build-icon.sh`; the Windows executable
/// also carries it as a resource, see `build.rs`).
fn window_icon() -> Icon {
    Icon {
        small: *include_bytes!("../icon/icon_16.rgba"),
        medium: *include_bytes!("../icon/icon_32.rgba"),
        big: *include_bytes!("../icon/icon_64.rgba"),
    }
}

/// Route panics to [`platform::report_panic`] (console / crash log / web overlay). Natively the
/// default hook still runs afterwards so the usual message and backtrace reach stderr.
fn install_panic_hook() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            platform::report_panic(&info.to_string());
            default_hook(info);
        }));
    }
    #[cfg(target_arch = "wasm32")]
    std::panic::set_hook(Box::new(|info| platform::report_panic(&info.to_string())));
}

#[macroquad::main(window_conf)]
async fn main() {
    install_panic_hook();
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn set_game_dock_icon(data: *const u8, len: usize);
        }
        let bytes = include_bytes!("../icon/新英杰传.icns");
        // The host takes a copy while this call runs on the game's main thread.
        unsafe { set_game_dock_icon(bytes.as_ptr(), bytes.len()) };
    }
    let options = LaunchOptions::from_environment();
    #[cfg(any(
        shin_bundle,
        all(feature = "local-campaign", not(target_arch = "wasm32"))
    ))]
    let mut options = options;
    #[cfg(shin_bundle)]
    if !platform::explicit_data(&options) {
        extern "C" {
            static shin_data: [u8; include!(concat!(env!("OUT_DIR"), "/game_size.rs"))];
        }
        // build.rs links this exact byte array into a read-only section for the program lifetime.
        options.data_dir = Some(platform::memfs::install_bundle(unsafe { &shin_data }));
    }
    #[cfg(all(
        feature = "local-campaign",
        not(target_arch = "wasm32"),
        not(shin_bundle)
    ))]
    if options.data_dir.is_none() && std::path::Path::new("中文剧本/base/pack.toml").is_file() {
        let ready = std::process::Command::new("python3")
            .arg("dev/prepare.py")
            .status();
        if !ready.is_ok_and(|v| v.success()) {
            eprintln!("无法准备中文游戏资源");
            return;
        }
        options.data_dir = Some(".dev/play/base".into());
    }
    hero_game::app::run(options).await;
}
