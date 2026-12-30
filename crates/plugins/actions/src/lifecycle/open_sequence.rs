//! `lifecycle/open-sequence.ts`: the §3.9 document-open sequence and its
//! latch. It fires once at the earliest of a UI adapter installing or the
//! first user-origin dispatch (`auto`), at bring-up (`headless`), or never
//! (`off`, which still releases the page barrier). D1's ordering law: the
//! sequence runs before the first verb-shaped document event.

use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::rt::{self, Promise};
use serde_json::{Value, json};

use crate::ActionsCapability;
use crate::contract::{
    ActionDiagnostic, ActionDiagnosticCode, ActionSource, ActionStepResult, ActionTriggerResult,
    ActionUiAdapter, Disposer, OpenSequence, OpenSequenceCompletedEvent,
};
use crate::dispatch::fold::fold_steps;
use crate::lifecycle::opening::opening_context;
use crate::services::{DiagnosticPlace, get, truthy};

impl ActionsCapability {
    /// The `openSequence` setting, read when it decides: it applies until
    /// the sequence has run.
    fn open_sequence_mode(&self) -> OpenSequence {
        self.settings_now().open_sequence
    }

    /// The sequence body, inside the queue; callers set `open_fired`.
    pub(crate) async fn run_open_sequence_op(self) -> ActionTriggerResult {
        let mut diagnostics = Vec::new();
        let mut steps: Vec<ActionStepResult> = Vec::new();
        let lifecycle_ctx = opening_context();
        let attempt: Result<(), Error> = async {
            let snapshot = self.read_document_actions().await?.unwrap_or(Value::Null);
            if let Some(destination) = get(&snapshot, "openDestination").filter(|d| truthy(Some(d)))
            {
                // The initial view reuses the whole spine as a synthesized
                // lifecycle goto.
                let tree = json!({
                    "root": { "type": "goto", "subtype": "GoTo", "destination": destination, "next": [] },
                    "incomplete": false,
                    "warnings": [],
                });
                let result =
                    rt::returned(self.clone().run_and_emit(tree.clone(), lifecycle_ctx.clone(), None))
                        .await?;
                steps.push(ActionStepResult { source: ActionSource::Document, tree, result });
            }
            if let Some(open_action) = get(&snapshot, "openAction")
                && (truthy(get(open_action, "root")) || truthy(get(open_action, "incomplete")))
            {
                let tree = open_action.clone();
                let result =
                    rt::returned(self.clone().run_and_emit(tree.clone(), lifecycle_ctx.clone(), None))
                        .await?;
                steps.push(ActionStepResult { source: ActionSource::Document, tree, result });
            }
            Ok(())
        }
        .await;
        if let Err(error) = attempt {
            let diagnostic = ActionDiagnostic::new(
                ActionDiagnosticCode::TriggerFailed,
                format!("open sequence failed: {}", error.message),
            );
            diagnostics.push(diagnostic.clone());
            self.report_diagnostic(&diagnostic, &DiagnosticPlace::source(ActionSource::Document));
        }
        // Release after the document steps, on every path. Page-open emission
        // enqueues behind this op.
        self.release_barrier(true);
        let result = fold_steps(steps, diagnostics);
        self.0
            .events
            .open_sequence_completed
            .emit(&OpenSequenceCompletedEvent { result: result.clone() });
        result
    }

    /// OpenAction never runs after a WillSave, WillPrint or WillClose script:
    /// an armed-but-unfired sequence runs inline first.
    pub(crate) async fn ensure_open_sequence_before_doc_event(self) {
        if self.0.open_fired.get() || self.open_sequence_mode() == OpenSequence::Off {
            return;
        }
        self.0.open_fired.set(true);
        rt::returned(self.clone().run_open_sequence_op()).await;
    }

    fn maybe_fire_open_sequence(&self) {
        if self.0.open_fired.get() {
            return;
        }
        if self.open_sequence_mode() == OpenSequence::Off {
            // The sequence never runs, but feeds must not buffer forever.
            self.0.open_fired.set(true);
            self.release_barrier(false);
            return;
        }
        if self.open_sequence_mode() != OpenSequence::Headless && !self.0.saw_someone.get() {
            return;
        }
        self.0.open_fired.set(true);
        let this = self.clone();
        let _ = self
            .0
            .queue
            .run(move || Ok(Promise::spawn(async move { Ok(this.run_open_sequence_op().await) })));
    }

    /// `noteSomeone()`: someone may be looking at the document, so what
    /// `auto` waits for is here.
    fn note_someone(&self) {
        if !self.0.saw_someone.replace(true) {
            self.maybe_fire_open_sequence();
        }
    }

    pub(crate) fn note_user_activity(&self) {
        self.reset_cascade();
        self.note_someone();
    }

    /// Claim the one-shot open for a dispatched document-open trigger: false
    /// when it already fired.
    pub(crate) fn claim_open_sequence(&self) -> bool {
        if self.0.open_fired.get() {
            return false;
        }
        self.0.open_fired.set(true);
        true
    }

    /// Arm the latch at bring-up: fires now for `headless`, releases the
    /// barrier for `off`, waits for a sign of someone for `auto`.
    pub(crate) fn arm_open_sequence(&self) {
        self.maybe_fire_open_sequence();
    }

    /// Install the app's handlers for this document. A handler wins over the
    /// function the app gave the viewer and over the viewer's own way; one
    /// left out goes on to them. With several adapters, the newest that has a
    /// handler runs it, and the disposer takes out this adapter alone. An
    /// adapter nobody takes out stays until the document closes, and gets
    /// what the newer ones leave out.
    ///
    /// `None` takes out all of them and turns the viewer's own way off for
    /// this document: no website, no message, no script that goes to a page.
    /// A function the app gave the viewer still runs. The disposer turns it on
    /// again.
    ///
    /// Installing an adapter also starts the document's opening actions.
    pub fn set_ui_adapter(&self, adapter: Option<Rc<ActionUiAdapter>>) -> Disposer {
        let Some(adapter) = adapter else { return self.0.ui.turn_off() };
        let remove = self.0.ui.install(adapter);
        self.note_someone();
        remove
    }
}
