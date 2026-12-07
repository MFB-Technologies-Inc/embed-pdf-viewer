#!/usr/bin/env bash
# CU-C3 (2026-12-07), new: coverage twice and coverage:check, then after.sh.
# CU-C4 (2026-12-07): copied from 2026-12-07 scripts/cu-c3/cov-after.sh, logs under /workspaces/logs/CU-C4.
set -uo pipefail
W=$1; L=/workspaces/logs/CU-C4; S=$(dirname "$0")
export CI=true TZ=UTC PATH="/workspaces/bin:$PATH"
cd $W/tooling/plugin-conformance
for r in 1 2; do timeout 3600 pnpm -s run coverage > $L/coverage-run$r.log 2>&1; echo "coverage run$r exit=$? $(sha256sum vectors/coverage.json | cut -c1-8)" | tee -a $L/coverage.all; done
timeout 3600 pnpm -s run coverage:check > $L/coverage-check.log 2>&1; echo "coverage:check exit=$?" | tee -a $L/coverage.all
git -C $W status --short | tee -a $L/coverage.all
bash $S/after.sh $W after
