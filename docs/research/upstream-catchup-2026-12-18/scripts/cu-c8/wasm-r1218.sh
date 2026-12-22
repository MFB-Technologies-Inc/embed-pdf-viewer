#!/usr/bin/env bash
# CU-C8: link a wasm32 payload from the R1218 runtime slice (e7735d392) into a side folder.
# Its own link of the wasm32 slice fails (undefined __cpp_exception: the Rust core needs wasm32-eh);
# it fetches both slices and builds the Rust core, then wasm-r1218-eh-link.sh links the payload that was tested.
set -uo pipefail
R=/workspaces/embed-pdf-viewer/packages/engine/runtime
OUT=/tmp/cu-c8/wasm-r1218; mkdir -p $OUT/lib
python3 - <<'PY'
import json
p='/workspaces/embed-pdf-viewer/packages/engine/runtime/engine-runtime-build.json'
m=json.load(open(p))
m['artifacts']['wasm32-eh']={'url':'file:///workspaces/pdfium/archives-c1218/libembedpdf-runtime-wasm32-eh-e7735d392.tar.gz','sha256':'9357abcccd3083c2876e9ea9738562454f5080296dbe02b9557a34b89bcc11fd'}
m['artifacts']['wasm32']={'url':'file:///workspaces/pdfium/archives-c1218/libembedpdf-runtime-wasm32-e7735d392.tar.gz','sha256':'392bd50bc6f182b5d7b44b951db46d529a91c25812acf6a2558810ecabd6057e'}
json.dump(m,open('/tmp/cu-c8/wasm-r1218/pin.json','w'),indent=2)
PY
cd $R
export PDF_RUNTIME_BUILD_FILE=$OUT/pin.json
unset PDF_RUNTIME_LIB_DIR
bash scripts/fetch-libpdfium.sh wasm32 > $OUT/fetch.log 2>&1; echo "fetch exit=$?"
bash scripts/fetch-libpdfium.sh wasm32-eh >> $OUT/fetch.log 2>&1; echo "fetch eh exit=$?"
node build/generate-functions.mjs wasm32 > $OUT/gen.log 2>&1; echo "gen exit=$?"
node build/generate-runtime-methods.mjs build/generated >> $OUT/gen.log 2>&1; echo "gen-methods exit=$?"
(cd /workspaces/embed-pdf-viewer && cargo build -p epdf-wasm --target wasm32-unknown-emscripten --release) > $OUT/cargo.log 2>&1; echo "cargo exit=$?"
EMBEDPDF_RUST_STATICLIB=/workspaces/embed-pdf-viewer/target/wasm32-unknown-emscripten/release/libepdf_wasm.a \
PDF_RUNTIME_TARGET=wasm32 PDF_RUNTIME_WASM_OUT_DIR=$OUT/lib bash build/compile.esm.sh > $OUT/link.log 2>&1; echo "link exit=$?"
ls -la $OUT/lib
cd /workspaces/embed-pdf-viewer && git status --short
