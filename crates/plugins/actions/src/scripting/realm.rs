//! `scripting/realm.ts`: the one per-document script host. Policy decides
//! whether a realm factory exists; the factory mints this document's realm
//! and, on demand, detached realms and scratch realms of this document: one
//! environment, any number of isolated realms.

use crate::ActionsCapability;
use crate::host_contract::{
    DetachedScriptRealm, ScratchScriptRealm, ScriptRealmPort, ScriptRealmTarget,
};

impl ActionsCapability {
    /// Did `javascript.enabled` take effect: a script realm exists for this
    /// document.
    pub fn is_scripting_enabled(&self) -> bool {
        self.0.script_host.is_some()
    }

    /// Host lens: this document's realm, present only with scripting on (its
    /// presence is the form plugin's "scripting on" signal).
    pub fn script_realm(&self) -> Option<ScriptRealmPort> {
        let host = self.0.script_host.clone()?;
        let realms = self.0.realms.as_ref()?;
        Some(ScriptRealmPort { host, budget: realms.budget.clone() })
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
        let realms = self.0.realms.as_ref()?;
        let host = realms.realm_for(target);
        Some(DetachedScriptRealm { port: ScriptRealmPort { host, budget: realms.budget.clone() } })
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
        let realms = self.0.realms.as_ref()?;
        let own = self.0.own.clone()?;
        let host = realms.realm_for(own);
        Some(ScratchScriptRealm { port: ScriptRealmPort { host, budget: realms.budget.clone() } })
    }

    /// Whether [`create_scratch_script_realm`](Self::create_scratch_script_realm)
    /// is there to call (the TypeScript's `createScratchScriptRealm` member is
    /// present): scripting is on. Asking mints nothing.
    pub fn can_create_scratch_script_realm(&self) -> bool {
        self.0.script_host.is_some() && self.0.realms.is_some() && self.0.own.is_some()
    }
}
