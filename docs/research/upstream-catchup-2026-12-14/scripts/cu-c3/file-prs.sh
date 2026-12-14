#!/usr/bin/env bash
# CU-C3 (2026-12-14), new.
# usage: file-prs.sh <checkout>  every non-test file under packages/ (engine, plugin) that
# 00d5eaf190..5c27704b47 changed, with the PRs whose merges brought its commits (first-parent merge
# subjects "Merge pull request #N"), and its line counts (added, deleted).
W=$1; R=00d5eaf190..5c27704b47
declare -A PR
while read -r m; do
  n=$(git -C $W log -1 --format=%s $m | grep -oE '#[0-9]+' | head -1)
  for c in $(git -C $W rev-list $m^1..$m^2); do PR[$c]=$n; done
done < <(git -C $W rev-list --first-parent --merges $R)
git -C $W diff --numstat $R -- packages/engine packages/plugin | grep -vE '/test/|conformance/|\.test\.|/dist/|runtime-src|pdf-functions.generated|engine-runtime-build' | while read -r a d f; do
  prs=$(for c in $(git -C $W rev-list $R -- "$f"); do echo "${PR[$c]:-?}"; done | sort -u | tr '\n' ' ')
  printf '%s\t+%s -%s\t%s\n' "$f" "$a" "$d" "$prs"
done
