#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/after.sh, unchanged but for this line.
# CU-C8 (2026-12-14), from ../cu-c7/after.sh, worktree and log dir changed.
# CU-C7 (2026-12-14): copied from cu-c6/after.sh, worktree and log dir changed; part ts runs the
# packages/** tests with turbo --force (ts-counts.py), as 2026-12-07 cu-c6/table.sh tsforce did.
# usage: after.sh <label>  at /workspaces/wt/CU-C8: cargo test --workspace, the engine :check
# scripts and the plugin checks (suite.sh), clippy -D warnings, then the plugin vectors a
# vectors:check left behind, by path (ruling CU-C3-D2: only the two float files may differ on
# amd64), put back so no amd64 copy is ever committed, then replay:check as cu-c3/after.sh runs it.
set -uo pipefail
W=/workspaces/wt/CU-C8; L=/workspaces/logs/CU-C8/$1; S=$(cd "$(dirname "$0")" && pwd); mkdir -p $L
export CARGO_TARGET_DIR=/workspaces/target PATH="/workspaces/bin:$PATH"
bash $S/../suite.sh $W $L cargo engconf plugconf > $L/suite.log 2>&1; echo "suite exit=$?"
git -C $W status --short -- tooling > $L/vectors-left.txt
echo "vectors left changed: $(wc -l < $L/vectors-left.txt)"; cat $L/vectors-left.txt
git -C $W checkout -- tooling/plugin-conformance/vectors tooling/engine-conformance/vectors
(cd $W/tooling/plugin-conformance && CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CI=true \
  PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-x64/lib \
  timeout 3000 pnpm -s run replay:check > $L/plugconf.replay:check.log 2>&1; echo "replay:check exit=$?" | tee -a $L/plugconf.all)
(cd $W && CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium \
  cargo clippy --workspace --all-targets -- -D warnings > $L/clippy.log 2>&1; echo "clippy exit=$?" | tee -a $L/clippy.log)
# The packages/** tests, with turbo --force, after the checks above (TS_FORCE=0 skips them).
if [[ ${TS_FORCE:-1} == 1 ]]; then
  (cd $W && TZ=UTC CI=true NPM_TOKEN="" pnpm exec turbo run test --force --continue --concurrency=6 --filter='./packages/**' > $L/ts-force.log 2>&1; echo "tsforce exit=$?" | tee $L/ts-force.exit)
  python3 $S/../ts-counts.py $L/ts-force.log | tee -a $L/ts-force.exit
  sed 's/\x1b\[[0-9;]*m//g' $L/ts-force.log | grep -oE "^[^ ]+:test: +(FAIL|×) .*" | sort -u > $L/ts-force.failedtests
fi
echo "AFTER DONE"
