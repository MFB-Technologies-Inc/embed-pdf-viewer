# CU-FX (2026-12-07): mut-f7.py's three changes, and the background judgement publishes without
# its newest-wins lane's commit (`run.commit`). Undo with git checkout.
import runpy
runpy.run_path("/workspaces/wt/CU-C7/docs/research/upstream-catchup-2026-12-07/scripts/cu-fx/mut-f7.py")
p = "/workspaces/wt/CU-C7/crates/plugins/signature/src/sync/validation.rs"
s = open(p).read()
old = "run.commit(|| this.publish(&verdicts));"
assert s.count(old) == 1
open(p, "w").write(s.replace(old, "{ let _ = &run; this.publish(&verdicts); } // MUTATION"))
