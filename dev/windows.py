"""在 Mac 上生成独立运行的 Windows x64 中文版。入口为 ./dev.sh windows。"""
import hashlib
import json
import mmap
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[1]
PLAY = ROOT / ".dev/play"
WORK = ROOT / ".dev/win64"
BUNDLE = WORK / "bundle"
FONT = ROOT / "资源/字体/NotoSansSC-Medium.ttf"
TARGET = "x86_64-pc-windows-gnullvm"


def files():
    # 按游戏实际访问的路径收录父包和主线，跟随开发目录里的相对链接。
    for pack in ("base", "core"):
        for directory, dirs, names in os.walk(PLAY / pack, followlinks=True):
            folder = Path(directory)
            # 水墨页面由 macOS WebKit 执行，原生单挑从剧本、立绘、背景和内建记录播放。
            if folder == PLAY / "base":
                dirs.remove("ink")
            dirs.sort()
            for name in sorted(names):
                if name.startswith(".") or name == "Thumbs.db":
                    continue
                file = folder / name
                key = file.relative_to(PLAY).as_posix()
                if key in ("base/fonts/Galmuri9.ttf", "base/fonts/Galmuri11.ttf"):
                    file = FONT
                file = file.resolve(strict=True)
                if not file.is_relative_to(ROOT):
                    raise ValueError(f"外部资源不能打包 {file}")
                yield key, file
    yield "base/fonts/OFL-NotoSansSC.txt", FONT.with_name("OFL-NotoSansSC.txt")
    for file in [ROOT / "LICENSE", ROOT / "CREDITS.md", *(ROOT / "授权说明").rglob("*")]:
        if file.is_file() and file.suffix != ".icns" and not file.name.startswith("."):
            yield "licenses/" + file.relative_to(ROOT).as_posix(), file


def archive():
    # 每份图像或声音只保留一份，别名和父包中的相同资源复用字节区间。
    BUNDLE.mkdir(exist_ok=True, parents=True)
    index = {}
    locations = {}
    tmp = BUNDLE / "pending.bin"
    with tmp.open("wb") as out:
        for key, src in files():
            if src not in locations:
                start = out.tell()
                with src.open("rb") as source:
                    shutil.copyfileobj(source, out)
                locations[src] = [start, out.tell()]
            index[key] = locations[src]
        for key in ("base/pack.toml", "core/pack.toml", "base/models.json",
                    "base/gfx/ui/title.png", "base/gfx/smith/forge/227.png",
                    "base/fonts/Galmuri11.ttf", "base/fonts/Galmuri9.ttf",
                    "base/bgm/title.ogg", "base/dramas/original_battles.drama"):
            if key not in index:
                raise ValueError(f"缺少资源 {key}")
        manifest = json.dumps(index, separators=(",", ":"), sort_keys=True).encode()
        out.write(manifest)
        out.write(struct.pack("<I", len(manifest)))
    tmp.replace(BUNDLE / "game.bin")
    print(f"内嵌 {len(index)} 条资源路径，共 {len(locations)} 份文件", flush=True)


def checksum(file):
    digest = hashlib.sha256()
    with file.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verify_resources(exe):
    # 在最终 PE 中核实中文版本信息和整个资源段，可发现编码错误及链接时的资源丢失。
    with exe.open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as image:
        pe = struct.unpack_from("<I", image, 0x3c)[0]
        count, opt_size = struct.unpack_from("<H12xH", image, pe + 6)
        sections = {}
        for i in range(count):
            offset = pe + 24 + opt_size + i * 40
            name, size, start = struct.unpack_from("<8sI8xI", image, offset)
            sections[name.rstrip(b"\0")] = (start, size)
        start, size = sections[b".rsrc"]
        if "新英杰传 · 高清中文版".encode("utf-16-le") not in image[start:start+size]:
            raise ValueError("中文版本信息丢失")
        if (ROOT / "crates/hero-game/windows.manifest").read_bytes() not in image[start:start+size]:
            raise ValueError("缺少高 DPI 显示配置")
        start, size = sections[b".game"]
        if hashlib.sha256(memoryview(image)[start:start+size]).hexdigest() != checksum(BUNDLE / "game.bin"):
            raise ValueError("内嵌资源与原始数据不一致")


def export():
    os.chdir(ROOT)
    os.environ["PATH"] += os.pathsep + str(WORK / "llvm-mingw/bin")
    if not shutil.which("x86_64-w64-mingw32-clang"):
        raise SystemExit("缺少 LLVM-MinGW，请加入 PATH 或解压到 .dev/win64/llvm-mingw")
    archive()
    version = re.search(r'^version = "(\d+\.\d+\.\d+)"', (ROOT / "Cargo.toml").read_text(), re.M)[1]
    rc = (ROOT / "dev/windows.rc").read_text().replace("GAME_VERSION_STR", f'"{version}"')
    (BUNDLE / "game.rc").write_text(rc.replace("GAME_VERSION", version.replace(".", ",") + ",0"))
    subprocess.run(["x86_64-w64-mingw32-windres", "--codepage=65001", "--language=0x0804",
                    "-O", "coff", BUNDLE / "game.rc", BUNDLE / "icon.o"], check=True)
    env = dict(os.environ, SHIN_BUNDLE=str(BUNDLE),
               CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_LINKER="x86_64-w64-mingw32-clang",
               CARGO_TARGET_X86_64_PC_WINDOWS_GNULLVM_RUSTFLAGS="-C link-arg=-static -C strip=symbols")
    subprocess.run(["cargo", "build", "--release", "--locked", "--target", TARGET,
                    "-p", "hero-game", "--bin", "eiketsuden"], env=env, check=True)
    exe = ROOT / "target" / TARGET / "release/eiketsuden.exe"
    report = subprocess.check_output(["llvm-objdump", "-p", exe], text=True)
    if "(Windows GUI)" not in report or "coff-x86-64" not in report:
        raise ValueError("不是 Windows 64 位图形程序")
    libs = re.findall(r"DLL Name: (.+)", report)
    print("运行库", ", ".join(libs))
    if any(re.match(r"lib(gcc|unwind|winpthread|stdc\+\+)", name, re.I) for name in libs):
        raise ValueError("发现未静态链接的运行库")
    output = ROOT / "artifacts/新英杰传-Windows-x64.exe"
    pending = output.with_suffix(".partial")
    shutil.copyfile(exe, pending)
    verify_resources(pending)
    digest = checksum(pending)
    if checksum(exe) != digest:
        raise ValueError("导出文件校验失败")
    pending.replace(output)
    output.with_suffix(".sha256").write_text(f"{digest}  {output.name}\n")
    print(output)


if __name__ == "__main__":
    export()
