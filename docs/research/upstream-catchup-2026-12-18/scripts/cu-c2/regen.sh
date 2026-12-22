#!/bin/bash
# regen.sh <run-label>: regenerate engine and plugin vectors, snapshot them, restore the tree.
set -uo pipefail
R=$1; L=/workspaces/logs/CU-C2/regen-$R; rm -rf $L; mkdir -p $L
cd /workspaces/embed-pdf-viewer
scripts=$(node -p "Object.keys(require('./tooling/engine-conformance/package.json').scripts).filter(s=>!s.endsWith(':check')&&!['operations','verify:wasm-bridge','typecheck'].includes(s)).join(' ')")
for s in $scripts; do
  if (cd tooling/engine-conformance && timeout 1800 pnpm run -s "$s") > "$L/eng.$s.log" 2>&1; then echo "$s ok" >> $L/eng.all; else echo "$s FAIL" >> $L/eng.all; fi
done
if (cd tooling/plugin-conformance && timeout 3600 pnpm run -s vectors) > "$L/plug.vectors.log" 2>&1; then echo "vectors ok" >> $L/plug.all; else echo "vectors FAIL" >> $L/plug.all; fi
git status --porcelain --untracked-files=all > $L/status.txt
git diff --stat > $L/diffstat.txt
mkdir -p $L/snap
tar cf $L/snap/vectors.tar tooling/engine-conformance/vectors tooling/plugin-conformance/vectors
git diff > $L/full.diff
# restore
git checkout -- tooling/engine-conformance/vectors tooling/plugin-conformance/vectors
git clean -fq -- tooling/engine-conformance/vectors tooling/plugin-conformance/vectors
git status --porcelain --untracked-files=all > $L/status-after-restore.txt
