#!/usr/bin/env bash
# 2026-12-01 (final review fix wave), from ../cu-c8/rust.sh. usage: rust.sh <label> [rows]
# in the arm64 container, on /workspaces/wt/CU-C8. Rows: fmt, clippy, touched (the form and
# signature plugins with uniffi, epdf-viewer-host, epdf-ffi), wasm (the epdf-web wasm tests through
# wasm-bindgen-test-runner, or only the tests matching $WASM_FILTER), workspace.
set -uo pipefail
source /workspaces/wt/CU-C8/docs/research/upstream-catchup-2026-12-01/scripts/cu-c8/env-c8.sh /workspaces/wt/CU-C8
L=/workspaces/logs/final-fixes
OUT=$L/rust-$1; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
ROWS="${2:-fmt clippy touched wasm}"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; rows: $ROWS; start $(date -u +%FT%TZ)" >> "$R"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
count() { grep -E "^test result:" "$OUT/$1.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "  '"$1"': passed=" p " failed=" f " ignored=" i}' >> "$R"; }
for r in $ROWS; do case $r in
  fmt) row fmt cargo +1.100.0 fmt --check -p epdf-plugin-form -p epdf-plugin-signature -p epdf-viewer-host -p epdf-web ;;
  clippy) row clippy cargo +1.100.0 clippy --all-targets -p epdf-plugin-form -p epdf-plugin-signature -p epdf-viewer-host --features epdf-plugin-signature/uniffi,epdf-plugin-form/uniffi -- -D warnings ;;
  touched) row touched cargo test --no-fail-fast -p epdf-plugin-form -p epdf-plugin-signature -p epdf-viewer-host -p epdf-ffi --features epdf-plugin-signature/uniffi,epdf-plugin-form/uniffi; count touched ;;
  wasm) row wasm env CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*' -- ${WASM_FILTER:-}; count wasm ;;
  wasm-clippy) row wasm-clippy cargo +1.100.0 clippy --all-targets -p epdf-web --target wasm32-unknown-unknown -- -D warnings ;;
  workspace) row workspace cargo test --workspace --no-fail-fast; count workspace ;;
esac; done
echo "end $(date -u +%FT%TZ)" >> "$R"; echo RUSTDONE >> "$R"
