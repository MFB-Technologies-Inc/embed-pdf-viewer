#!/usr/bin/env bash
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/pull.sh, with this run's container and worktrees. The host worktree is detached at 7b10cc2ef.
# 2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/pull.sh. The host worktree is detached at 85b890d07, so every change since then is copied each time.
# 2026-11-30 (CU-C8), from ../../../upstream-catchup-2026-11-27/scripts/cu-c8/. Run on the Mac host; text only, no build tool.
# Copies the container worktree's changed and untracked files back into the host edit worktree
# (after cargo fmt or a generator ran there).
set -euo pipefail
# EMBEDPDF_EDIT_WORKTREE is the host edit worktree (CU-C7 used .claude/worktrees/c7-1207-edit of the viewer repo).
H=${EMBEDPDF_EDIT_WORKTREE:?set EMBEDPDF_EDIT_WORKTREE to the host edit worktree}
files=$(docker exec -u node embed-pdf-catchup1207 bash -c 'cd /workspaces/wt/CU-C7 && { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | sort -u')
[[ -z "$files" ]] && { echo "nothing to pull"; exit 0; }
docker exec -u node embed-pdf-catchup1207 bash -c "cd /workspaces/wt/CU-C7 && tar -cf - $(echo $files)" | tar -xf - -C "$H"
echo "pulled $(echo "$files" | wc -l | tr -d ' ') files"
