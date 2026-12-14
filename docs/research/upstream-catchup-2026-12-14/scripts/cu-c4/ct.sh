#!/usr/bin/env bash
# CU-C4 (2026-12-14), new. usage: ct.sh <log-name> <cargo args...>
# cargo in /workspaces/wt/CU-C4 with the checkout's PDFium (linux-x64 4e1acb1cf), output to
# /workspaces/logs/CU-C4/<log-name>.log; prints the summary lines.
L=/workspaces/logs/CU-C4/$1.log; shift
W=/workspaces/wt/CU-C4
cd $W
export CARGO_TARGET_DIR=/workspaces/target CI=true CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
export LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-x64/lib
cargo "$@" > $L 2>&1; rc=$?
echo "exit=$rc" >> $L
grep -E "^test result:|^error(\[|:)|FAILED|panicked|exit=" $L | head -60
