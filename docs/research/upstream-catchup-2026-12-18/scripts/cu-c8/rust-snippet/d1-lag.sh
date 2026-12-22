#!/usr/bin/env bash
# CU-C8 fix round 1, M1: the CU-C8-D1 cases of signature-unsaved-edits.test.ts on the Rust snippet.
# Runs the file as upstream wrote it, then with a probe at the start of `headlines()`: it waits,
# frame by frame for up to 5 s, for the panel's headline before the helper decides whether to open
# the panel, and logs how long that took (`CU-C8 probe <case> {ms, frames, ...}`). The first
# `headlines()` of a case waits the full 5 s, because the panel isn't open yet; the later ones
# measure the lag after an awaited `validate()`.
# Needs a `KEEP=1 rust-tests.sh` run first (dist-rust and the rust- copies in place); removes what
# that left after.
set -uo pipefail
W=$1; OUT=$2; mkdir -p "$OUT"; S=$(cd "$(dirname "$0")" && pwd)
V=$W/packages/viewer/main; T=$V/test; F=$T/rust-signature-unsaved-edits.test.ts
export CI=true NPM_TOKEN="" TZ=UTC
run() { (cd "$V" && timeout 1200 npx vitest run test/rust-signature-unsaved-edits.test.ts) > "$OUT/$1.log" 2>&1
  echo "$1 exit=$?"; sed 's/\x1b\[[0-9;]*m//g' "$OUT/$1.log" | grep -E "CU-C8 probe|^ +×|Tests  "; }
run as-written
python3 "$S/d1-probe.py" "$F"
run probed
run probed-2
rm -f "$T/helpers/viewer-host-rust.ts" "$T/rust-signature-trust.test.ts" "$F" "$W/packages/rust-viewer-bundle/src/cu-c8-entry.ts" "$W/packages/rust-viewer-bundle/cu-c8.config.ts"
rm -rf "$V/dist-rust"
