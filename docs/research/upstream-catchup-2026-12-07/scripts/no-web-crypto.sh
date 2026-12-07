#!/usr/bin/env bash
# CU-C1 (2026-12-07), new. Runs upstream's packages/engine/runtime/test/wasm-no-web-crypto.test.mjs
# (at 00d5eaf190) against a fork wasm32-eh libembedpdf.a, in the dev container.
# usage: no-web-crypto.sh <upstream-checkout> <wasm32-eh archive> <runtime-src checkout>
# The checkout is a worktree of 00d5eaf190 with `pnpm install --filter "@embedpdf/engine-runtime..."`
# done. The archive goes to build/libpdfium/wasm32-eh; the function list is regenerated from its
# headers (clang shim first on PATH); compile.esm.sh links it with emsdk 4.0.0 (/opt/emsdk-eh) and
# -fwasm-exceptions through EMCC_CFLAGS, into npm/wasm32/lib, which @embedpdf/engine-runtime-wasm32
# resolves to; then the package's own build. The test file runs as upstream wrote it: its
# `../dist/index.node.js` import already reaches this build, so the only adaptation is where the
# wasm comes from. Its two fixtures are copied from the runtime checkout into runtime-src/.
set -uo pipefail
C=$1; ARCHIVE=$2; RT=$3
P=$C/packages/engine/runtime
export PATH="/workspaces/bin:$PATH" CI=true NPM_TOKEN=""
step() { echo "=== $(date +%T) $*"; "$@" || { echo "FAILED: $*"; exit 1; }; }
rm -rf "$P/build/libpdfium/wasm32-eh"; mkdir -p "$P/build/libpdfium/wasm32-eh"
step tar -xzf "$ARCHIVE" -C "$P/build/libpdfium/wasm32-eh"
jq -c '{sha, emsdkVersion}' "$P/build/libpdfium/wasm32-eh/BUILD-METADATA.json" 2>/dev/null || cat "$P/build/libpdfium/wasm32-eh/BUILD-METADATA.json"
cd "$P"
step node build/generate-functions.mjs wasm32-eh
step node build/generate-runtime-methods.mjs "$P/build/generated"
echo "--- generated function table against the committed one"; git -C "$C" diff --stat -- packages/engine/runtime/src
unset EM_BINARYEN_ROOT EM_CONFIG
source /opt/emsdk-eh/emsdk_env.sh > /dev/null 2>&1
echo "em++: $(em++ --version | head -1)"
EMCC_CFLAGS="-fwasm-exceptions" PDF_RUNTIME_TARGET=wasm32-eh step bash build/compile.esm.sh
ls -l npm/wasm32/lib; sha256sum npm/wasm32/lib/embedpdf.wasm
step pnpm run build
mkdir -p runtime-src/testing/resources
for f in hello_world.pdf encrypted.pdf; do cp "$RT/testing/resources/$f" runtime-src/testing/resources/; done
sha256sum runtime-src/testing/resources/*
echo "=== node --test test/wasm-no-web-crypto.test.mjs"
node --test --test-reporter=spec test/wasm-no-web-crypto.test.mjs; rc=$?
echo "no-web-crypto rc=$rc"
exit $rc
