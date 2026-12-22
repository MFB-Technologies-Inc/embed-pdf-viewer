#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c9/framework.sh, unchanged but for this line.
# CU-C9 (2026-12-14), new. Run on the Mac host. usage: framework.sh <checkout> <log dir>
# The Apple framework from the fork slices slices.sh built: build-xcframework.sh, then
# package-engine-framework.sh, which leaves EmbedPDFBindings.xcframework beside Package.swift for
# EMBEDPDF_PREBUILT_ENGINE=local. EMBEDPDF_NM is a Rust llvm-nm, since Xcode's nm can't read the
# bitcode of Rust's own archives. Publishes nothing.
set -euo pipefail
C="$(cd "$1" && pwd)"; L="$2"; mkdir -p "$L"
SHA="$(git -C "$C" ls-tree HEAD packages/engine/runtime/runtime-src | awk '{print $3}')"
export LIB_ROOT="${LIB_ROOT:-$HOME/repos/embed-pdf-viewer/perf-compare/.work/fork/$SHA/runtime-src/out/embedpdf-runtime-staging}"
export EMBEDPDF_NM="${EMBEDPDF_NM:-$(ls "$HOME"/.rustup/toolchains/1.100*/lib/rustlib/*/bin/llvm-nm | head -1)}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-8}" CARGO_TARGET_DIR="$C/target"
echo "LIB_ROOT=$LIB_ROOT EMBEDPDF_NM=$EMBEDPDF_NM head $(git -C "$C" rev-parse HEAD)"
t=$SECONDS
cargo fetch --locked --manifest-path "$C/Cargo.toml" > "$L/cargo-fetch.log" 2>&1
bash "$C/platforms/apple/build-xcframework.sh" > "$L/build-xcframework.log" 2>&1
echo "build-xcframework exit=0 secs=$((SECONDS - t))"
bash "$C/platforms/apple/package-engine-framework.sh" > "$L/package.log" 2>&1
echo "package exit=0; $(tail -1 "$L/package.log")"
stat -f '%z bytes' "$C/platforms/apple/.build/publish/EmbedPDFBindings.xcframework.zip"
