#!/bin/sh
# Builds the web engine and puts everything a page needs in web/dist.
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --profile web --package timbrel-wasm --package timbrel-notes-wasm \
  --package timbrel-musicxml-wasm --target wasm32-unknown-unknown
rm -rf web/dist
mkdir -p web/dist/sounds web/dist/songs
cp web/*.html web/*.js web/*.css web/*.svg web/*.jpg web/*.png tests/golden/*.json web/dist/
cp crates/timbrel/sounds/*.json web/dist/sounds/
cp crates/timbrel-notes/songs/*.json web/dist/songs/
cp target/wasm32-unknown-unknown/web/timbrel_wasm.wasm web/dist/timbrel.wasm
cp target/wasm32-unknown-unknown/web/timbrel_notes_wasm.wasm web/dist/notes.wasm
cp target/wasm32-unknown-unknown/web/timbrel_musicxml_wasm.wasm web/dist/musicxml.wasm
for module in timbrel notes musicxml; do
  printf 'web/dist/%s.wasm: %s bytes, %s compressed\n' "$module" \
    "$(wc -c < web/dist/$module.wasm | tr -d ' ')" "$(gzip -9c web/dist/$module.wasm | wc -c | tr -d ' ')"
done
