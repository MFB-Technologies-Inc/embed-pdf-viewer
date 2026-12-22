#!/usr/bin/env bash
# CU-C8 (2026-12-18): sources env.sh as /tmp/cu-c8-env.sh.
# CU-C8 conformance rows on the merged tip. Logs in /tmp/cu-c8/<row>.log, summary in conf.all
source /tmp/cu-c8-env.sh
export CI=true NPM_TOKEN="" TZ=UTC
OUT=/tmp/cu-c8; : > $OUT/conf.all
row() { local n=$1; shift; "$@" > $OUT/$n.log 2>&1; echo "$n exit=$?" | tee -a $OUT/conf.all; }
row plugin-conformance cargo test -p plugin-conformance --no-fail-fast
row wire-contract cargo test -p epdf-engine --test wire_contract
P="pnpm --filter @embedpdf/tooling-plugin-conformance run"
row vectors-check $P vectors:check
row replay-check $P replay:check
row audit-kernel $P audit:kernel
row coverage-check $P coverage:check
row rust-coverage-check $P rust-coverage:check
row test-harness $P test:harness
row conf-typecheck $P typecheck
echo CONF DONE | tee -a $OUT/conf.all
