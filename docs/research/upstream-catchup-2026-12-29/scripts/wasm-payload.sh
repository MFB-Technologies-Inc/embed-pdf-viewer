#!/usr/bin/env bash
# CU-R (2026-12-29): links a checkout's wasm32-eh payload (PDFium and the Rust core) against the
# local slice of runtime 50b3b31de. From ../../upstream-catchup-2026-12-18/scripts/cu-c8/wasm-r1218*.sh.
# usage: CARGO_TARGET_DIR=<dir> wasm-payload.sh <checkout> [out-dir]
# out-dir defaults to the checkout's packages/engine/runtime/npm/wasm32/lib. CARGO_TARGET_DIR has no
# default: parallel worktrees each have their own, and two of them must not share one by accident.
# Run in the dev container. compile.esm.sh reads build/libpdfium and ignores PDF_RUNTIME_LIB_DIR, so
# the slice is fetched there through a local pin file; engine-runtime-build.json is not touched.
# generate-functions.mjs rewrites the checkout's src/core/pdf-functions.generated.ts, which is tracked.
# An old payload in the out-dir is deleted first. Build @embedpdf/engine-runtime afterwards, for its wasm-inline.js.
set -euo pipefail
C=$(cd "${1:?usage: wasm-payload.sh <checkout> [out-dir]}" && pwd)
R=$C/packages/engine/runtime
if [[ -z "${CARGO_TARGET_DIR:-}" ]]; then
  echo "wasm-payload.sh: set CARGO_TARGET_DIR to this worktree's target folder, for example /workspaces/target-<track>" >&2
  exit 1
fi
# The script changes folder below, so relative paths are resolved here.
CARGO_TARGET_DIR=$(realpath -m "$CARGO_TARGET_DIR"); export CARGO_TARGET_DIR
OUT=$(realpath -m "${2:-$R/npm/wasm32/lib}")
A=${ARCHIVE:-/workspaces/pdfium/archives-c1229/libembedpdf-runtime-wasm32-eh-50b3b31de.tar.gz}
[[ -f "$A" ]] || { echo "wasm-payload.sh: no archive at $A" >&2; exit 1; }
A=$(realpath "$A")
unset EM_BINARYEN_ROOT EM_CONFIG PDF_RUNTIME_LIB_DIR
source /opt/emsdk-eh/emsdk_env.sh > /dev/null 2>&1
emcc --version | head -1
PIN=$(mktemp); trap 'rm -f "$PIN"' EXIT
SHA=$(sha256sum "$A" | cut -d' ' -f1)   # on its own line, so that set -e sees it fail
printf '{"artifacts":{"wasm32-eh":{"url":"file://%s","sha256":"%s"}}}\n' "$A" "$SHA" > "$PIN"
# The old folder also holds wasm-inline.js, which the engine-runtime package build makes from the payload.
rm -f "$OUT"/embedpdf.* "$OUT"/wasm-inline.js "$OUT"/.payload-source
cd "$R"
PDF_RUNTIME_BUILD_FILE=$PIN bash scripts/fetch-libpdfium.sh wasm32-eh
# tar keeps the archive's times, so cargo would take new headers for old and keep the old bindings.
find build/libpdfium/wasm32-eh -exec touch {} +
node build/generate-functions.mjs wasm32-eh
node build/generate-runtime-methods.mjs build/generated
(cd "$C" && cargo build -p epdf-wasm --target wasm32-unknown-emscripten --release --locked)
EMBEDPDF_RUST_STATICLIB=$CARGO_TARGET_DIR/wasm32-unknown-emscripten/release/libepdf_wasm.a \
  PDF_RUNTIME_TARGET=wasm32-eh PDF_RUNTIME_WASM_OUT_DIR=$OUT bash build/compile.esm.sh
ls -l "$OUT"; sha256sum "$OUT/embedpdf.wasm"
