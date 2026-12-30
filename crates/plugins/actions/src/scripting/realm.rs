//! `scripting/realm.ts`: the one per-document script host. Policy decides
//! whether a realm factory exists; the factory mints this document's realm
//! and, on demand, detached realms and scratch realms of this document: one
//! environment, any number of isolated realms.

use std::rc::Rc;

use epdf_acrojs::{ScriptHost, ScriptOutput, ScriptTransaction, ScriptWorldInput};

use crate::ActionsCapability;
use crate::host_contract::{
    DetachedScriptRealm, ScratchScriptRealm, ScriptRealmPort, ScriptRealmTarget,
};

/// What the start-up scripts leave when they may do nothing: their functions,
/// and what went wrong.
fn without_effects(output: ScriptOutput) -> ScriptOutput {
    ScriptOutput {
        form_effects: Vec::new(),
        annot_effects: Vec::new(),
        ui_effects: Vec::new(),
        ..output
    }
}

impl ActionsCapability {
    fn port(
        &self,
        host: ScriptHost,
        wrap: impl Fn(ScriptTransaction) -> ScriptTransaction + 'static,
    ) -> Option<ScriptRealmPort> {
        let budget = self.0.realms.as_ref()?.budget.clone();
        Some(ScriptRealmPort { host, wrap: Rc::new(wrap), budget })
    }

    /// The start-up scripts always run in the realm, since the other scripts
    /// need the functions they define, and they run again in a realm built
    /// anew after a script broke it. What they change and ask for counts once:
    /// as the document opens, or with the first script when that comes
    /// earlier, and only when the document may do something by itself then.
    fn starting_once(&self) -> impl Fn(ScriptTransaction) -> ScriptTransaction + 'static {
        let weak = self.weak();
        move |transaction| {
            let weak = weak.clone();
            transaction.with_boot_output(move |output| {
                let counts = ActionsCapability::upgrade(&weak).is_some_and(|this| {
                    let counts = this.0.start_up_counts.get() && this.starts_scripts();
                    this.end_start_up();
                    counts
                });
                if counts { output } else { without_effects(output) }
            })
        }
    }

    /// `this.pageNum` is the page that shows, also for a script another plugin
    /// runs in a realm of this document. Without a Stage it's the page the
    /// script belongs to. An action's script doesn't pass here: its world has
    /// the page already, read together with that page's annotations.
    fn at_shown_page(&self) -> impl Fn(ScriptTransaction) -> ScriptTransaction + 'static {
        let weak = self.weak();
        move |transaction| {
            let weak = weak.clone();
            transaction.with_world(move |world| {
                let shown =
                    ActionsCapability::upgrade(&weak).and_then(|this| this.shown_page_index());
                ScriptWorldInput { page_number: shown.or(world.page_number), ..world }
            })
        }
    }

    /// This document's realm, as its own actions run in it.
    pub(crate) fn own_realm(&self) -> Option<ScriptRealmPort> {
        self.port(self.0.script_host.clone()?, self.starting_once())
    }

    /// The document has opened: what its start-up scripts didn't do by now
    /// stays out.
    pub(crate) fn end_start_up(&self) {
        self.0.start_up_counts.set(false);
    }

    /// Did `javascript.enabled` take effect: a script realm exists for this
    /// document.
    pub fn is_scripting_enabled(&self) -> bool {
        self.0.script_host.is_some()
    }

    /// Host lens: this document's realm, present only with scripting on (its
    /// presence is the form plugin's "scripting on" signal).
    pub fn script_realm(&self) -> Option<ScriptRealmPort> {
        let (once, here) = (self.starting_once(), self.at_shown_page());
        self.port(self.0.script_host.clone()?, move |transaction| here(once(transaction)))
    }

    /// Host lens: mint a realm for a detached document under this document's
    /// policy and environment (the same sandbox factory, identity, clock and
    /// budget; a fresh sandbox). `None` with scripting off, where the
    /// TypeScript member is absent. The caller owns the realm and surfaces its
    /// results with `realm: 'detached'`.
    pub fn create_detached_script_realm(
        &self,
        target: ScriptRealmTarget,
    ) -> Option<DetachedScriptRealm> {
        self.0.script_host.as_ref()?;
        let host = self.0.realms.as_ref()?.realm_for(target);
        Some(DetachedScriptRealm { port: self.port(host, |transaction| transaction)? })
    }

    /// Host lens: mint a realm for this document with a sandbox of its own:
    /// the policy, environment and name-tree scripts of
    /// [`script_realm`](Self::script_realm), and isolated globals. For a
    /// question asked of the document's scripts that must leave the
    /// document's realm as it is (the form plugin's check of the values a
    /// form holds). The name-tree scripts are all that runs when it starts:
    /// the open action and the page actions run in the document's realm, when
    /// dispatch fires them. `None` with scripting off, where the TypeScript
    /// member is absent. The caller owns the returned realm's lifetime.
    pub fn create_scratch_script_realm(&self) -> Option<ScratchScriptRealm> {
        if !self.can_create_scratch_script_realm() {
            return None;
        }
        let own = self.0.own.clone()?;
        let host = self.0.realms.as_ref()?.realm_for(own);
        Some(ScratchScriptRealm { port: self.port(host, self.at_shown_page())? })
    }

    /// Whether [`create_scratch_script_realm`](Self::create_scratch_script_realm)
    /// is there to call (the TypeScript's `createScratchScriptRealm` member is
    /// present): scripting is on. Asking mints nothing.
    pub fn can_create_scratch_script_realm(&self) -> bool {
        self.0.script_host.is_some() && self.0.realms.is_some() && self.0.own.is_some()
    }
}
