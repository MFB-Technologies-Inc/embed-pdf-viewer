#!/usr/bin/env bash
# CU-C6a (2026-12-01): copied from 2026-11-30 scripts/cu-c6a/plugregen2x.sh.
# CU-C6c (2026-12-01): copied from 2026-12-01 scripts/cu-c6a/plugregen2x.sh; logs under CU-C6c.
# CU-C6a (2026-11-30), from cu-c3/regen2x.sh's plugin half.
# usage: plugregen2x.sh <checkout> <label>  plugin vectors twice (TZ=UTC), hashing every vector file
# (and acrojs's prelude.js) after each run, then coverage twice and the four plugin checks.
set -uo pipefail
W=$1; L=/workspaces/logs/CU-C6c/$2; mkdir -p "$L"
export CI=true TZ=UTC PATH="/workspaces/bin:$PATH"
cd "$W/tooling/plugin-conformance" || exit 2
for r in 1 2; do
  timeout 3600 pnpm -s run vectors > "$L/plugregen-run$r.log" 2>&1; echo "plugin run$r exit=$?" >> "$L/determinism.log"
  { find vectors -type f | LC_ALL=C sort | xargs sha256sum; sha256sum "$W/crates/plugins/acrojs/prelude.js"; } > "$L/plugregen-run$r.sha"
done
{ cmp "$L/plugregen-run1.sha" "$L/plugregen-run2.sha" && echo "plugin deterministic=yes" || echo "plugin deterministic=no"
  echo "plugin files: $(wc -l < "$L/plugregen-run2.sha")"; } >> "$L/determinism.log"
for r in 1 2; do
  pnpm -s run coverage > "$L/coverage-run$r.log" 2>&1; echo "coverage run$r exit=$?" >> "$L/determinism.log"
  sha256sum vectors/coverage.json > "$L/coverage-run$r.sha"
done
cmp "$L/coverage-run1.sha" "$L/coverage-run2.sha" && echo "coverage deterministic=yes" >> "$L/determinism.log" || echo "coverage deterministic=no" >> "$L/determinism.log"
for c in vectors:check coverage:check test:harness typecheck; do
  pnpm -s run "$c" > "$L/plugconf.$c.log" 2>&1; echo "$c exit=$?" >> "$L/plugconf.all"
done
git -C "$W" status --short > "$L/status.txt"
cat "$L/determinism.log" "$L/plugconf.all"
echo PLUGREGEN DONE
