#!/usr/bin/env bash
# CU-C6 (2026-12-07), fix round 1: packages/core-wasm/test/pointer-sources.test.ts under three
# mutations of crates/plugins/annotation/src/tools/handlers.rs, each with its own epdf-web build:
# pageless (mut-pageless.py: the annotation hover and the ghost survive a page-less move),
# place-up (mut-place-up.py: the place handler's up keeps the ghost) and both. The file is
# restored with git checkout and the payload rebuilt clean at the end.
# usage: d2mut.sh   (logs: /workspaces/logs/CU-C6/fix1-mut-<name>.log)
set -uo pipefail
W=/workspaces/wt/CU-C2; S=/workspaces/scripts/cu-c6; L=/workspaces/logs/CU-C6
F=crates/plugins/annotation/src/tools/handlers.rs
cd "$W"
export PATH="/workspaces/bin:/home/node/.cargo/bin:$PATH" CARGO_TARGET_DIR=/workspaces/target CARGO_BUILD_JOBS=4 CI=true
build() { pnpm --filter @embedpdf/core-wasm run build:wasm > "$L/fix1-build-$1.log" 2>&1 || { echo "build $1 failed"; exit 1; }; }
run() {
  (cd packages/core-wasm && timeout 600 npx vitest run test/pointer-sources.test.ts > "$L/fix1-mut-$1.log" 2>&1)
  echo "== $1: $(grep -E '^ +Tests ' "$L/fix1-mut-$1.log" | sed 's/\x1b\[[0-9;]*m//g')"
  grep -E '×' "$L/fix1-mut-$1.log" | sed 's/\x1b\[[0-9;]*m//g; s/ [0-9]*ms$//'
}
for m in pageless place-up both; do
  git checkout -- "$F"
  case $m in
    pageless) python3 $S/mut-pageless.py ;;
    place-up) python3 $S/mut-place-up.py ;;
    both) python3 $S/mut-pageless.py && python3 $S/mut-place-up.py ;;
  esac
  grep -c MUTATION "$F"
  build "$m"; run "$m"
done
git checkout -- "$F"; git status --short "$F"
build clean
(cd packages/core-wasm && timeout 600 npx vitest run test/pointer-sources.test.ts > "$L/fix1-clean.log" 2>&1)
echo "== clean: $(grep -E '^ +Tests ' "$L/fix1-clean.log" | sed 's/\x1b\[[0-9;]*m//g')"
