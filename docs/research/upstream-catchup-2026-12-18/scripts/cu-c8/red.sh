#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/red.sh, unchanged but for this line.
# CU-C8 (2026-12-18): paths moved to this run (main clone /workspaces/embed-pdf-viewer, linux-arm64,
# logs in /workspaces/logs/CU-C8-1218, the clone's own target/).
# CU-C8 (2026-12-14): one mutant's RED run (mutate.py), then its files restored.
# usage: red.sh <mutant> <step>   in the container, on /workspaces/wt/CU-C8; logs in
# /workspaces/logs/CU-C8/red-<mutant>-<step>/. Steps: rust (the viewer-host sync tests),
# browser (build:wasm, then core-wasm's document-sync.test.ts), kotlin and dotnet (the wrapper
# test classes, through kotlin-tests.sh and dotnet-tests.sh).
set -uo pipefail
M=$1; STEP=$2; W=/workspaces/embed-pdf-viewer; S=$W/docs/research/upstream-catchup-2026-12-18/scripts/cu-c8
OUT=/workspaces/logs/CU-C8-1218/red-$M-$STEP; mkdir -p "$OUT"
cd "$W" || exit 2
FILE=$(python3 "$S/mutate.py" "$W" "$M" | sed 's/^[^:]*: //') || exit 3
# shellcheck disable=SC2064,SC2086 # a mutant can name several files, none with a space
trap 'git -C "$W" checkout -- $FILE; git -C "$W" status --short -- $FILE' EXIT
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN="" TZ=UTC
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-arm64/lib
export CARGO_TARGET_DIR=${T:-$W/target} CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
case $STEP in
  rust) cargo test -p epdf-viewer-host --no-fail-fast --lib --test sync > "$OUT/test.log" 2>&1; echo "exit=$?" ;;
  browser)
    pnpm --filter @embedpdf/core-wasm run build:wasm > "$OUT/build.log" 2>&1; echo "build exit=$?"
    (cd packages/core-wasm && timeout 600 npx vitest run test/document-sync.test.ts) > "$OUT/test.log" 2>&1; echo "exit=$?" ;;
  kotlin) bash "$S/kotlin-tests.sh" "$W" "red-$M" com.embedpdf.SyncTest; cat "/workspaces/logs/CU-C8/kotlin-tdd-red-$M/summary.txt" ;;
  dotnet) bash "$S/dotnet-tests.sh" "red-$M"; cat "/workspaces/logs/CU-C8/dotnet-tdd-red-$M/summary.txt" ;;
esac | tee "$OUT/summary.txt"
sed 's/\x1b\[[0-9;]*m//g' "$OUT/test.log" 2>/dev/null | grep -E "^test .* FAILED$|^test result|panicked at|✓|×|→|Tests  " | head -40 | tee -a "$OUT/summary.txt"
