#!/usr/bin/env bash
# CU-FX (2026-12-07, fix wave 2). usage: corewasm.sh <log name> [build] [vitest file...]   in the arm64 container.
# As ../cu-c7/browser.sh: CU-C6's Rust-core wasm32-eh payload as npm/wasm32/lib, `build` rebuilds
# epdf-web for core-wasm (build:wasm), then vitest on the files given (all when none).
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-fx/env.sh
NAME=$1; shift
export CARGO_BUILD_JOBS=4
LIB=packages/engine/runtime/npm/wasm32/lib
[[ -f $LIB/.cu-c6-rust-core ]] || { rm -rf "$LIB"; cp -a /workspaces/logs/CU-C6/wasm/rust-core-lib "$LIB"; touch "$LIB/.cu-c6-rust-core"; }
if [[ "${1:-}" == build ]]; then
  shift
  # crates/epdf-web/scripts/build.sh reads the wasm from <checkout>/target, which in this worktree
  # is a link to the amd64 container's /workspaces/target-x64 (CU-C7): point it at this
  # container's target for the build, then back.
  ln -sfn /workspaces/target target
  pnpm --filter @embedpdf/core-wasm run build:wasm > "$L/$NAME-build.log" 2>&1
  BUILD=$?
  ln -sfn /workspaces/target-x64 target
  [[ $BUILD == 0 ]] || { echo "build:wasm failed"; tail -20 "$L/$NAME-build.log"; exit 1; }
fi
(cd packages/core-wasm && timeout 900 npx vitest run "$@") > "$L/$NAME.log" 2>&1
STATUS=$?
echo "$NAME exit=$STATUS"
sed 's/\x1b\[[0-9;]*m//g' "$L/$NAME.log" | grep -E "^ +(Tests|Test Files) |×|FAIL |AssertionError|Expected|Received|expected" | head -${STEP_LINES:-40}
exit $STATUS
