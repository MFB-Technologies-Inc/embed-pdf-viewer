#!/usr/bin/env bash
# CU-C5 (2026-11-30): copied from scripts/cu-c4/regen-engine2x.sh. CU-C5 changed one engine generator
# (generate-change-vectors.ts) and no plugin generator, so only the engine vectors are regenerated.
# usage: regen-engine2x.sh <checkout> <label>  every engine vector group twice (cu-c3/regen-engine.sh),
# hashing every vector file after each run and comparing the two runs.
set -uo pipefail
W=$1; L=/workspaces/logs/CU-C5/$2; S=$(cd "$(dirname "$0")" && pwd); mkdir -p $L
export CI=true TZ=UTC PATH="/workspaces/bin:$PATH"
for r in 1 2; do
  RLOG=$L/eng-run$r bash $S/../cu-c3/regen-engine.sh $W > $L/engregen-run$r.log 2>&1
  (cd $W/tooling/engine-conformance && find vectors -type f | LC_ALL=C sort | xargs sha256sum) > $L/engregen-run$r.sha
  git -C $W status --short > $L/engregen-status-run$r.txt
done
{ cmp $L/engregen-run1.log $L/engregen-run2.log && echo "engine logs identical"
  cmp $L/engregen-run1.sha $L/engregen-run2.sha && echo "engine deterministic=yes" || echo "engine deterministic=no"
  echo "engine files: $(wc -l < $L/engregen-run2.sha)"; git -C $W status --short; } > $L/determinism.log
cat $L/determinism.log
echo REGEN DONE
