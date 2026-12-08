# CU-FX (2026-12-07): the mutation for F7's RED. The signature plugin forgets the close:
# while_wanted no longer races the lifetime, validate() no longer checks is_open, and publish
# no longer checks is_open. Run in the container worktree; undo with git checkout.
p = "/workspaces/wt/CU-C7/crates/plugins/signature/src/sync/validation.rs"
s = open(p).read()
for old, new in [
    ("self.cancellable(signal, self.cx().while_open(task))", "self.cancellable(signal, task) // MUTATION"),
    ("            if !this.cx().is_open() {\n                return Err(plugin_error(", "            if false { // MUTATION\n                return Err(plugin_error("),
    ("        if self.cx().is_open() {\n            self.0\n                .events", "        if true { // MUTATION\n            self.0\n                .events"),
]:
    assert s.count(old) == 1, old
    s = s.replace(old, new)
open(p, "w").write(s)
