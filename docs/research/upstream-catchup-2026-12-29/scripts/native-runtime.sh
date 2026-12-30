#!/usr/bin/env bash
# CU-M (2026-12-29): puts the linux-arm64 slice of runtime 50b3b31de into a checkout, for the Rust
# crates (packages/engine/runtime/build/libpdfium) and the Node addon (npm/linux-arm64/lib), which it
# builds. setup.py fetches upstream's slice instead, and an addon keeps the runtime it was built on.
# usage: native-runtime.sh <checkout>
# Run in the arm64 dev container, after pnpm install.
set -euo pipefail
C=$(cd "${1:?usage: native-runtime.sh <checkout>}" && pwd)
A=${ARCHIVE:-/workspaces/pdfium/archives-c1229/libembedpdf-runtime-linux-arm64-50b3b31de.tar.gz}
[[ -f "$A" ]] || { echo "native-runtime.sh: no archive at $A" >&2; exit 1; }
A=$(realpath "$A")
unset PDF_RUNTIME_LIB_DIR
PIN=$(mktemp); trap 'rm -f "$PIN"' EXIT
SHA=$(sha256sum "$A" | cut -d' ' -f1)   # on its own line, so that set -e sees it fail
printf '{"artifacts":{"linux-arm64":{"url":"file://%s","sha256":"%s"}}}\n' "$A" "$SHA" > "$PIN"
cd "$C"
PDF_RUNTIME_BUILD_FILE=$PIN pnpm --filter @embedpdf/engine-runtime run build:target linux-arm64
# tar keeps the archive's times, so cargo would take new headers for old and keep the old bindings.
find packages/engine/runtime/build/libpdfium/linux-arm64 -exec touch {} +
grep '"sha"' packages/engine/runtime/build/libpdfium/linux-arm64/BUILD-METADATA.json
sha256sum packages/engine/runtime/npm/linux-arm64/lib/*
