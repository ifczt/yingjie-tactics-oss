#!/bin/bash
# EFFEKSEER points to the command-line editor. SDK must be the 1.80.8 C++ source package.
set -eu
cd "$(dirname "$0")/../.."
d="$PWD/.dev/efk"
sdk="${SDK:-$d/sdk/EffekseerForCpp1.80.8}"
"${CMAKE:-cmake}" -S "$sdk" -B "$d/build" -DCMAKE_BUILD_TYPE=Release -DBUILD_EXAMPLES=OFF -DBUILD_METAL=OFF
"${CMAKE:-cmake}" --build "$d/build" --target Effekseer -j 6
"${CXX:-c++}" -std=c++17 -O2 -I "$sdk/src/Effekseer" dev/effekseer/bake.cpp "$d/build/src/Effekseer/libEffekseer.a" -o "$d/bake"
python3 dev/effekseer/author.py
python3 dev/effekseer/awakening.py
python3 dev/effekseer/battle.py
