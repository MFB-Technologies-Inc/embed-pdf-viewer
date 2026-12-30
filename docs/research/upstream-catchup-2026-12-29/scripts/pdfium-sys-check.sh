#!/usr/bin/env bash
# CU-R (2026-12-29): copied from ../../upstream-catchup-2026-12-18/scripts/pdfium-sys-check.sh, unchanged
# but for this line.
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/pdfium-sys-check.sh, with linux-arm64
# again (the dev container is arm64).
# CU-C1 (2026-12-14): 2026-12-07's with linux-x64 for linux-arm64 (the container is amd64).
# CU-C1 (2026-12-07): 2026-12-01's, unchanged but for this line.
# CU-C1 (2026-12-01): unchanged from 2026-11-30 but for this line.
# usage: pdfium-sys-check.sh <checkout> <probe-crate>
# pdfium-sys's own tests, then the probe crate's load test, against the
# linux-arm64 libembedpdf in /workspaces/pdfium/lib (PDF_RUNTIME_LIB_DIR).
set -uo pipefail
C="$1"; P="$2"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$C/target}" CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib
export LD_LIBRARY_PATH=/workspaces/pdfium/lib/linux-arm64/lib
echo "=== pdfium-sys tests"; (cd "$C" && cargo test -p pdfium-sys --locked); a=$?
echo "pdfium-sys rc=$a"
echo "=== probe load test"; cp "$C/Cargo.lock" "$P/Cargo.lock"; (cd "$P" && cargo test -- --nocapture); b=$?
echo "probe rc=$b"
# cargo 1.100 lays build output out by package, so find the test binaries.
find "$CARGO_TARGET_DIR" -type f -perm -u+x \( -name "pdfium_sys-*" -o -name "load-*" \) -not -path "*wasm32*" | while read -r t; do echo "--- ldd $t"; ldd "$t" | grep -i embedpdf; done
exit $(( a || b ))
