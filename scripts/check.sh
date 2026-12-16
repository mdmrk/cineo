#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
workspace=(--workspace --locked)
[[ $(uname -s) == Linux ]] || workspace+=(--exclude cineo-android)
set -x
cargo fmt --all --check
cargo clippy "${workspace[@]}" --all-targets -- -D warnings
cargo test "${workspace[@]}"
[[ $(uname -s) == Linux && ${1:-} != --quick ]] || exit 0
cargo test -p cineo-player --locked -- --ignored
cargo test -p cineo-android --features play --locked the_play
cargo clippy -p cineo-sync-server --lib --bins --target wasm32-unknown-unknown --locked -- -D warnings
cargo deny --config .config/deny.toml check
scripts/release.sh notes
scripts/release.sh key
