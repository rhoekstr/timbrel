#!/bin/sh
# Builds the web engine and puts everything a page needs in web/dist.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --profile web --package timbrel-wasm --target wasm32-unknown-unknown
rm -rf web/dist
mkdir -p web/dist/sounds
cp web/*.html web/*.js web/*.css web/*.svg web/*.jpg web/*.png tests/golden/*.json web/dist/
cp crates/timbrel/sounds/*.json docs/sounds/small_organ.json web/dist/sounds/
cp target/wasm32-unknown-unknown/web/timbrel_wasm.wasm web/dist/timbrel.wasm
printf 'web/dist/timbrel.wasm: %s bytes, %s compressed\n' \
  "$(wc -c < web/dist/timbrel.wasm | tr -d ' ')" "$(gzip -9c web/dist/timbrel.wasm | wc -c | tr -d ' ')"
