#!/usr/bin/env bash
# CU-C5: compare gate runs seed by seed between upstream's helper and the
# Rust port. Run in the dev container from the worktree root. Writes
# results/CU-C5-gate-trace.tsv: each line from both sides and whether they match.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../../../.." && pwd)"
tsx="$(ls -d "$root"/node_modules/.pnpm/tsx@*/node_modules/tsx/dist/cli.mjs | head -1)"
ts="$(cd "$root/packages/engine/core" && node "$tsx" "$here/gate-trace.ts" 2>/dev/null)"
rust="$(cd "$root" && SYNC_GATE_TRACE=1 CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-/workspaces/target}" \
  PDF_RUNTIME_LIB_DIR="$root/packages/engine/runtime/build/libpdfium" \
  cargo test -q -p epdf-engine --lib -- sync::tests::gate_trace --nocapture 2>/dev/null | grep -E '^(no-server|server)	')"
out="$root/docs/research/upstream-catchup-2026-12-14/results/CU-C5-gate-trace.tsv"
paste <(echo "$ts") <(echo "$rust") | awk -F'\t' 'BEGIN{OFS="\t"; print "scenario","seed","devices","sent","snapshots_sha256","rust_devices","rust_sent","rust_sha256","match"} {print $1,$2,$3,$4,$5,$8,$9,$10,($3==$8 && $4==$9 && $5==$10)?"yes":"no"}' > "$out"
cat "$out"
! grep -q '	no$' "$out"
