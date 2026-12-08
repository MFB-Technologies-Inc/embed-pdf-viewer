#!/usr/bin/env bash
# 2026-12-07 (CU-C7), from ../../../upstream-catchup-2026-12-01/scripts/cu-c7/sync.sh, with this run's container and worktrees. The host worktree is detached at 7b10cc2ef.
# 2026-12-01 (CU-C7), from ../../../upstream-catchup-2026-11-30/scripts/cu-c8/sync.sh. The host worktree is detached at 85b890d07, so every change since then is copied each time.
# 2026-11-30 (CU-C8), from ../../../upstream-catchup-2026-11-27/scripts/cu-c8/. Run on the Mac host; text only, no build tool.
# Copies the host edit worktree's changed and untracked files into the container worktree, with
# fresh mtimes (tar -m), as the container user. Deleted files are removed there too.
set -euo pipefail
# EMBEDPDF_EDIT_WORKTREE is the host edit worktree (CU-C7 used .claude/worktrees/c7-1207-edit of the viewer repo).
H=${EMBEDPDF_EDIT_WORKTREE:?set EMBEDPDF_EDIT_WORKTREE to the host edit worktree}
cd "$H"
files=$( { git diff --name-only HEAD; git ls-files --others --exclude-standard; } | sort -u)
present=(); gone=()
for f in $files; do if [[ -e "$f" ]]; then present+=("$f"); else gone+=("$f"); fi; done
if ((${#present[@]})); then COPYFILE_DISABLE=1 tar --no-xattrs -cf - "${present[@]}" | docker exec -i -u node embed-pdf-catchup1207 tar -xmf - -C /workspaces/wt/CU-C7; fi
for f in "${gone[@]:-}"; do [[ -n "$f" ]] && docker exec -u node embed-pdf-catchup1207 rm -f "/workspaces/wt/CU-C7/$f"; done
echo "synced ${#present[@]} files, removed ${#gone[@]}"
