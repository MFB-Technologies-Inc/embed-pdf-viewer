#!/usr/bin/env bash
# CU-C7 (2026-12-14): copied from 2026-12-07 cu-c6/ui.sh, logs under CU-C7; the checks are this job's two (ui-checks.mjs).
# CU-C6 (2026-12-07): copied from 2026-12-01 cu-c6b/ui.sh, logs under CU-C6; the checks are this run's four (ui-checks.mjs).
# CU-C6b (2026-12-01), from 2026-11-30 cu-c7/ui.sh: logs under CU-C6b.
# CU-C7 (2026-11-30), new. The Rust viewer rows and the five UI checks.
# usage: ui.sh <checkout> <label> [parts]   parts: bundle eval checks (default all)
#   bundle: packages/rust-viewer-bundle `build:all` (the eval app's bootstrap, the signature
#           fonts, core-wasm's build:wasm, the bundle) and `typecheck`.
#   eval:   the examples/rust-kernel-eval app built with `vite build`.
#   checks: the fixtures (fixtures.mts), the app served by `vite preview` on 5251, and
#           ui-checks.mjs in headless Chromium; PNGs and ui-checks.json in <log>/checks.
# PAYLOAD=<dir> puts that PDFium wasm32 lib (wasm.sh's rust-core-lib, say) in
# packages/engine/runtime/npm/wasm32/lib for the eval build and restores the checkout's after.
# <checkout>/target is a symlink to T, as in wasm.sh: build.sh reads <repo>/target.
set -uo pipefail
W=$1; LB=$2; shift 2; PARTS="${*:-bundle eval checks}"
OUT=/workspaces/logs/CU-C7/$LB; mkdir -p "$OUT"
S=$(cd "$(dirname "$0")" && pwd)
T=${T:-/workspaces/target}
cd "$W" || exit 2
ln -sfn "$T" "$W/target"
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN=""
export CARGO_TARGET_DIR=$T CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0
git rev-parse HEAD > "$OUT/head.txt"
row() { local name=$1; shift; "$@" > "$OUT/$name.log" 2>&1; local e=$?; echo "$name exit=$e" | tee -a "$OUT/ui.all"; return $e; }
LIB=packages/engine/runtime/npm/wasm32/lib
for p in $PARTS; do case $p in
bundle)
  row bundle-build-all pnpm --filter ./packages/rust-viewer-bundle run build:all
  row bundle-typecheck pnpm --filter ./packages/rust-viewer-bundle run typecheck ;;
eval)
  if [[ -n ${PAYLOAD:-} ]]; then
    rm -rf "$OUT/prep-lib"; cp -a "$LIB" "$OUT/prep-lib"; rm -rf "$LIB"; cp -a "$PAYLOAD" "$LIB"
    echo "payload: $PAYLOAD" > "$OUT/payload.txt"
  fi
  row eval-build pnpm --filter @embedpdf/example-rust-kernel-eval exec vite build
  if [[ -n ${PAYLOAD:-} ]]; then rm -rf "$LIB"; cp -a "$OUT/prep-lib" "$LIB"; fi ;;
checks)
  (cd tooling/plugin-conformance && node --import=tsx --conditions=development "$S/fixtures.mts" "$W" "$OUT/fixtures") > "$OUT/fixtures.log" 2>&1
  (cd examples/rust-kernel-eval && exec pnpm exec vite preview --host 127.0.0.1 --port 5251 --strictPort) > "$OUT/preview.log" 2>&1 &
  SERVER=$!
  for _ in $(seq 60); do curl -sf http://127.0.0.1:5251/ > /dev/null && break; sleep 1; done
  row ui-checks node "$S/ui-checks.mjs" "$W" "$OUT/fixtures" "$OUT/checks" http://127.0.0.1:5251
  tail -6 "$OUT/ui-checks.log"
  pkill -P $SERVER; kill $SERVER 2> /dev/null; wait $SERVER 2> /dev/null ;;
esac; done
echo UI DONE
