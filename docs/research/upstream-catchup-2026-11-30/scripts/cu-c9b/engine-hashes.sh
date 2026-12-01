#!/usr/bin/env bash
# CU-C9b (2026-11-30), new. The Apple, .NET and Android engine hashes at each commit given,
# each read in a throwaway detached worktree of <repo> so the job's own checkout is never moved.
# usage: engine-hashes.sh <repo> <commit>...   prints one markdown table row per commit
set -euo pipefail
REPO=$1; shift
echo "| Commit | Apple \`apple-engine-hash.sh\` | .NET \`dotnet-engine-hash.sh\` | Android \`android-engine-hash.sh\` |"
echo "|---|---|---|---|"
for c in "$@"; do
  wt=$(mktemp -d /workspaces/wt/hash-XXXXXX)
  git -C "$REPO" worktree add -q --detach "$wt" "$c"
  row="| \`$(git -C "$wt" rev-parse --short=9 HEAD)\`"
  for p in apple/apple-engine-hash.sh dotnet/dotnet-engine-hash.sh android/android-engine-hash.sh; do
    row="$row | \`$(bash "$wt/platforms/$p" | tail -1)\`"
  done
  echo "$row |"
  git -C "$REPO" worktree remove --force "$wt"
done
