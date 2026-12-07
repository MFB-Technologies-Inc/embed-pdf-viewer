# CU-C6 (2026-12-07), fix round 1: a mutation for d2mut.sh. The place handler on_pointer_up
# keeps the ghost.
p = "/workspaces/wt/CU-C2/crates/plugins/annotation/src/tools/handlers.rs"
s = open(p).read()
old = """    fn on_pointer_up(&self, _sample: &PointerSample) {
        if let Some(core) = self.core.upgrade() {
            core.clear_ghost();
        }
    }
    fn on_pointer_cancel(&self, _sample: &PointerSample) {
        if let Some(core) = self.core.upgrade() {
            core.clear_ghost();
        }
    }
    fn on_hover(&self, sample: &PointerSample) {
        if let Some(core) = self.core.upgrade() {
            follow_ghost(&core, &self.interaction, sample);"""
assert s.count(old) == 1
s = s.replace(old, old.replace("""    fn on_pointer_up(&self, _sample: &PointerSample) {
        if let Some(core) = self.core.upgrade() {
            core.clear_ghost();
        }""", """    fn on_pointer_up(&self, _sample: &PointerSample) {
        if let Some(_core) = self.core.upgrade() {
            // MUTATION: the place handler's up keeps the ghost
        }""", 1))
open(p, "w").write(s)
