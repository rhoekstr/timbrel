#!/bin/sh
# Runs every check that CI runs. Needs Rust, Node and an active Python environment
# with the tools listed under "dev" in pyproject.toml, plus maturin.
set -eu
cd "$(dirname "$0")/.."

cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy --package timbrel-wasm --target wasm32-unknown-unknown -- -D warnings
cargo test --package timbrel

./scripts/build-web.sh
(cd web && node --test)

maturin develop --release
ruff format --check .
ruff check .
mypy
pytest
