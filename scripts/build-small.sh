#!/bin/sh
# Builds the web engine with only some of its parts, for a page that needs a few sounds of weather and water.
# Change the features, layers and sounds to suit yours. The help of the timbrel crate lists them.
# Then use the result in place of timbrel.wasm.
set -eu
cd "$(dirname "$0")/.."
export TIMBREL_LAYERS=4 TIMBREL_SOUNDS=6
cargo build --locked --profile small --package timbrel-wasm --target wasm32-unknown-unknown \
  --no-default-features --features weather
cp target/wasm32-unknown-unknown/small/timbrel_wasm.wasm target/timbrel-small.wasm
printf 'target/timbrel-small.wasm: %s bytes, %s compressed\n' \
  "$(wc -c < target/timbrel-small.wasm | tr -d ' ')" \
  "$(gzip -9c target/timbrel-small.wasm | wc -c | tr -d ' ')"
