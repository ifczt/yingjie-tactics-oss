#!/bin/bash
set -euo pipefail
cd -- "$(dirname "$0")/.."
case "$(uname -m)" in
    arm64) arch=aarch64 ;;
    x86_64) arch=x86_64 ;;
    *) echo '仅适用于 Apple Silicon 或 Intel Mac'; exit 1 ;;
esac
export CARGO_HOME="$PWD/.dev/cargo" RUSTUP_HOME="$PWD/.dev/rustup"
mkdir -p .dev
cd .dev
url="https://static.rust-lang.org/rustup/dist/$arch-apple-darwin/rustup-init"
curl -fsSL --retry 2 "$url" -o rustup-init
curl -fsSL --retry 2 "$url.sha256" | shasum -a 256 -c -
chmod +x rustup-init
./rustup-init -y --profile minimal --no-modify-path
