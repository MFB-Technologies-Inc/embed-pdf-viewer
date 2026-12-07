#!/usr/bin/env bash
# 2026-12-07 (CU-C7). usage: browser.sh <label> [rows]   in the arm64 container, on /workspaces/wt/CU-C7.
# The browser rows: CU-C6's Rust-core wasm32-eh payload (/workspaces/logs/CU-C6/wasm/rust-core-lib,
# the engine this tree builds: CU-C7 touches no engine source) as npm/wasm32/lib, epdf-web for
# core-wasm (build:wasm), then the rows asked for: `tdd` (the signature transport and room test
# files), `vitest` (all of core-wasm), `gc`, `typecheck`, `epdf-web` (the wasm-bindgen tests).
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-c7/env-c7.sh /workspaces/wt/CU-C7
LABEL=$1; ROWS=${2:-tdd}
OUT=$L/browser-$LABEL; mkdir -p "$OUT"; R=$OUT/summary.txt; : > "$R"
export CARGO_BUILD_JOBS=4
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; echo "$name exit=$?" >> "$R"; }
echo "checkout $(git rev-parse HEAD) $(git status --short -uno | wc -l) dirty; rows $ROWS; start $(date -u +%FT%TZ)" >> "$R"
LIB=packages/engine/runtime/npm/wasm32/lib
[[ -f $LIB/.cu-c6-rust-core ]] || { rm -rf "$LIB"; cp -a /workspaces/logs/CU-C6/wasm/rust-core-lib "$LIB"; touch "$LIB/.cu-c6-rust-core"; }
row build-wasm pnpm --filter @embedpdf/core-wasm run build:wasm
for r in $ROWS; do case $r in
  tdd) (cd packages/core-wasm && row tdd npx vitest run test/signature-transport.test.ts test/signature-room.test.ts)
       grep -E "Test Files|Tests |✓|×|FAIL" "$OUT/tdd.log" | grep -i -E "maxCmsBytes|Test Files|Tests |FAIL" | head -20 >> "$R" ;;
  vitest) (cd packages/core-wasm && row vitest npx vitest run); grep -E "Test Files|Tests " "$OUT/vitest.log" >> "$R" ;;
  gc) (cd packages/core-wasm && row gc npx vitest run -c vitest.gc.config.ts); grep -E "Test Files|Tests " "$OUT/gc.log" >> "$R" ;;
  typecheck) (cd packages/core-wasm && row typecheck pnpm run typecheck) ;;
  epdf-web) row epdf-web env CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'
            grep -E "^test result:" "$OUT/epdf-web.log" | awk '{p+=$4; f+=$6} END {print "  epdf-web: passed=" p " failed=" f " binaries=" NR}' >> "$R" ;;
esac; done
echo "end $(date -u +%FT%TZ)" >> "$R"; echo BRDONE >> "$R"
