#!/usr/bin/env bash
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/rust.sh with this job's crates.
# usage: rust.sh <label>   in the arm64 container, on /workspaces/wt/CU-C7.
# fmt and clippy on the touched crates, their tests with the uniffi feature, then
# `cargo test --workspace --no-fail-fast` and `cargo clippy --workspace --all-targets`.
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
OUT=$L/rust-$1; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; start $(date -u +%FT%TZ)" >> "$R"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
count() { grep -E "^test result:" "$OUT/$1.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "  '"$1"': passed=" p " failed=" f " ignored=" i}' >> "$R"; }
row fmt cargo +1.100.0 fmt --check -p epdf-plugin-signature -p epdf-viewer-host
row clippy cargo clippy --all-targets -p epdf-plugin-signature -p epdf-viewer-host --features epdf-plugin-signature/uniffi -- -D warnings
row touched cargo test --no-fail-fast -p epdf-plugin-signature -p epdf-viewer-host --features epdf-plugin-signature/uniffi; count touched
row workspace cargo test --workspace --no-fail-fast; count workspace
row clippy-workspace cargo clippy --workspace --all-targets; grep -cE "^(warning|error)(\[|:)" "$OUT/clippy-workspace.log" | sed 's/^/  clippy-workspace diagnostics lines: /' >> "$R"
echo "end $(date -u +%FT%TZ)" >> "$R"; echo RUSTDONE >> "$R"
