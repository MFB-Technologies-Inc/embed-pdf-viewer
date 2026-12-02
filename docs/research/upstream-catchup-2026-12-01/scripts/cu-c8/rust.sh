#!/usr/bin/env bash
# 2026-12-01 (CU-C8), from ../cu-c7/rust.sh. usage: rust.sh <label> [workspace]
# in the arm64 container, on /workspaces/wt/CU-C8. The Rust rows for the crates this job touched
# (the signature plugin's uniffi finish, the form plugin's FormField::from_json): fmt and clippy,
# the touched crates with their uniffi features, then, with a second argument,
# `cargo test --workspace --no-fail-fast`.
set -uo pipefail
source /workspaces/wt/CU-C8/docs/research/upstream-catchup-2026-12-01/scripts/cu-c8/env-c8.sh /workspaces/wt/CU-C8
OUT=$L/rust-$1; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; start $(date -u +%FT%TZ)" >> "$R"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
count() { grep -E "^test result:" "$OUT/$1.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "  '"$1"': passed=" p " failed=" f " ignored=" i}' >> "$R"; }
row fmt cargo +1.100.0 fmt --check -p epdf-plugin-form -p epdf-plugin-signature -p epdf-viewer-host
row clippy cargo +1.100.0 clippy --all-targets -p epdf-plugin-form -p epdf-plugin-signature -p epdf-viewer-host --features epdf-plugin-signature/uniffi,epdf-plugin-form/uniffi -- -D warnings
row touched cargo test --no-fail-fast -p epdf-plugin-form -p epdf-plugin-signature -p epdf-viewer-host -p epdf-ffi --features epdf-plugin-signature/uniffi,epdf-plugin-form/uniffi; count touched
if [[ -n "${2:-}" ]]; then row workspace cargo test --workspace --no-fail-fast; count workspace; fi
echo "end $(date -u +%FT%TZ)" >> "$R"; echo RUSTDONE >> "$R"
