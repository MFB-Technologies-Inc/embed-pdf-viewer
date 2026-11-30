# 2026-11-30 (CU-C8), from ../../../upstream-catchup-2026-11-27/scripts/cu-c8/.
# usage: source env.sh [checkout]   (defaults to the CU-C8 worktree)
# PDFium: the checkout's own build/libpdfium when it has one (the base worktree), else CU-C1's
# shared /workspaces/pdfium/lib (linux-arm64 from upstream a0b1daa34, CU-C1-D3).
export W=${1:-/workspaces/wt/CU-C8} L=/workspaces/logs/CU-C8
export CARGO_TARGET_DIR=${T:-/workspaces/target-c8} CI=true NPM_TOKEN="" CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-6} CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
if [[ -d $W/packages/engine/runtime/build/libpdfium/linux-arm64 ]]; then export LIBPDFIUM=$W/packages/engine/runtime/build/libpdfium; else export LIBPDFIUM=/workspaces/pdfium/lib; fi
export PDF_RUNTIME_LIB_DIR=$LIBPDFIUM LD_LIBRARY_PATH=$LIBPDFIUM/linux-arm64/lib
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH"
cd $W
