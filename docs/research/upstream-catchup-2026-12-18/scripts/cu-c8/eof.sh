#!/usr/bin/env bash
# CU-C8: the four wasm %%EOF signature cases on the shipped payload and on the R1218 one, then the shipped one put back.
set -uo pipefail
L=/workspaces/embed-pdf-viewer/packages/engine/runtime/npm/wasm32/lib
B=/tmp/cu-c8/wasm-shipped; N=/tmp/cu-c8/wasm-r1218/lib
mkdir -p $B; cp -a $L/. $B/
export CI=true NPM_TOKEN="" TZ=UTC
cd /workspaces/embed-pdf-viewer/packages/engine/main
run() { timeout 1800 npx vitest run test/signatures.test.ts > /tmp/cu-c8/eof-$1.log 2>&1; echo "$1 exit=$?"; sed 's/\x1b\[[0-9;]*m//g' /tmp/cu-c8/eof-$1.log | grep -E "Tests  |×" | head -12; }
run shipped
for f in embedpdf.browser.js embedpdf.node.cjs embedpdf.node.js embedpdf.wasm; do cp $N/$f $L/$f; done
run r1218
cp -a $B/. $L/
sha256sum $L/embedpdf.wasm $B/embedpdf.wasm | awk '{print $1}' | uniq | wc -l
