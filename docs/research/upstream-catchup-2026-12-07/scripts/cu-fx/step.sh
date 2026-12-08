#!/usr/bin/env bash
# CU-FX (2026-12-07, fix wave 2). usage: step.sh <log name> <command...>   in the arm64 container.
# One TDD or check step: the command's output to $L/<log name>.log, its exit code and the
# lines that say what happened (cargo's results, errors, panics, vitest's totals) on stdout.
set -uo pipefail
source /workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-fx/env.sh
NAME=$1; shift
LOG=$L/$NAME.log
{ echo "checkout $(git rev-parse --short HEAD) $(git status --short -uno | wc -l) dirty; $*"; "$@"; } > "$LOG" 2>&1
STATUS=$?
echo "$NAME exit=$STATUS"
sed 's/\x1b\[[0-9;]*m//g' "$LOG" | grep -E "^test result:|^error(\[|:)|panicked|^test .* \.\.\. (FAILED|ok)$|^ +(Tests|Test Files) |×|FAIL |^---- " | head -${STEP_LINES:-40}
exit $STATUS
