#!/bin/sh
# Builds the web engine and puts everything a page needs in web/dist.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release --package timbrel-wasm --target wasm32-unknown-unknown
rm -rf web/dist
mkdir -p web/dist/mixer
cp web/*.html web/*.js web/*.css web/*.svg tests/golden/*.json web/dist/
cp target/wasm32-unknown-unknown/release/timbrel_wasm.wasm web/dist/timbrel.wasm
cp web/mixer/* web/dist/mixer/
node scripts/list-offline.mjs web/dist/mixer
printf 'web/dist/timbrel.wasm: %s bytes, %s compressed\n' \
  "$(wc -c < web/dist/timbrel.wasm | tr -d ' ')" "$(gzip -9c web/dist/timbrel.wasm | wc -c | tr -d ' ')"
