#!/usr/bin/env bash
# CU-C3 (2026-12-14), new.
# usage: h3.sh <checkout>  the blob of each file that holds H3's guards at the merge base, upstream's
# tip, plugins, the merge and HEAD, then the guard lines themselves at HEAD.
W=$1
F="packages/core/annotation/src/update/edit.ts packages/core/annotation/src/update/edit-commit.ts packages/core/annotation/src/update/session.ts"
for f in $F; do
  for r in 00d5eaf190 5c27704b47 237155ff0f 9f7c2479f HEAD; do printf '%s\t%s\t%s\n' "$f" "$r" "$(git -C $W rev-parse --short=9 $r:$f)"; done
done
echo "# upstream's range in packages/core/annotation:"; git -C $W diff --stat 00d5eaf190 5c27704b47 -- packages/core/annotation
echo "# guards at HEAD:"
grep -n "record && measurementOf\|if (!record)\|!record\b" $W/packages/core/annotation/src/update/edit-commit.ts
grep -n "forget" $W/packages/core/annotation/src/update/session.ts
