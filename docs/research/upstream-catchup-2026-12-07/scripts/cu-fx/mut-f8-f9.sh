#!/usr/bin/env bash
# CU-FX (2026-12-07): the RED for F8's and F9's new rows, by mutation of
# crates/plugins/annotation/src/tools/handlers.rs, each with its own epdf-web build, then the
# file restored and the payload rebuilt clean. cancel-commits: the draw handler's cancel lands
# the draft as its up would (F8). place-up: the place handler's up keeps the ghost, CU-C6's
# mut-place-up.py on this worktree (F9).
# usage: mut-f8-f9.sh   in the arm64 container (logs: /workspaces/logs/CU-FX/mut-<name>.log)
set -uo pipefail
S=/workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts
F=crates/plugins/annotation/src/tools/handlers.rs
cd /workspaces/wt/CU-C7
for m in cancel-commits place-up; do
  git checkout -- "$F"
  case $m in
    cancel-commits) python3 - "$F" <<'PY'
import sys
p = sys.argv[1]; s = open(p).read()
old = """    fn on_pointer_cancel(&self, _sample: &PointerSample) {
        self.drawing_poly.set(false);"""
assert s.count(old) == 1
open(p, "w").write(s.replace(old, """    fn on_pointer_cancel(&self, _sample: &PointerSample) {
        if self.origin.borrow().is_some() {
            // MUTATION: the cancel lands the draft as the up would
            self.on_pointer_up(_sample);
            return;
        }
        self.drawing_poly.set(false);"""))
PY
    ;;
    place-up) sed 's|/workspaces/wt/CU-C2/|/workspaces/wt/CU-C7/|' $S/cu-c6/mut-place-up.py | python3 - ;;
  esac
  echo "$m: $(grep -c MUTATION "$F") mutated lines"
  bash $S/cu-fx/corewasm.sh mut-$m build test/pointer-sources.test.ts
done
git checkout -- "$F"; git status --short "$F"
bash $S/cu-fx/corewasm.sh mut-clean build test/pointer-sources.test.ts
