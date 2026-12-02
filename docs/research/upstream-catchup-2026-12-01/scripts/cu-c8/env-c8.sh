# 2026-12-01 (CU-C8), from ../cu-c7/env-c7.sh. Change: PDFium is CU-C7's worktree build
# (runtime b1b66a3f9, the same pin), since this worktree builds no libpdfium of its own.
# usage: source env-c8.sh [checkout]   (defaults to the CU-C8 worktree)
export W=${1:-/workspaces/wt/CU-C8} L=/workspaces/logs/CU-C8
export CARGO_TARGET_DIR=${T:-/workspaces/target} CI=true NPM_TOKEN="" CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-6} CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export LIBPDFIUM=/workspaces/wt/CU-C7/packages/engine/runtime/build/libpdfium
export PDF_RUNTIME_LIB_DIR=$LIBPDFIUM LD_LIBRARY_PATH=$LIBPDFIUM/linux-arm64/lib
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH"
cd $W
