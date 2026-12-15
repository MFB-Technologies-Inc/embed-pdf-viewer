//! `services/store.ts`: the busy bracket and the engine doors every area
//! needs.

use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::Promise;

use crate::controller::SignatureCapability;
use crate::model::set_busy;

impl SignatureCapability {
    /// `withBusy(work)`: busy while `work` runs, whatever it answers, and
    /// until every signing and fill that overlaps it has ended.
    pub(crate) fn with_busy<T: Clone + 'static>(
        &self,
        work: impl FnOnce() -> Promise<T> + 'static,
    ) -> Promise<T> {
        let this = self.clone();
        Promise::spawn(async move {
            let running = this.0.running.get();
            this.0.running.set(running + 1);
            if running == 0 {
                this.update_state(|s| set_busy(s, true));
            }
            let outcome = work().await;
            // One that ends while another still runs, such as a mark
            // replaced while `finish()` waits for its key, leaves `busy` as
            // it is. A document that closed meanwhile has no state left to
            // write.
            let running = this.0.running.get() - 1;
            this.0.running.set(running);
            if running == 0 && this.cx().is_open() {
                this.update_state(|s| set_busy(s, false));
            }
            outcome
        })
    }

    /// `requireSignatures()`: the document, which has the signatures service;
    /// `unsupported` without it.
    pub(crate) fn require_signatures(&self) -> Result<Rc<dyn DocumentHandle>, Error> {
        let doc = self.cx().doc()?;
        // A closed handle has nothing left to ask, so it answers no. What is
        // then called on it is refused `instance-closed`, as upstream's is.
        if !doc.has("signatures") && self.cx().is_open() {
            return Err(plugin_error(
                code::UNSUPPORTED,
                "signature",
                "this engine does not implement signatures",
                None,
                None,
            ));
        }
        Ok(doc)
    }

    /// `documentId()`: `not-ready` without one.
    pub(crate) fn document_id(&self) -> Result<String, Error> {
        self.cx()
            .document_id()
            .map(str::to_string)
            .ok_or_else(|| plugin_error(code::NOT_READY, "signature", "no document id", None, None))
    }
}
