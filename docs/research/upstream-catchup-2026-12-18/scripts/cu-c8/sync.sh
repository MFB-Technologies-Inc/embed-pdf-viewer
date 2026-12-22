#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c8/sync.sh, unchanged but for this line.
# CU-C8 (2026-12-14), from ../../../upstream-catchup-2026-12-07/scripts/cu-c7/sync.sh, with this
# run's container and worktree. Run on the Mac host; text only, no build tool.
# Copies the host edit worktree's changed and untracked files (against its HEAD, 5631b99d9, so
# every change since then each time) into /workspaces/wt/CU-C8, with fresh mtimes (tar -m), as the
# container user. Deleted files are removed there too.
set -euo pipefail
# EMBEDPDF_EDIT_WORKTREE is the host edit worktree (.claude/worktrees/c8-1214-edit of the viewer repo).
H=${EMBEDPDF_EDIT_WORKTREE:?set EMBEDPDF_EDIT_WORKTREE to the host edit worktree}
C=embed-pdf-catchup1214; W=/workspaces/wt/CU-C8
cd "$H"
files=$( { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | sort -u)
present=(); gone=()
for f in $files; do if [[ -e "$f" ]]; then present+=("$f"); else gone+=("$f"); fi; done
if ((${#present[@]})); then COPYFILE_DISABLE=1 tar --no-xattrs -cf - "${present[@]}" | docker exec -i -u node $C tar -xmf - -C $W; fi
for f in "${gone[@]:-}"; do [[ -n "$f" ]] && docker exec -u node $C rm -f "$W/$f"; done
echo "synced ${#present[@]} files, removed ${#gone[@]}"
