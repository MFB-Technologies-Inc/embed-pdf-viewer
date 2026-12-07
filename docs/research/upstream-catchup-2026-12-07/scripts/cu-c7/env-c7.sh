# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/env-c7.sh, with this run's paths.
# usage: source env-c7.sh [checkout]   (defaults to the CU-C7 worktree)
# PDFium: the checkout's own build/libpdfium when it has one (libs-setup.sh), else CU-C1's
# shared /workspaces/pdfium/lib (linux-arm64 from upstream d70edea37, CU-C1-D3).
export W=${1:-/workspaces/wt/CU-C7} L=/workspaces/logs/CU-C7
export CARGO_TARGET_DIR=${T:-/workspaces/target} CI=true NPM_TOKEN="" CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-6} CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
if [[ -d $W/packages/engine/runtime/build/libpdfium/linux-arm64 ]]; then export LIBPDFIUM=$W/packages/engine/runtime/build/libpdfium; else export LIBPDFIUM=/workspaces/pdfium/lib; fi
export PDF_RUNTIME_LIB_DIR=$LIBPDFIUM LD_LIBRARY_PATH=$LIBPDFIUM/linux-arm64/lib
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH"
mkdir -p $L
cd $W
