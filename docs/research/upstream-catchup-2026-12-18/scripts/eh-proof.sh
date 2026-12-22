#!/usr/bin/env bash
# CU-C1R (2026-12-18), new: Step 8. The wasm32-eh module linked from the new archive and the Rust
# core, as tooling/engine-conformance/README.md:314-325 builds it, then its exception opcodes and
# the Playwright browser check. In the dev container, on /workspaces/wt/CU-C1R. The starting tip's
# generate-functions.mjs types uint64_t as i32 on LP64 Linux, so verify-wasm-abi refuses the link
# (EPDFAttachment_ExtractFile: 5 arguments passed, 6 taken); the run takes upstream #1215's
# generator (1f7eea79ef), which CU-C1's merge brings, and puts both files back afterwards.
# usage: eh-proof.sh <wasm32-eh archive> <out dir>
set -euo pipefail
ARCHIVE="$1"; OUT="$2"
C=/workspaces/wt/CU-C1R
cd "$C"
LIB="$C/packages/engine/runtime/build/libpdfium"
rm -rf "$LIB/wasm32-eh"; mkdir -p "$LIB/wasm32-eh"
tar -xzf "$ARCHIVE" -C "$LIB/wasm32-eh"
echo "archive: $(cat "$LIB/wasm32-eh/BUILD-METADATA.json" | tr -d '\n ')"
unset EM_BINARYEN_ROOT EM_CONFIG
source /opt/emsdk-eh/emsdk_env.sh > /dev/null 2>&1
echo "emcc: $(emcc --version | head -1)"
export PDF_RUNTIME_LIB_DIR="$LIB" CARGO_TARGET_DIR="$C/target" CARGO_BUILD_JOBS=8
cargo build -p epdf-wasm --target wasm32-unknown-emscripten --release --locked
GEN=packages/engine/runtime/build/generate-functions.mjs
TABLE=packages/engine/runtime/src/core/pdf-functions.generated.ts
trap 'git -C "$C" checkout HEAD -- "$GEN" "$TABLE"' EXIT
git checkout 1f7eea79ef -- "$GEN"
cd packages/engine/runtime
node build/generate-functions.mjs wasm32-eh
git -C "$C" diff --stat HEAD -- "$TABLE"
node build/generate-runtime-methods.mjs build/generated
EMBEDPDF_RUST_STATICLIB="$C/target/wasm32-unknown-emscripten/release/libepdf_wasm.a" \
  PDF_RUNTIME_TARGET=wasm32-eh PDF_RUNTIME_WASM_OUT_DIR="$OUT" \
  bash build/compile.esm.sh
cd "$C"
ls -la "$OUT"
sha256sum "$OUT/embedpdf.wasm"
echo "=== opcodes"
"$(dirname "$(command -v em++)")/../bin/llvm-objdump" -d --section=CODE "$OUT/embedpdf.wasm" \
  | grep -oE '\b(try_table|throw_ref|catch_all_ref|try|catch|catch_all|delegate|rethrow)\b' | sort | uniq -c
echo "=== browsers"
EH_MODULE_DIR="$OUT" pnpm --filter @embedpdf/tooling-wasm-eh-check run check
