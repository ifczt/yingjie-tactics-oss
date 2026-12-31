"""Windows development entry point. Run via dev-windows.cmd from the project root."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

import prepare

ROOT = prepare.ROOT
PACK = ".dev/play/base"


def materialize(source, destination):
    """Keep source files independent. Reuse data inside the generated cache only."""
    src, dst = Path(source), Path(destination)
    if src.is_dir():
        shutil.copytree(src, dst, dirs_exist_ok=True, copy_function=materialize)
        return dst
    dst.parent.mkdir(parents=True, exist_ok=True)
    if dst.is_symlink() or dst.is_file():
        dst.unlink()
    if prepare.DATA in src.parents and prepare.DEV in dst.parents:
        try:
            os.link(src, dst)
            return dst
        except OSError:
            pass  # The volume may not support hard links.
    return shutil.copyfile(src, dst)


def build(command):
    # cargo run adds native dependency directories to PATH. A directly launched
    # GNU binary needs the matching loader from that exact build beside it.
    result = subprocess.run(["cargo", *command, "--message-format=json-render-diagnostics"],
                            stdout=subprocess.PIPE, encoding="utf-8")
    if result.returncode:
        return result.returncode
    loader = exe = None
    for line in result.stdout.splitlines():
        message = json.loads(line)
        if message["reason"] == "build-script-executed":
            for path in message["linked_paths"]:
                candidate = Path(path.removeprefix("native=")) / "WebView2Loader.dll"
                if candidate.is_file():
                    loader = candidate
        if message["reason"] == "compiler-artifact" and message["target"]["name"] == "eiketsuden":
            exe = message["executable"]
    if loader and exe:
        shutil.copy2(loader, Path(exe).parent)
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", nargs="?", default="run",
                        choices=("run", "silent", "prepare", "check", "build", "test", "smoke"))
    mode = parser.parse_args().mode
    os.chdir(ROOT)
    mingw = ROOT / ".dev/win64/llvm-mingw/bin"
    if (mingw / "dlltool.exe").is_file():
        os.environ["PATH"] = str(mingw) + os.pathsep + os.environ.get("PATH", "")
    if mode != "prepare" and not shutil.which("cargo"):
        # A terminal opened before rustup was installed can still launch the game.
        cargo_bin = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "bin"
        if not (cargo_bin / "cargo.exe").is_file():
            sys.exit("Cargo not found. Install Rust stable and reopen the terminal.")
        os.environ["PATH"] = str(cargo_bin) + os.pathsep + os.environ.get("PATH", "")
    os.environ.pop("SHIN_BUNDLE", None)
    os.environ["SHIN_FONT"] = str(ROOT / "资源/字体/NotoSansSC-Medium.ttf")
    # Reuse dev/prepare.py without requiring symlink privileges or a macOS font.
    prepare.link = materialize
    print("Preparing Chinese game data...", flush=True)
    prepare.prepare()
    for key in ("base/pack.toml", "core/pack.toml", "base/fonts/Galmuri11.ttf",
                "base/models.json", "base/dramas/original_battles.drama",
                "base/gfx/smith/forge/227.png", "base/bgm/title.ogg", "base/ink/stage.html"):
        if not (prepare.DEV / "play" / key).is_file():
            sys.exit("Missing asset: " + key)
    print("Data ready: " + PACK, flush=True)
    if mode == "prepare":
        return 0
    if mode == "smoke":
        os.environ["SHIN_DEV_SMOKE"] = str(ROOT / "artifacts/preview")
        mode = "run"
    if "SHIN_DEV_SMOKE" in os.environ:
        # Scripted play writes autosaves and quicksaves. Keep real progress intact.
        os.environ["APPDATA"] = str(prepare.DEV / "test-home")
    commands = {
        "run": ["run", "--locked", "-p", "hero-game", "--bin", "eiketsuden", "--", "--data", PACK],
        "silent": ["run", "--locked", "-p", "hero-game", "--bin", "eiketsuden",
                   "--no-default-features", "--", "--data", PACK],
        "check": ["run", "--locked", "-p", "hero-tools", "--", "validate", PACK],
        "build": ["build", "--locked", "--workspace"],
        "test": ["test", "--locked", "--workspace", "--no-fail-fast"],
    }
    if mode == "build":
        return build(commands[mode])
    return subprocess.call(["cargo", *commands[mode]])


if __name__ == "__main__":
    sys.exit(main())
