#!/usr/bin/env bash
# CU-R (2026-12-29): copied from ../../upstream-catchup-2026-12-18/scripts/runtime-verify.sh, with this run's commits
# (F e7735d392, U 66a4f21c7, B 2efde111cd).
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/runtime-verify.sh, with this run's commits
# (F 97f36fbb2, U 2efde111cd, B 4e1acb1cf).
# CU-C1 (2026-12-14): 2026-12-07's with this run's commits (F 15ef16e5f, U 4e1acb1cf, B d70edea37).
# CU-C1 (2026-12-07): 2026-12-01's with this run's commits (F b1b66a3f9, U d70edea37, B 42f70f654).
# CU-C1 (2026-12-01) runtime verification: ancestry, fork delta, Android branch, export diff. From 2026-11-30 with this
# run's commits and a prototype diff (public-protos.py), since runtime#139 changes a signature.
set -euo pipefail
S0=$(cd "$(dirname "$0")" && pwd); cd /workspaces/runtime
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
M=$(git rev-parse HEAD); F=e7735d39292448b5ab725bf468625a9ec4eeb2da; U=66a4f21c7bc702e9c3272094d6d88c003f760d16; B=2efde111cd1f919f0c865b2697cbdee19c0e140f
echo "merge $M parents $(git log -1 --format=%P $M)"
git merge-base --is-ancestor $F $M && echo "fork tip is ancestor"
git merge-base --is-ancestor $U $M && echo "upstream is ancestor"
echo "upstream commits $B..$U: $(git rev-list --count $B..$U) ($(git rev-list --count --no-merges $B..$U) non-merge, $(git rev-list --first-parent --count $B..$U) first-parent)"
echo "--- fork delta before ($B..$F) and after ($U..$M)"
git diff --stat $B $F | tail -1
git diff --stat $U $M | tail -1
echo "--- files in fork delta after"; git diff --name-status $U $M
echo "--- epdf_secure_random.cpp platform branches"
for r in $B $U $M; do echo "$r:"; git show $r:core/fxcrt/epdf_secure_random.cpp | grep -nE '^#(if|elif|else|error)' ; done
echo "--- export diff (EPDF*/FPDF* declared in public/*.h)"
ex() { git grep -hoE '\b(EPDF|FPDF)[A-Za-z0-9_]*[[:space:]]*\(' $1 -- 'public/*.h' | sed -E 's/[[:space:]]*\($//' | sort -u; }
for r in $B $F $U $M; do ex $r > "$T/ex.$r"; done
for r in $B $F $U $M; do echo "$r EPDF=$(grep -c '^EPDF' "$T/ex.$r") FPDF=$(grep -c '^FPDF' "$T/ex.$r")"; done
echo "added $F->$M:"; comm -13 "$T/ex.$F" "$T/ex.$M"
echo "removed $F->$M:"; comm -23 "$T/ex.$F" "$T/ex.$M"
echo "--- public/ files changed $F..$M"; git diff --stat $F $M -- public/
echo "--- prototypes changed (FPDF_EXPORT declarations in public/*.h, whitespace normalised)"
echo "$B->$U:"; python3 "$S0/public-protos.py" $B $U
echo "$F->$M:"; python3 "$S0/public-protos.py" $F $M
echo "--- merge's public/ identical to upstream's"; git diff --quiet $U $M -- public/ && echo "yes"
