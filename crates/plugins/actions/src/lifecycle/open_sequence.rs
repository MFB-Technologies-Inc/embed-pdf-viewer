//! `lifecycle/open-sequence.ts`: the document-open sequence and its latch. The
//! sequence goes to the page the document opens on, runs its start-up scripts
//! (the catalog's name tree), then the catalog /OpenAction, and only then
//! releases the page-lifecycle barrier, so the first page /O fires after all
//! of them. The page comes first because the scripts' engine may still have to
//! load. It fires once: at the first sign that someone is looking (`auto`), at
//! bring-up (`headless`), or never (`off`, which still releases the barrier).
//! That sign is the stage showing a page, a first user-origin dispatch, or a
//! UI adapter installing. Unless it is off, it runs before the first
//! verb-shaped document event (/WS, /WP, /WC, ...).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::rt::{self, Promise};
use serde_json::{Value, json};

use crate::ActionsCapability;
use crate::contract::{
    ActionDiagnostic, ActionDiagnosticCode, ActionResultStatus, ActionSource, ActionStepResult,
    ActionTriggerResult, ActionUiAdapter, Disposer, OpenSequence, OpenSequenceCompletedEvent,
};
use crate::dispatch::fold::fold_steps;
use crate::host_contract::PageStateReport;
use crate::lifecycle::opening::opening_context;
use crate::services::policy::Rule;
use crate::services::ui::Installed;
use crate::services::{Diagnose, DiagnosticPlace, get, str_of, truthy};

/// What a document names to open on.
enum OpeningView {
    /// Its destination, as a tree to run.
    Destination(Value),
    /// Its opening action, which only goes there.
    Action(Value),
}

/// The page the document opens on, or `None` when it names none. A destination
/// and a lone GoTo action say the same thing (ISO 32000-2 Table 29,
/// /OpenAction).
fn opening_view(snapshot: &Value) -> Option<OpeningView> {
    if let Some(destination) = get(snapshot, "openDestination").filter(|d| truthy(Some(d))) {
        return Some(OpeningView::Destination(json!({
            "root": { "type": "goto", "subtype": "GoTo", "destination": destination, "next": [] },
            "incomplete": false,
            "warnings": [],
        })));
    }
    let action = get(snapshot, "openAction")?;
    let root = get(action, "root")?;
    let goes_on = get(root, "next").and_then(Value::as_array).is_some_and(|next| !next.is_empty());
    let only_goes = str_of(root, "type") == "goto" && !goes_on;
    (only_goes && !truthy(get(action, "incomplete"))).then(|| OpeningView::Action(action.clone()))
}

impl ActionsCapability {
    /// The `openSequence` setting, read when it decides: it applies until
    /// the sequence has run.
    fn open_sequence_mode(&self) -> OpenSequence {
        self.settings_now().open_sequence
    }

    /// Run the document's start-up scripts, when it has any: without one, the
    /// script engine isn't loaded. They follow the rule for scripts that run
    /// by themselves. What goes wrong here never keeps the opening action from
    /// running. Answers what became of them, `None` when they had no turn here.
    async fn start_scripts(
        self,
        snapshot: Rc<Value>,
        diagnose: Diagnose,
    ) -> Option<ActionResultStatus> {
        let scripts = get(&snapshot, "nameTreeScripts").and_then(Value::as_array);
        if scripts.is_none_or(Vec::is_empty) {
            return None;
        }
        if !self.permits(Rule::Javascript, opening_context().origin, &diagnose) {
            return Some(ActionResultStatus::Inert);
        }
        // Boxed: a start-up script can print, and printing runs the will-print
        // tree, which waits for this sequence.
        match rt::returned(Box::pin(self.start_own_scripts(diagnose.clone()))).await {
            Ok(status) => status,
            Err(error) => {
                diagnose(ActionDiagnostic::new(
                    ActionDiagnosticCode::TriggerFailed,
                    format!("start-up scripts: {}", error.message),
                ));
                Some(ActionResultStatus::Partial)
            }
        }
    }

