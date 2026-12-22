#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/run.sh, unchanged but for this line.
# CU-C8 (2026-12-18): paths moved to this run (main clone /workspaces/embed-pdf-viewer, linux-arm64,
# logs in /workspaces/logs/CU-C8-1218, the clone's own target/).
# CU-C8 (2026-12-14), from ../cu-c7/run.sh: one command in /workspaces/wt/CU-C8 with the job
# environment; output to /workspaces/logs/CU-C8/<log>, its tail printed.
# usage: run.sh <log> <command>...
set -uo pipefail
W=/workspaces/embed-pdf-viewer; LOG=/workspaces/logs/CU-C8-1218/$1; shift
cd "$W" || exit 2
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN="" TZ=UTC
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
export LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-arm64/lib
export CARGO_TARGET_DIR=${T:-$W/target} CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-6} CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
mkdir -p "$(dirname "$LOG")"
"$@" > "$LOG" 2>&1; e=$?
echo "exit=$e" >> "$LOG"; tail -${TAILN:-25} "$LOG"; exit $e
