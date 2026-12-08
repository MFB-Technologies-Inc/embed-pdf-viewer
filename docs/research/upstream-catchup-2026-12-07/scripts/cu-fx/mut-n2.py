p = "/workspaces/wt/CU-C7/crates/epdf-engine/src/host.rs"
s = open(p).read()
old_draw = "                let op_id = self.notice_op_id(body)?;\n                let input: f::signature::mutator::SignaturePrepareInput"
assert s.count(old_draw) == 1
s = s.replace(old_draw, "                let input: f::signature::mutator::SignaturePrepareInput")
gate = "                let session = self.sessions.session(&key)?;\n                // A timestamp with no field"
assert s.count(gate) == 1
s = s.replace(gate, "                let op_id = self.notice_op_id(body)?; // MUTATION: before the gate\n" + gate)
open(p, "w").write(s)
