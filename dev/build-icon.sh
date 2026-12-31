#!/bin/bash
# 在 macOS 上从启动图原画导出不同尺寸的图标，游戏运行时无需 ffmpeg。
set -euo pipefail
cd -- "$(dirname "$0")/.."
src="$PWD/资源/启动图标/金盔红缨.png"
out="$PWD/crates/hero-game/icon"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
icons="$tmp/game.iconset"
mkdir "$icons"
for n in 16 32 128 256 512; do
    sips -z "$n" "$n" "$src" --out "$icons/icon_${n}x${n}.png" >/dev/null
    sips -z $((n*2)) $((n*2)) "$src" --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$out/新英杰传.icns"
cp "$icons/icon_256x256.png" "$out/icon_256.png"
for n in 16 32 64; do
    "${FFMPEG:-ffmpeg}" -v error -y -i "$src" -vf "scale=$n:$n:flags=lanczos" -pix_fmt rgba -f rawvideo "$out/icon_$n.rgba"
done
"${FFMPEG:-ffmpeg}" -v error -y -i "$out/icon_256.png" -c:v png -f ico "$out/eiketsuden.ico"
osascript -l JavaScript dev/launcher-icon.js "$out/新英杰传.icns" "$PWD/启动高清中文版.command"
