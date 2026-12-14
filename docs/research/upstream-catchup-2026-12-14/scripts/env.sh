# CU-C1 (2026-12-14): 2026-12-07's with linux-x64 for linux-arm64 (the container is amd64).
# CU-C1 (2026-12-07): 2026-12-01's, unchanged but for this line.
# CU-C1 (2026-12-01): 2026-11-30's, unchanged but for this line.
# usage: source env.sh <checkout> <target-dir>
export W=$1 CARGO_TARGET_DIR=$2 CI=true NPM_TOKEN="" CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib
export LD_LIBRARY_PATH=/workspaces/pdfium/lib/linux-x64/lib
cd $W
