#!/usr/bin/env bash
# CU-C3c codec round trip (Review Focus 1), copied from the 12-14 catch-up's
# cu-c5 script and extended to versioned answers and snapshots. Run in the dev
# container from the worktree root:
#   docs/research/upstream-catchup-2026-12-18/scripts/codec-round-trip.sh write
#     upstream's codec writes the fixtures into the Rust tests' fixture dir
#   docs/research/upstream-catchup-2026-12-18/scripts/codec-round-trip.sh check
#     the Rust test reads each fixture and writes it again into a scratch dir
#     (SYNC_CODEC_OUT); upstream's codec reads what Rust wrote and writes it
#     again; every text is compared byte for byte, the result in
#     reports/CU-C3c-codec-round-trip.tsv.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../../.." && pwd)"
fixtures="$root/crates/epdf-engine/src/sync/tests/fixtures/codec"
tsx="$(ls -d "$root"/node_modules/.pnpm/tsx@*/node_modules/tsx/dist/cli.mjs | head -1)"
run_ts() { (cd "$root/packages/engine/core" && node "$tsx" "$here/codec-fixtures.ts" "$@"); }
case "${1:-}" in
  write) run_ts write "$fixtures" ;;
  check)
    out="${SYNC_CODEC_OUT:-/tmp/cu-c3c-codec-out}"
    rm -rf "$out"; mkdir -p "$out"
    lib="$(ls -d "$root"/packages/engine/runtime/build/libpdfium/linux-*/lib | head -1)"
    (cd "$root" && SYNC_CODEC_OUT="$out" LD_LIBRARY_PATH="$lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" \
      PDF_RUNTIME_LIB_DIR="$root/packages/engine/runtime/build/libpdfium" \
      cargo test -q -p epdf-engine --lib -- sync::tests::codec_round_trip 2>&1 | grep -E "test result|FAILED|panicked" )
    run_ts check "$fixtures" "$out" | tee "$root/docs/research/upstream-catchup-2026-12-18/reports/CU-C3c-codec-round-trip.tsv"
    ;;
  *) echo "usage: $0 write|check" >&2; exit 2 ;;
esac
