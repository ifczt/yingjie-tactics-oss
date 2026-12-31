//! Build script: WebAssembly link settings and the Windows executable icon.
//!
//! macroquad's web dependencies (`quad-snd`, `sapp-jsutils`) declare their JavaScript functions
//! in plain `extern "C"` blocks and rely on the linker leaving them as imports from the `env`
//! module, which `web/mq_js_bundle.js` provides at load time. Current Rust toolchains no longer
//! pass `--allow-undefined` to `rust-lld` for `wasm32-unknown-unknown` by default, so the game
//! binary asks for it explicitly. Native builds are unaffected.
//!
//! On Windows the executable carries `icon/eiketsuden.ico` as its icon resource, which Explorer,
//! shortcuts and the taskbar show (the window icon itself is set at start-up, `main.rs`). The
//! icon is exported by `dev/build-icon.sh`.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rustc-check-cfg=cfg(shin_bundle)");
    println!("cargo:rustc-check-cfg=cfg(ink_webview)");
    println!("cargo:rerun-if-env-changed=SHIN_BUNDLE");
    if let Some(file) = std::env::var_os("SHIN_BUNDLE") {
        embed_pack(std::path::Path::new(&file));
    } else if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // The single-file build has no stage.html on disk and must not import a loader DLL.
        println!("cargo:rustc-cfg=ink_webview");
    }
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        use std::process::Command;
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let obj = out.join("ink.o");
        let cpu = if arch == "aarch64" { "arm64" } else { "x86_64" };
        println!("cargo:rerun-if-changed=ink/host.m");
        assert!(Command::new("clang")
            .args([
                "-fobjc-arc",
                "-arch",
                cpu,
                "-mmacosx-version-min=11.0",
                "-c",
                "ink/host.m",
                "-o"
            ])
            .arg(&obj)
            .status()
            .unwrap()
            .success());
        assert!(Command::new("ar")
            .arg("rcs")
            .arg(out.join("libink.a"))
            .arg(obj)
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-search=native={}", out.display());
        println!("cargo:rustc-link-lib=static=ink");
        println!("cargo:rustc-link-lib=framework=WebKit");
        println!("cargo:rustc-link-lib=framework=Cocoa");
    }
    if arch == "wasm32" {
        println!("cargo:rustc-link-arg-bins=--allow-undefined");
    }
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=icon/eiketsuden.ico");
        println!("cargo:rerun-if-changed=windows.manifest");
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon("icon/eiketsuden.ico")
            .set_manifest_file("windows.manifest")
            .set("FileDescription", "Eiketsuden Reloaded")
            .set("ProductName", "Eiketsuden Reloaded");
        if let Err(e) = resource.compile() {
            panic!("cannot embed icon/eiketsuden.ico into the executable: {e}");
        }
    }
}

// Link the large, read-only pack once, without putting its contents through Rust LTO.
// The macOS version exercises the same archive in the native smoke test.
fn embed_pack(path: &std::path::Path) {
    use std::{env, fs, path::PathBuf, process::Command};
    let (cc, section, symbol) = match env::var("TARGET").unwrap().as_str() {
        "x86_64-pc-windows-gnullvm" => (
            "x86_64-w64-mingw32-clang",
            ".section .game,\"dr\"",
            "shin_data",
        ),
        "aarch64-apple-darwin" | "x86_64-apple-darwin" => {
            ("clang", ".section __TEXT,__game", "_shin_data")
        }
        other => panic!("unsupported bundled target {other}"),
    };
    assert!(path.is_absolute());
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let obj = out.join("game.o");
    let src = out.join("game.s");
    println!("cargo:rerun-if-changed={}", path.display());
    fs::write(
        &src,
        format!("{section}\n.globl {symbol}\n{symbol}:\n.incbin \"game.bin\"\n"),
    )
    .unwrap();
    assert!(Command::new(cc)
        .current_dir(path)
        .arg("-c")
        .arg(src)
        .arg("-o")
        .arg(&obj)
        .status()
        .unwrap()
        .success());
    fs::write(
        out.join("game_size.rs"),
        fs::metadata(path.join("game.bin"))
            .unwrap()
            .len()
            .to_string(),
    )
    .unwrap();
    println!("cargo:rustc-link-arg-bin=eiketsuden={}", obj.display());
    if env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows" {
        println!(
            "cargo:rustc-link-arg-bin=eiketsuden={}",
            path.join("icon.o").display()
        );
        println!("cargo:rustc-link-arg-bin=eiketsuden=-Wl,--stack,8388608");
    }
    println!("cargo:rustc-cfg=shin_bundle");
}
