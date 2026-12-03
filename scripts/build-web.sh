#!/usr/bin/env sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --lib -p pethealth-web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir target/web \
    target/wasm32-unknown-unknown/release/pethealth_web.wasm
