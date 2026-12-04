#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked -p thikana-wasm --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir deploy/cloudflare/generated target/wasm32-unknown-unknown/release/thikana_wasm.wasm
cp models/Thikana-Base-v3.int8 deploy/cloudflare/model.bin
