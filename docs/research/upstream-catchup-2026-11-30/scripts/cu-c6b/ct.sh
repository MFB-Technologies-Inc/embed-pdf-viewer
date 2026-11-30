#!/usr/bin/env bash
# CU-C6b (2026-11-30): cargo in the CU-C6b worktree with the job target dir.
# usage: ct.sh <log-name> <cargo args...>   log under /workspaces/logs/CU-C6b/<log-name>.log
set -uo pipefail
L=/workspaces/logs/CU-C6b; mkdir -p $L; N=$1; shift
W=/workspaces/wt/CU-C6b
export CARGO_TARGET_DIR=/workspaces/target-c6a CI=true CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-arm64/lib PATH="/workspaces/bin:$PATH"
cd $W && cargo "$@" > $L/$N.log 2>&1; e=$?
echo "exit=$e"; grep -E "^test result:|FAILED|^error(\[|:)|panicked" $L/$N.log | head -60
