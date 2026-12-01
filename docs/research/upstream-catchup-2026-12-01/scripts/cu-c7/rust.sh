#!/usr/bin/env bash
# 2026-12-01 (CU-C7). usage: rust.sh <label>   in the arm64 container, on /workspaces/wt/CU-C7.
# The Rust rows for the crates this job touched: fmt and clippy, the touched crates with their
# uniffi features, the epdf-web wasm tests, then `cargo test --workspace --no-fail-fast`.
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-01/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
OUT=$L/rust-$1; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; start $(date -u +%FT%TZ)" >> "$R"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
count() { grep -E "^test result:" "$OUT/$1.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "  '"$1"': passed=" p " failed=" f " ignored=" i}' >> "$R"; }
row fmt cargo +1.100.0 fmt --check -p epdf-plugin-form -p epdf-viewer-host -p epdf-web
row clippy cargo clippy --all-targets -p epdf-plugin-form -p epdf-viewer-host --features epdf-plugin-form/uniffi -- -D warnings
row touched cargo test --no-fail-fast -p epdf-plugin-form -p epdf-viewer-host -p epdf-ffi --features epdf-plugin-form/uniffi; count touched
row epdf-web env CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'; count epdf-web
row workspace cargo test --workspace --no-fail-fast; count workspace
echo "end $(date -u +%FT%TZ)" >> "$R"; echo RUSTDONE >> "$R"
