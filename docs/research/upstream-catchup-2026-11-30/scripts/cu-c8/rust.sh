#!/usr/bin/env bash
# 2026-11-30 (CU-C8), from ../../../upstream-catchup-2026-11-27/scripts/cu-c8/. usage: [W=<checkout>] [T=<target>] rust.sh <label> [rows]
# The Rust rows of this job: fmt and clippy (with 1.100.0: the pinned 1.100.1 has neither, as in CU-C6b), clippy and tests of the crates the job touches, with their
# uniffi features, and the epdf-web wasm tests. ROWS picks rows: fmt clippy test ws web.
# Each row's exit code goes to /workspaces/logs/CU-C8/<label>/rust.all.
set -uo pipefail
LABEL=$1; ROWS="${2:-fmt clippy test web}"; source /workspaces/scripts/cu-c8/env.sh "${W:-/workspaces/wt/CU-C8}"
OUT=$L/$LABEL; mkdir -p "$OUT"; : > "$OUT/rust.all"
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; target $CARGO_TARGET_DIR; rows $ROWS; start $(date -u +%FT%TZ)" >> "$OUT/rust.all"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$OUT/rust.all"; }
P="-p epdf-ffi -p epdf-plugin-form -p epdf-plugin-annotation -p epdf-viewer-host"
F="--features epdf-plugin-form/uniffi,epdf-plugin-annotation/uniffi"
for r in $ROWS; do case $r in
  fmt) row fmt cargo +1.100.0 fmt --check -p epdf-ffi -p epdf-plugin-form -p epdf-plugin-annotation -p epdf-viewer-host -p epdf-web ;;
  clippy) row clippy cargo +1.100.0 clippy --locked $P $F --all-targets ;;
  test)
    row test cargo test --locked --no-fail-fast $P $F
    grep -E "^test result" "$OUT/test.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "tests passed=" p " failed=" f " ignored=" i}' >> "$OUT/rust.all" ;;
  ws)
    row ws cargo test --workspace --locked --no-fail-fast
    grep -E "^test result" "$OUT/ws.log" | awk '{p+=$4; f+=$6; i+=$8} END {print "workspace passed=" p " failed=" f " ignored=" i}' >> "$OUT/rust.all" ;;
  web)
    row epdf-web env CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test --no-fail-fast -p epdf-web --target wasm32-unknown-unknown --test '*'
    grep -E "^test result" "$OUT/epdf-web.log" | awk '{p+=$4; f+=$6; n+=1} END {print "epdf-web passed=" p " failed=" f " binaries=" n}' >> "$OUT/rust.all" ;;
esac; done
echo "end $(date -u +%FT%TZ)" >> "$OUT/rust.all"; echo RUSTDONE >> "$OUT/rust.all"
