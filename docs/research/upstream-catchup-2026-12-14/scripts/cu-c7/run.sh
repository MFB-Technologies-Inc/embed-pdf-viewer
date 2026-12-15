#!/usr/bin/env bash
# run one command in the CU-C7 checkout with the job environment; output to /workspaces/logs/CU-C7/<log>
set -uo pipefail
W=/workspaces/wt/CU-C7; LOG=/workspaces/logs/CU-C7/$1; shift
cd "$W" || exit 2
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CI=true NPM_TOKEN="" TZ=UTC
export PDF_RUNTIME_LIB_DIR=$W/packages/engine/runtime/build/libpdfium
export LD_LIBRARY_PATH=$W/packages/engine/runtime/build/libpdfium/linux-x64/lib
export CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=6 CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
mkdir -p "$(dirname "$LOG")"
"$@" > "$LOG" 2>&1; e=$?
echo "exit=$e" >> "$LOG"; tail -${TAILN:-25} "$LOG"; exit $e
