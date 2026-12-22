#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/ts.sh, unchanged but for this line.
# CU-C8 (2026-12-18): paths moved to this run (main clone /workspaces/embed-pdf-viewer, linux-arm64,
# logs in /workspaces/logs/CU-C8-1218, the clone's own target/).
# CU-C8 (2026-12-14), the packages/** row of cu-c7/after.sh on its own: turbo test --force over
# ./packages/**, counted by ts-counts.py, with the failed test lines kept.
# usage: ts.sh <checkout> <label>   logs in /workspaces/logs/CU-C8-1218/<label>
set -uo pipefail
W=$1; L=/workspaces/logs/CU-C8-1218/$2; mkdir -p $L
S=$W/docs/research/upstream-catchup-2026-12-14/scripts  # ts-counts.py stays there
cd $W || exit 2
git rev-parse HEAD > $L/head.txt; git status --short | wc -l >> $L/head.txt
TZ=UTC CI=true NPM_TOKEN="" pnpm exec turbo run test --force --continue --concurrency=6 --filter='./packages/**' > $L/ts-force.log 2>&1; echo "tsforce exit=$?" | tee $L/ts-force.exit
python3 $S/ts-counts.py $L/ts-force.log | tee -a $L/ts-force.exit
sed 's/\x1b\[[0-9;]*m//g' $L/ts-force.log | grep -oE "^[^ ]+:test: +(FAIL|×) .*" | sort -u > $L/ts-force.failedtests
grep -n -i -E "segmentation|exit code 139|SIGSEGV" $L/ts-force.log | head -5 >> $L/ts-force.exit
echo TSDONE