    async fn run_opening(
        self,
        tree: Value,
        steps: Rc<RefCell<Vec<ActionStepResult>>>,
    ) -> Result<(), Error> {
        let result = rt::returned(self.run_and_emit(tree.clone(), opening_context(), None)).await?;
        steps.borrow_mut().push(ActionStepResult { source: ActionSource::Document, tree, result });
        Ok(())
    }

    /// The document steps of the sequence: the page it opens on, its start-up
    /// scripts, then the rest of its opening action.
    async fn run_opening_steps(
        &self,
        steps: &Rc<RefCell<Vec<ActionStepResult>>>,
        diagnostics: &Rc<RefCell<Vec<ActionDiagnostic>>>,
        start_up: &Cell<Option<ActionResultStatus>>,
    ) -> Result<(), Error> {
        // With the document's triggers off its own actions stay out; the page
        // actions still follow.
        if !self.settings_now().triggers.document {
            return Ok(());
        }
        let Some(snapshot) = self.read_document_actions().await? else { return Ok(()) };
        let snapshot = Rc::new(snapshot);
        let view = opening_view(&snapshot);
        let shows_action = matches!(view, Some(OpeningView::Action(_)));
        if let Some(OpeningView::Destination(tree) | OpeningView::Action(tree)) = view {
            rt::returned(self.clone().run_opening(tree, steps.clone())).await?;
        }
        let diagnose = self.collector(
            diagnostics,
            DiagnosticPlace::of(Some("javascript".into()), ActionSource::Document),
        );
        start_up.set(rt::returned(self.clone().start_scripts(snapshot.clone(), diagnose)).await);
        if let Some(open_action) = get(&snapshot, "openAction")
            && !shows_action
            && (truthy(get(open_action, "root")) || truthy(get(open_action, "incomplete")))
        {
            rt::returned(self.clone().run_opening(open_action.clone(), steps.clone())).await?;
        }
        Ok(())
    }

    /// The sequence body, inside the queue; callers set `open_fired`.
    pub(crate) async fn run_open_sequence_op(self) -> ActionTriggerResult {
        let diagnostics: Rc<RefCell<Vec<ActionDiagnostic>>> = Rc::default();
        let steps: Rc<RefCell<Vec<ActionStepResult>>> = Rc::default();
        let start_up = Cell::new(None);
        if let Err(error) = self.run_opening_steps(&steps, &diagnostics, &start_up).await {
            let diagnose =
                self.collector(&diagnostics, DiagnosticPlace::source(ActionSource::Document));
            diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::TriggerFailed,
                format!("open sequence failed: {}", error.message),
            ));
        }
        self.end_start_up();
        // Release after the document steps, on every path. Page-open emission
        // enqueues behind this op.
        self.release_barrier(true);
        let result = fold_steps(steps.take(), diagnostics.take(), start_up.get());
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
            self.end_start_up();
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
        self.install_ui(Installed::Fixed(adapter))
    }

    /// [`set_ui_adapter`](Self::set_ui_adapter) for an adapter whose handlers
    /// come and go while it is installed: `read` answers the ones it has now,
    /// at each call. The TypeScript reads every adapter so, as its members may
    /// be getters.
    pub fn follow_ui_adapter(&self, read: Rc<dyn Fn() -> ActionUiAdapter>) -> Disposer {
        self.install_ui(Installed::Following(read))
    }

    fn install_ui(&self, adapter: Installed) -> Disposer {
        let remove = self.0.ui.install(adapter);
        self.note_someone();
        remove
    }

    /// Host lens: the stage's page-truth push door. A page that shows is a
    /// sign of someone.
    pub fn report_page_state(&self, report: PageStateReport) {
        self.0.shown_page.note(&report);
        let placed = report.placed;
        self.take_page_state(report);
        // The report is in first: the first page /O fires for the page that
        // shows.
        if placed {
            self.note_someone();
        }
    }
}
