#!/usr/bin/env bash
# 2026-12-01 (CU-C8), from ../cu-c7/sync.sh. The host worktree is on research/catchup-2026-12-01-swift, so every change since 7cea147b0 is copied each time.
# 2026-11-30 (CU-C8), from ../../../upstream-catchup-2026-11-27/scripts/cu-c8/. Run on the Mac host; text only, no build tool.
# Copies the host edit worktree's changed and untracked files into the container worktree, with
# fresh mtimes (tar -m), as the container user. Deleted files are removed there too.
set -euo pipefail
H=/Users/andrew/repos/embed-pdf-viewer/.claude/worktrees/c8-swift
cd "$H"
files=$( { git diff --name-only 7cea147b0; git ls-files --others --exclude-standard; } | sort -u)
present=(); gone=()
for f in $files; do if [[ -e "$f" ]]; then present+=("$f"); else gone+=("$f"); fi; done
if ((${#present[@]})); then COPYFILE_DISABLE=1 tar --no-xattrs -cf - "${present[@]}" | docker exec -i -u node embed-pdf-catchup1201 tar -xmf - -C /workspaces/wt/CU-C8; fi
for f in "${gone[@]:-}"; do [[ -n "$f" ]] && docker exec -u node embed-pdf-catchup1201 rm -f "/workspaces/wt/CU-C8/$f"; done
echo "synced ${#present[@]} files, removed ${#gone[@]}"
