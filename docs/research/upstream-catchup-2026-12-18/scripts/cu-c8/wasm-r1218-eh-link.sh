#!/usr/bin/env bash
# CU-C8: the wasm32-eh link of the R1218 payload (emsdk 4.0.0 at /opt/emsdk-eh), as
# perf-compare/scripts/build-arm.mjs builds it, into /tmp/cu-c8/wasm-r1218/lib.
set -uo pipefail
OUT=/tmp/cu-c8/wasm-r1218
source /opt/emsdk-eh/emsdk_env.sh > /dev/null 2>&1
emcc --version | head -1
R=/workspaces/embed-pdf-viewer/packages/engine/runtime
cd $R
export PDF_RUNTIME_BUILD_FILE=$OUT/pin.json
node build/generate-functions.mjs wasm32-eh > $OUT/gen-eh.log 2>&1; echo "gen eh exit=$?"
(cd /workspaces/embed-pdf-viewer && cargo build -p epdf-wasm --target wasm32-unknown-emscripten --release) > $OUT/cargo-eh.log 2>&1; echo "cargo exit=$?"
EMBEDPDF_RUST_STATICLIB=/workspaces/embed-pdf-viewer/target/wasm32-unknown-emscripten/release/libepdf_wasm.a \
PDF_RUNTIME_TARGET=wasm32-eh PDF_RUNTIME_WASM_OUT_DIR=$OUT/lib bash build/compile.esm.sh > $OUT/link-eh.log 2>&1; echo "link exit=$?"
ls -la $OUT/lib
