#!/bin/sh
# Runs every check that CI runs. Needs Rust, Node and Python 3.11 or later.
# Python tools go into .venv, never into the Python you already have.
set -eu
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked --package timbrel-wasm --package timbrel-notes-wasm --package timbrel-musicxml-wasm --target wasm32-unknown-unknown -- -D warnings
cargo test --locked --package timbrel --package timbrel-notes --package timbrel-musicxml
# Each part of the engine has to build without the others. The tests need all of them.
for parts in "" echo scenes noises weather animals music instruments; do
  cargo clippy --locked --package timbrel --no-default-features --features "$parts" -- -D warnings
done

./scripts/build-web.sh
./scripts/build-small.sh
(cd web && node --test)

[ -d .venv ] || python3 -m venv .venv
tools=.venv/bin
[ -d .venv/Scripts ] && tools=.venv/Scripts # Windows
"$tools/python" -m pip install --quiet --upgrade pip
"$tools/python" -m pip install --quiet . --group dev
"$tools/ruff" format --check .
"$tools/ruff" check .
"$tools/mypy" --python-executable "$tools/python"
"$tools/pytest"
