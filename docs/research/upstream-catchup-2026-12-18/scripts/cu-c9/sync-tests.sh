#!/usr/bin/env bash
# CU-C1R (2026-12-18): copied from ../../upstream-catchup-2026-12-14/scripts/cu-c9/sync-tests.sh, unchanged but for this line.
# CU-C9 (2026-12-14), new. Run on the Mac host, after framework.sh. The Swift sync tests on macOS
# arm64 through `swift test`, against the local framework.
# usage: sync-tests.sh <checkout> <log dir> <label>      the tests as the checkout stands
#        sync-tests.sh <checkout> <log dir> --mutants    once per mutant of mutate.py, each undone after
set -uo pipefail
C="$(cd "$1" && pwd)"; L="$2"; S="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$L"
run() {
  (cd "$C/platforms/apple/EmbedPDF" && EMBEDPDF_PREBUILT_ENGINE=local swift test --filter SyncTests) > "$L/$1.log" 2>&1
  echo "== $1: exit=$?"
  grep -E "error:|^(✔|✘) Test .*(passed|failed) after|^(✔|✘) Test run|recorded an issue" "$L/$1.log" | cut -c1-260
}
if [[ "$3" == --mutants ]]; then
  [[ -z "$(git -C "$C" status --short -- platforms/apple/EmbedPDF/Sources)" ]] || { echo "commit the sources first" >&2; exit 2; }
  for m in $(python3 -I "$S/mutate.py" --list); do
    f="$(python3 -I "$S/mutate.py" "$C" "$m" | sed 's/^[^:]*: //')"
    run "red-$m"
    git -C "$C" checkout -- "$f"
  done | tee "$L/mutants.txt"
else
  run "$3" | tee "$L/$3.txt"
fi
