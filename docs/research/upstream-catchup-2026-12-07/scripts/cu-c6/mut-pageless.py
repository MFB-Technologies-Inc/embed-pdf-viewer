# CU-C6 (2026-12-07), fix round 1: a mutation for d2mut.sh. The annotation hover and the
# stamp ghost survive a page-less move (the edit handler on_hover and follow_ghost).
p="/workspaces/wt/CU-C2/crates/plugins/annotation/src/tools/handlers.rs"
s=open(p).read()
old="""    fn on_hover(&self, sample: &PointerSample) {
        let Some(core) = self.core.upgrade() else { return };
        // While a shape waits"""
assert s.count(old)==1
s=s.replace(old,"""    fn on_hover(&self, sample: &PointerSample) {
        let Some(core) = self.core.upgrade() else { return };
        if sample.page.is_none() { return; } // MUTATION
        // While a shape waits""")
old="""        _ => core.clear_ghost(),
    }
}

/// `createPlaceHandler"""
assert s.count(old)==1
s=s.replace(old,"""        Some(_) => core.clear_ghost(),
        None => {} // MUTATION
    }
}

/// `createPlaceHandler""")
open(p,"w").write(s)
