#!/usr/bin/env bash
# CU-C3 (2026-12-14), new.
# usage: settle2.sh  (1) @embedpdf/viewer's whole suite twice at each commit, alternating, both on a
# wasm32 payload built without the Rust core (settle.sh); then coverage once at the merge with the
# two amd64-regenerated float vectors (regen2x.sh's second snapshot) in place, so gaps.py has upstream's
# lines covered, and the vectors and coverage.json put back.
set -uo pipefail
L=/workspaces/logs/CU-C3/settle; B=/workspaces/wt/base; M=/workspaces/wt/CU-C2; S=$(cd "$(dirname "$0")" && pwd)
export PATH="/workspaces/bin:$PATH" CI=true NPM_TOKEN="" TZ=UTC
for i in 1 2; do for w in base merge; do
  [ $w = base ] && D=$B || D=$M
  (cd $D && timeout 1800 pnpm --filter @embedpdf/viewer test) > $L/viewer-$w-$i.log 2>&1
  echo "viewer $w run$i exit=$? $(sed 's/\x1b\[[0-9;]*m//g' $L/viewer-$w-$i.log | grep -E '^\s+Tests ' | tr -s ' ') | $(sed 's/\x1b\[[0-9;]*m//g' $L/viewer-$w-$i.log | grep -oE 'FAIL  test/[^>]+> .*' | sort -u | tr '\n' ';')" | tee -a $L/items2.log
done; done
P=$M/tooling/plugin-conformance
for f in core/annotation-geometry-basics.json.zst core/geometry-affine.json.zst; do cp /workspaces/logs/CU-C3/regen1/plug-snap-run2/$f $P/vectors/$f; done
(cd $P && timeout 3600 pnpm -s run coverage) > /workspaces/logs/CU-C3/coverage-amd64.log 2>&1; echo "coverage with amd64 floats exit=$?" | tee -a $L/items2.log
cp $P/vectors/coverage.json /workspaces/logs/CU-C3/coverage-amd64.json
python3 $S/gaps.py $M > /workspaces/logs/CU-C3/coverage-gaps.txt 2>&1; echo "gaps exit=$?" | tee -a $L/items2.log
git -C $M checkout -- tooling/plugin-conformance/vectors
git -C $M status --short | grep -v '^??' | tee -a $L/items2.log
echo "SETTLE2 DONE" | tee -a $L/items2.log
