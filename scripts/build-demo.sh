#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p docs/demo
cp deploy/cloudflare/generated/thikana_wasm.js deploy/cloudflare/generated/thikana_wasm_bg.wasm docs/demo/
cp deploy/cloudflare/model.bin docs/demo/model.bin
