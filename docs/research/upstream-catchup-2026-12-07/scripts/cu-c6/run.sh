#!/usr/bin/env bash
# CU-C6 (2026-12-07), new: run one command in the CU-C2 checkout with the job environment
# (CARGO_TARGET_DIR, PDFium linux-arm64), output to /workspaces/logs/CU-C6/<log>.
# usage: run.sh <log-name> <command...>
set -uo pipefail
W=/workspaces/wt/CU-C2; LOG=/workspaces/logs/CU-C6/$1; shift
cd "$W" || exit 2
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN=""
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
export LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-arm64/lib
export CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
"$@" > "$LOG" 2>&1; e=$?
echo "exit=$e" >> "$LOG"; tail -25 "$LOG"; exit $e
