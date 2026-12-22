#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/pull.sh, unchanged but for this line.
# CU-C8 (2026-12-14), from ../../../upstream-catchup-2026-12-07/scripts/cu-c7/pull.sh, with this
# run's container and worktree. Run on the Mac host; text only, no build tool.
# Copies the container worktree's changed and untracked files (against its HEAD) back into the
# host edit worktree, after cargo fmt or a generator ran there.
set -euo pipefail
H=${EMBEDPDF_EDIT_WORKTREE:?set EMBEDPDF_EDIT_WORKTREE to the host edit worktree}
C=embed-pdf-catchup1214; W=/workspaces/wt/CU-C8
files=$(docker exec -u node $C bash -c "cd $W && { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | sort -u")
[[ -z "$files" ]] && { echo "nothing to pull"; exit 0; }
docker exec -u node $C bash -c "cd $W && tar -cf - $(echo $files)" | tar -xf - -C "$H"
echo "pulled $(echo "$files" | wc -l | tr -d ' ') files"
