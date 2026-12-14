#!/usr/bin/env bash
# CU-C3 (2026-12-14), new.
# usage: settle.sh  CU-C2's three open items, in the container:
#  (2) the plugin vector generator at 237155ff0f (/workspaces/wt/base) on this amd64 container: which
#      files it rewrites, and whether the two float files match the merge's regenerated ones (regen2x.sh's second snapshot);
#  (1) and (3) the base's wasm32 payload rebuilt without the Rust core, as the merge's is, then the
#      TS suite at the base, lazy-features.test.ts three times at each commit, and the TS suite at
#      the merge a second time. The base gets its runtime-src (15ef16e5f, from /workspaces/runtime)
#      and FreeType first, which CU-C2's base prep lacked.
set -uo pipefail
L=/workspaces/logs/CU-C3/settle; mkdir -p $L
B=/workspaces/wt/base; M=/workspaces/wt/CU-C2; S=$(cd "$(dirname "$0")/.." && pwd)
export PATH="/workspaces/bin:$PATH" CI=true NPM_TOKEN="" CARGO_TARGET_DIR=/workspaces/target
F="tooling/plugin-conformance/vectors/core/annotation-geometry-basics.json.zst tooling/plugin-conformance/vectors/core/geometry-affine.json.zst"
echo "=== $(date +%T) base plugin vectors"
git -C $B rev-parse HEAD > $L/base-head.txt
(cd $B/tooling/plugin-conformance && TZ=UTC timeout 3600 pnpm -s run vectors) > $L/base-plugin-vectors.log 2>&1; echo "base vectors exit=$?" | tee $L/items.log
git -C $B status --short -- tooling/plugin-conformance > $L/base-plugin-vectors.status
git -C $B diff -- tooling/plugin-conformance/vectors > $L/base-plugin-vectors.diff
for f in $F; do echo "$(cd $B && sha256sum $f | cut -c1-16) base-regenerated $f"; echo "$(sha256sum /workspaces/logs/CU-C3/regen1/plug-snap-run2/${f#tooling/plugin-conformance/vectors/} | cut -c1-16) merge-regenerated $f"; echo "$(git -C $M show HEAD:$f | sha256sum | cut -c1-16) merge-committed $f"; done > $L/float-files.sha
git -C $B checkout -- tooling/plugin-conformance/vectors
echo "=== $(date +%T) base payload without the Rust core"
(cd $B && sha256sum packages/engine/runtime/npm/wasm32/lib/embedpdf.wasm) > $L/base-payload.sha
(cd $B && EMBEDPDF_RUST_CORE=0 pnpm --filter @embedpdf/engine-runtime build:target wasm32) > $L/base-payload-build.log 2>&1; echo "base payload build exit=$?" | tee -a $L/items.log
(cd $B && sha256sum packages/engine/runtime/npm/wasm32/lib/embedpdf.wasm) >> $L/base-payload.sha
(cd $M && sha256sum packages/engine/runtime/npm/wasm32/lib/embedpdf.wasm) > $L/merge-payload.sha
(cd $B && pnpm exec turbo run build --filter='./packages/**' --filter='./tooling/**' --filter='!@mfb/embedpdf-rust-viewer' --concurrency=6) > $L/base-build.log 2>&1; echo "base build exit=$?" | tee -a $L/items.log
echo "=== $(date +%T) base runtime-src and FreeType, for packages/core/fonts"
(git -C $B submodule update --init packages/engine/runtime/runtime-src && bash $S/freetype-src.sh $B) > $L/base-freetype.log 2>&1; echo "base freetype exit=$?" | tee -a $L/items.log
echo "=== $(date +%T) base TS suite"
bash $S/suite.sh $B $L/base-ts ts > $L/base-ts.out 2>&1
echo "=== $(date +%T) lazy-features"
for w in base merge; do
  [ $w = base ] && D=$B || D=$M
  for i in 1 2 3; do
    (cd $D/packages/viewer/main && timeout 900 pnpm exec vitest run test/lazy-features.test.ts) > $L/lazy-$w-$i.log 2>&1
    echo "lazy $w run$i exit=$? $(grep -aE '^\s+Tests ' $L/lazy-$w-$i.log | sed 's/\x1b\[[0-9;]*m//g' | tr -s ' ')" | tee -a $L/items.log
  done
done
echo "=== $(date +%T) merge TS suite, second run"
bash $S/suite.sh $M $L/merge-ts2 ts > $L/merge-ts2.out 2>&1
echo "=== $(date +%T) SETTLE DONE" | tee -a $L/items.log
