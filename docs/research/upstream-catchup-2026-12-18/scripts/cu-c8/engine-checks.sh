#!/usr/bin/env bash
# CU-C8 (2026-12-18): sources env.sh as /tmp/cu-c8-env.sh.
# CU-C8: every `:check` script of tooling/engine-conformance, then its typecheck.
source /tmp/cu-c8-env.sh
export CI=true NPM_TOKEN="" TZ=UTC
OUT=/tmp/cu-c8/engine; mkdir -p $OUT; : > $OUT/all
for s in $(node -e "const p=require('./tooling/engine-conformance/package.json');console.log(Object.keys(p.scripts).filter(k=>k.endsWith(':check')).join(' '))") typecheck; do
  pnpm --filter @embedpdf/tooling-engine-conformance run $s > $OUT/$s.log 2>&1; echo "$s exit=$?" >> $OUT/all
done
echo ENGINE DONE >> $OUT/all
