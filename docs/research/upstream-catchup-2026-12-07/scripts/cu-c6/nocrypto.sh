#!/usr/bin/env bash
# CU-C6 (2026-12-07): run packages/core-wasm/test/no-web-crypto.test.ts over a given wasm payload
# lib dir, then restore the checkout payload. usage: nocrypto.sh <checkout> <payload lib dir> <label>
set -uo pipefail
W=$1; P=$2; LB=$3; LIB=$W/packages/engine/runtime/npm/wasm32/lib; SAVE=/workspaces/logs/CU-C6/lib-saved
rm -rf "$SAVE"; cp -a "$LIB" "$SAVE"
rm -rf "$LIB"; cp -a "$P" "$LIB"
sha256sum "$LIB/embedpdf.wasm"
(cd "$W/packages/core-wasm" && timeout 600 npx vitest run test/no-web-crypto.test.ts > /workspaces/logs/CU-C6/nocrypto-$LB.log 2>&1); e=$?
rm -rf "$LIB"; cp -a "$SAVE" "$LIB"; rm -rf "$SAVE"
echo "nocrypto-$LB exit=$e"
