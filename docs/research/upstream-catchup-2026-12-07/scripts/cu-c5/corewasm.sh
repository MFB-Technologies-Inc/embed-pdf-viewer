#!/usr/bin/env bash
# CU-C5 (2026-12-07), new, the core-wasm rows of scripts/cu-c3/wasm.sh only: the epdf-web payload
# rebuilt for core-wasm after the Rust change, then core-wasm vitest and test:gc. The wasm32-eh
# runtime payload is the one CU-C3 built (15ef16e5f); nothing in it changed.
# usage: corewasm.sh <checkout> <label>
set -uo pipefail
W=$1; OUT=/workspaces/logs/CU-C5/$2
mkdir -p "$OUT"; : > "$OUT/wasm.all"
cd "$W" || exit 2
T=${T:-/workspaces/target}
ln -sfn "$T" "$W/target"
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN=""
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
export CARGO_TARGET_DIR=$T CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; local e=$?; echo "$name exit=$e" | tee -a "$OUT/wasm.all"; return $e; }
git rev-parse HEAD > "$OUT/head.txt"
row build-wasm pnpm --filter @embedpdf/core-wasm run build:wasm
(cd packages/core-wasm && row core-wasm-vitest npx vitest run)
(cd packages/core-wasm && row core-wasm-gc npx vitest run -c vitest.gc.config.ts)
echo WASM DONE
