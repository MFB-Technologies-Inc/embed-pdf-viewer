#!/usr/bin/env bash
# CU-FX (2026-12-07). usage: with-target.sh <target dir> <command...>
# The CU-C7 worktree's `target` link points at the amd64 container's /workspaces/target-x64; the
# .NET test project and epdf-web's build.sh read the native library and the wasm from
# <checkout>/target. Point the link at <target dir> for the command, then back.
set -uo pipefail
cd /workspaces/wt/CU-C7
T=$1; shift
ln -sfn "$T" target
"$@"
STATUS=$?
ln -sfn /workspaces/target-x64 target
exit $STATUS
