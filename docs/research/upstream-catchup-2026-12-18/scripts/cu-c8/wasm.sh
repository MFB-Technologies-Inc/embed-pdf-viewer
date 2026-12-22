#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/wasm.sh, unchanged but for this line.
# CU-C8 (2026-12-18): paths moved to this run (main clone /workspaces/embed-pdf-viewer, linux-arm64,
# logs in /workspaces/logs/CU-C8-1218, the clone's own target/).
# CU-C8 (2026-12-14), from ../cu-c7/wasm.sh, worktree and log dir changed.
# CU-C7 (2026-12-14), from 2026-12-07 cu-c6/wasm.sh, the rows that need wasm or the Node addon,
# without the payload builds (this job changes no runtime): the epdf-node release addon first,
# so packages/core-wasm/test/sync-mixed-peer.test.ts runs instead of skipping (EPDF_NODE_ADDON),
# then epdf-web for core-wasm, the whole core-wasm vitest suite, test:gc, typecheck, the epdf-web
# wasm tests, and the addon's own test. <checkout>/target is a symlink to T: the epdf-web build
# script and addon.mjs read <repo>/target.
# usage: wasm.sh <checkout> <label>   logs in /workspaces/logs/CU-C8-1218/<label>
set -uo pipefail
W=$1; LB=$2; OUT=/workspaces/logs/CU-C8-1218/$LB
mkdir -p "$OUT"; : > "$OUT/wasm.all"
cd "$W" || exit 2
T=${T:-$W/target}
[[ "$T" == "$W/target" ]] || ln -sfn "$T" "$W/target"
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN="" TZ=UTC
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
export LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-arm64/lib
export CARGO_TARGET_DIR=$T CARGO_BUILD_JOBS=6
export EPDF_NODE_ADDON=$T/release/libepdf_node.so
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; local e=$?; echo "$name exit=$e" | tee -a "$OUT/wasm.all"; return $e; }
git rev-parse HEAD > "$OUT/head.txt"
row addon-build cargo build -p epdf-node --release
row addon node crates/epdf-node/tests/addon.mjs
row build-wasm pnpm --filter @embedpdf/core-wasm run build:wasm
(cd packages/core-wasm && row core-wasm-vitest timeout 2400 npx vitest run)
sed 's/\x1b\[[0-9;]*m//g' "$OUT/core-wasm-vitest.log" | grep -E "^ +(Test Files|Tests) " | tee -a "$OUT/wasm.all"
sed 's/\x1b\[[0-9;]*m//g' "$OUT/core-wasm-vitest.log" | grep -E "sync-mixed-peer" | head -3 | tee -a "$OUT/wasm.all"
(cd packages/core-wasm && row core-wasm-gc timeout 1800 npx vitest run -c vitest.gc.config.ts)
sed 's/\x1b\[[0-9;]*m//g' "$OUT/core-wasm-gc.log" | grep -E "^ +Tests " | tee -a "$OUT/wasm.all"
(cd packages/core-wasm && row core-wasm-typecheck pnpm run typecheck)
row epdf-web env CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'
grep -E "^test result:" "$OUT/epdf-web.log" | awk '{p+=$4; f+=$6} END {print "epdf-web passed="p" failed="f" binaries="NR}' | tee -a "$OUT/wasm.all"
echo WASM DONE
