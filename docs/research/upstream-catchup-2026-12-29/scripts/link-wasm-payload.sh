#!/usr/bin/env bash
# CU-C0 (2026-12-29): links the wasm32 payload of this checkout (PDFium and the Rust core) into
# packages/engine/runtime/npm/wasm32/lib, for a commit whose payload no release holds. It is the
# link perf-compare/scripts/build-arm.mjs makes: the wasm32-eh slice, with emsdk 4.0.0.
#
# usage: link-wasm-payload.sh [pin.json]
#   pin.json   where the wasm32-eh slice comes from, in the form of engine-runtime-build.json, which
#              is the default. For a slice that isn't published, give a file:// url and its sha256.
#   T=<target dir>, default /workspaces/target
#
# The old payload folder is replaced. The new one gets no .payload-source marker, so
# fetch-payload.sh leaves it alone: link it again, or delete it, when the runtime or the Rust
# engine changes.
set -euo pipefail
W=$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)
R=$W/packages/engine/runtime
PIN=$(realpath "${1:-$R/engine-runtime-build.json}")
export CARGO_TARGET_DIR=${T:-/workspaces/target} PDF_RUNTIME_BUILD_FILE=$PIN
export PATH="$HOME/.cargo/bin:$PATH" CARGO_BUILD_JOBS=6
unset PDF_RUNTIME_LIB_DIR
OUT=$(mktemp -d)
BINDINGS=packages/engine/runtime/src/core/pdf-functions.generated.ts
git -C "$W" diff --quiet -- "$BINDINGS" || { echo "$BINDINGS has changes of its own" >&2; exit 1; }
# The generator rewrites this committed file, on Linux with two i32 sizes that should be i64.
trap 'rm -rf "$OUT"; git -C "$W" checkout -- "$BINDINGS"' EXIT

# shellcheck disable=SC1091
source "${EMSDK_EH:-/opt/emsdk-eh}/emsdk_env.sh" > /dev/null 2>&1
emcc --version | head -1
cd "$R"
bash scripts/fetch-libpdfium.sh wasm32-eh
node build/generate-functions.mjs wasm32-eh
node build/generate-runtime-methods.mjs build/generated
(cd "$W" && cargo build -p epdf-wasm --target wasm32-unknown-emscripten --release)
EMBEDPDF_RUST_STATICLIB=$CARGO_TARGET_DIR/wasm32-unknown-emscripten/release/libepdf_wasm.a \
  PDF_RUNTIME_TARGET=wasm32-eh PDF_RUNTIME_WASM_OUT_DIR=$OUT bash build/compile.esm.sh
rm -rf npm/wasm32/lib
mkdir -p npm/wasm32/lib
cp "$OUT"/* npm/wasm32/lib/
echo "linked for payload hash $(bash scripts/runtime-payload-hash.sh)"
sha256sum npm/wasm32/lib/*
