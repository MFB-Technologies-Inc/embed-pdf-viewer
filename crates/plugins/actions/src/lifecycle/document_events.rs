//! `lifecycle/document-events.ts`: the verb-shaped document events
//! (WC/WS/DS/WP/DP) and the print door. One catalog lifecycle tree per
//! event, run inside the current queue operation and never failing (a
//! broken script must not cancel the user's save or print), and a print
//! request sent to the kernel's print, or, without a printer, to the
//! adapter, wrapped will-print, print, did-print under the one latch.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::settle::DownloadRead;
use epdf_kernel::signal::AbortSignal;
use serde_json::Value;

use crate::ActionsCapability;
use crate::contract::{
    ActionContext, ActionDiagnostic, ActionDiagnosticCode, ActionNodeStatus, ActionOrigin,
    ActionSource, ActionStepResult, ActionTriggerEvent, ActionTriggerResult, ActionUiAdapter,
    ActionUiContext, DocumentTriggerEvent, DocumentVerb,
};
use crate::dispatch::dispatcher::cancelled;
use crate::dispatch::fold::fold_steps;
use crate::lifecycle::opening::origin_of_request;
use crate::services::catalog::doc_event_tree_key;
use crate::services::policy::Rule;
use crate::services::{Diagnose, DiagnosticPlace, get, truthy};

/// An `async` function's `return promise`: resolved through the promise's
/// adoption, two turns after an already-settled promise.
async fn adopt<T: Clone + 'static>(promise: Promise<T>) -> Result<T, Error> {
    rt::tick().await;
    promise.reaction().await
}

impl ActionsCapability {
    /// One catalog lifecycle tree inside the current queue operation. Never
    /// fails: a read failure degrades to a diagnostic.
    async fn run_doc_event_tree_safe(
        self,
        event: DocumentTriggerEvent,
        diagnose: Diagnose,
    ) -> Option<ActionStepResult> {
        if !self.settings_now().triggers.document {
            return None;
        }
        let attempt: Result<Option<ActionStepResult>, Error> = async {
            rt::returned(self.clone().ensure_open_sequence_before_doc_event()).await;
            let snapshot = self.read_document_actions().await?;
            let tree = snapshot.as_ref().and_then(|s| get(s, doc_event_tree_key(event))).cloned();
            let runnable = tree
                .as_ref()
                .is_some_and(|t| truthy(get(t, "root")) || truthy(get(t, "incomplete")));
            let Some(tree) = tree.filter(|_| runnable) else { return Ok(None) };
            let ctx = ActionContext {
                origin: ActionOrigin::Lifecycle,
                source: ActionSource::Document,
                event: ActionTriggerEvent::Document { event },
            };
            let result =
                rt::returned(self.clone().run_and_emit(tree.clone(), ctx.into(), None)).await?;
            Ok(Some(ActionStepResult { source: ActionSource::Document, tree, result }))
        }
        .await;
        match attempt {
            Ok(step) => step,
            Err(error) => {
                diagnose(ActionDiagnostic::new(
                    ActionDiagnosticCode::TriggerFailed,
                    format!("{}: {}", event.as_str(), error.message),
                ));
                None
            }
        }
    }

    /// The dispatch-path body for a verb-shaped document event.
    pub(crate) async fn run_document_event_op(
        self,
        event: DocumentTriggerEvent,
        diagnostics: Rc<RefCell<Vec<ActionDiagnostic>>>,
        diagnose: Diagnose,
    ) -> ActionTriggerResult {
        let step = rt::returned(self.clone().run_doc_event_tree_safe(event, diagnose)).await;
        fold_steps(step.into_iter().collect(), diagnostics.borrow().clone(), None)
    }

    /// Both print paths (the Named Print verb, and script `print()` effects
    /// from the actions plane) go through here. While the latch is held a
    /// nested request is suppressed with `reentrant-print`.
    ///
    /// With the kernel's print, a request starts it and returns. The runner
    /// applied the `print` rule to the verb; a script's request
    /// (`ui_context`) meets it here.
    ///
    /// Without a printer: will-print, the adapter's `print` exactly once,
    /// did-print, with the latch reset on every path. The adapter gets every
    /// script's request and decides for itself. An adapter throw skips
    /// did-print.
    pub(crate) async fn fire_print_through_adapter(
        self,
        ui_context: Option<ActionUiContext>,
        diagnose: Diagnose,
    ) -> Result<(ActionNodeStatus, Option<String>), Error> {
        if self.0.print_latch.get() {
            diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::ReentrantPrint,
                "print request during a document print event — suppressed (one dialog per request)",
            ));
            return Ok((ActionNodeStatus::Blocked, Some("reentrant print suppressed".into())));
        }
        if !self.allows_print() {
            diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::Blocked,
                "print: doc.print is not allowed",
            ));
            return Ok((ActionNodeStatus::Blocked, Some("doc.print is not allowed".into())));
        }
        let printer = self.0.document_print.clone();
        if (printer.available)() {
            if let Some(ui) = &ui_context
                && !self.permits(Rule::Print, origin_of_request(ui), &diagnose)
            {
                return Ok((ActionNodeStatus::Blocked, None));
            }
            let started = (printer.start)();
            let diagnose = diagnose.clone();
            rt::spawn(async move {
                if let Err(error) = started.reaction().await {
                    diagnose(ActionDiagnostic::new(
                        ActionDiagnosticCode::TriggerFailed,
                        format!("print: {}", error.message),
                    ));
                }
            });
            return Ok((ActionNodeStatus::Executed, None));
        }
        let printer = |adapter: &ActionUiAdapter| adapter.print.clone();
        if self.0.ui.adapter_with(printer).is_none() {
            diagnose(ActionDiagnostic::new(
                ActionDiagnosticCode::NoAdapter,
                "print: no UI adapter installed",
            ));
            return Ok((ActionNodeStatus::NoExecutor, Some("no UI adapter installed".into())));
        }
        self.0.print_latch.set(true);
        let outcome: Result<(ActionNodeStatus, Option<String>), Error> = async {
            rt::returned(
                self.clone()
                    .run_doc_event_tree_safe(DocumentTriggerEvent::WillPrint, diagnose.clone()),
            )
            .await;
            let Some(print) = self.0.ui.adapter_with(printer) else {
                return Ok((
                    ActionNodeStatus::NoExecutor,
                    Some("UI adapter uninstalled mid-print".into()),
                ));
            };
            print(ui_context.as_ref())?;
            rt::returned(
                self.clone()
                    .run_doc_event_tree_safe(DocumentTriggerEvent::DidPrint, diagnose.clone()),
            )
            .await;
            Ok((ActionNodeStatus::Executed, None))
        }
        .await;
        self.0.print_latch.set(false);
        outcome
    }

    /// One queue operation of a save, with one script budget for all it runs.
    fn in_save_turn<T: Clone + 'static, F: Future<Output = Result<T, Error>> + 'static>(
        &self,
        body: impl FnOnce(ActionsCapability, Diagnose) -> F + 'static,
    ) -> Promise<T> {
        let this = self.clone();
        self.enqueue(
            move || {
                this.0.script_nodes.set(0.0);
                let diagnose = this.reporter(DiagnosticPlace::source(ActionSource::Document));
                Ok(Promise::spawn(body(this, diagnose)))
            },
            None,
        )
    }

    /// The first of the two halves of a save (`documents.save()`), each a queue operation of its
    /// own: the will-save tree with the read, so what it changes is in the bytes. What saves the
    /// file runs between the two, outside the queue: the document's links and buttons work while
    /// a large file uploads, and the app may read the document again.
    pub(crate) fn read_for_save(&self, read: DownloadRead) -> Promise<Value> {
        self.in_save_turn(move |this, diagnose| async move {
            rt::returned(this.run_doc_event_tree_safe(DocumentTriggerEvent::WillSave, diagnose))
                .await;
            adopt(read()).await
        })
    }

    /// The second half of a save: the did-save tree, once the file is saved.
    pub(crate) fn did_save(&self) -> Promise<()> {
        self.in_save_turn(|this, diagnose| async move {
            rt::returned(this.run_doc_event_tree_safe(DocumentTriggerEvent::DidSave, diagnose))
                .await;
            Ok(())
        })
    }

    /// Run one embedder-owned document verb as one serialized operation:
    /// the open-ordering guard, the before-event tree, `operation()`, the
    /// after-event tree. A before-event failure never cancels the operation;
    /// `operation` failing (`Err` is a synchronous throw) skips the
    /// after-event and rejects; the print verb holds the latch throughout.
    pub fn run_document_verb<T: Clone + 'static>(
        &self,
        verb: DocumentVerb,
        operation: impl FnOnce() -> Result<Promise<T>, Error> + 'static,
        signal: Option<AbortSignal>,
    ) -> Promise<T> {
        let this = self.clone();
        let queued = signal.clone();
        self.enqueue(
            move || {
                Ok(Promise::spawn(async move {
                    this.0.script_nodes.set(0.0); // one script budget for the whole verb operation
                    let diagnose = this.reporter(DiagnosticPlace::source(ActionSource::Document));
                    let (before, after) = match verb {
                        DocumentVerb::Save => {
                            (DocumentTriggerEvent::WillSave, DocumentTriggerEvent::DidSave)
                        }
                        DocumentVerb::Print => {
                            (DocumentTriggerEvent::WillPrint, DocumentTriggerEvent::DidPrint)
                        }
                    };
                    let body = {
                        let this = this.clone();
                        async move {
                            // A before-event failure never cancels the user's verb.
                            rt::returned(
                                this.clone().run_doc_event_tree_safe(before, diagnose.clone()),
                            )
                            .await;
                            // The caller can still cancel here; once the
                            // operation started, it finishes, and so does its
                            // after-event.
                            if signal.as_ref().is_some_and(AbortSignal::aborted) {
                                let verb = match verb {
                                    DocumentVerb::Save => "save",
                                    DocumentVerb::Print => "print",
                                };
                                return Err(cancelled(verb, signal.as_ref()));
                            }
                            // `operation()` throwing skips the after-event.
                            let value = operation()?.await?;
                            rt::returned(this.clone().run_doc_event_tree_safe(after, diagnose))
                                .await;
                            Ok(value)
                        }
                    };
                    if verb != DocumentVerb::Print {
                        // `return body()`: the async function adopts it.
                        return adopt(Promise::spawn(body)).await;
                    }
                    this.0.print_latch.set(true);
                    let value = rt::returned(body).await;
                    this.0.print_latch.set(false);
                    value
                }))
            },
            queued,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use epdf_kernel::kernel::{OpenOptions, OpenSource};
    use epdf_kernel::platform::{SaveFile, SaveOutcome};
    use epdf_kernel::print::PrintOptions;
    use epdf_kernel::rt::{self, Promise};
    use epdf_kernel::save::SaveOptions;
    use epdf_kernel::{AppFunctions, Documents, Kernel, KernelOptions};
    use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
    use serde_json::json;

    use crate::contract::{
        ACTIONS, ActionDiagnostic, ActionDiagnosticCode, ActionNodeStatus, ActionOrigin,
        ActionPolicyDecision, ActionPolicyPatch, ActionUiAdapter, ActionUiContext, ActionsConfig,
        ActionsSettingsPatch, OpenSequence, PartialActionPolicyRow, ScriptPhase,
    };
    use crate::{ActionsCapability, actions_plugin};

    fn opened_with(options: KernelOptions) -> (Kernel, ActionsCapability) {
        rt::reset();
        let fake = FakeEngine::new(json!({
            "documents": { "a": {
                "security": { "allows": "*" },
                "pages": [],
                "responses": [{
                    "path": "actions.get",
                    "value": { "nameTreeScripts": [], "openAction": null, "openDestination": null },
                }, { "path": "download", "value": { "$bytes": "AQI=" } }],
            } }
        }));
        let config = ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() };
        let kernel = Kernel::new(Rc::new(AsEngine(fake)), vec![actions_plugin(config)], options)
            .expect("kernel");
        kernel.start();
        rt::run_until_stalled();
        kernel.documents().open(
            OpenSource::Input(json!({ "kind": "bytes", "id": "a", "bytes": { "$bytes": "" } })),
            OpenOptions::default(),
        );
        rt::run_until_stalled();
        let actions = kernel.capability(&ACTIONS, Some("a")).expect("actions");
        (kernel, actions)
    }

    /// What the print door answers a script print from `origin`, and the
    /// diagnostics it gave.
    fn script_print(
        actions: &ActionsCapability,
        origin: ActionOrigin,
    ) -> ((ActionNodeStatus, Option<String>), Vec<ActionDiagnostic>) {
        let seen: Rc<RefCell<Vec<ActionDiagnostic>>> = Rc::default();
        let log = seen.clone();
        let ui = ActionUiContext { origin, phase: ScriptPhase::User };
        let outcome = Promise::spawn(
            actions
                .clone()
                .fire_print_through_adapter(Some(ui), Rc::new(move |d| log.borrow_mut().push(d))),
        );
        rt::run_until_stalled();
        let outcome = outcome.peek().expect("settled").expect("an outcome");
        (outcome, seen.borrow().clone())
    }

    fn messages(diagnostics: &[ActionDiagnostic]) -> Vec<&str> {
        diagnostics.iter().map(|d| d.message.as_str()).collect()
    }

    /// The app's save function reads the document again and waits for it, with the actions
    /// plugin's queue around both reads.
    #[test]
    fn a_download_inside_save_file_returns() {
        let documents: Rc<RefCell<Option<Documents>>> = Rc::default();
        let read: Rc<RefCell<Vec<serde_json::Value>>> = Rc::default();
        let (given, log) = (documents.clone(), read.clone());
        let save_file: SaveFile = Rc::new(move |file, context| {
            let (documents, log) = (given.borrow().clone().unwrap(), log.clone());
            let id = context.document_id.clone();
            Promise::spawn(async move {
                let again = documents.download(id.as_deref(), None).await?;
                log.borrow_mut().extend([file.bytes, again]);
                Ok(())
            })
        });
        let (kernel, _actions) = opened_with(KernelOptions {
            app_functions: AppFunctions { save_file: Some(save_file), ..Default::default() },
            ..KernelOptions::default()
        });
        *documents.borrow_mut() = Some(kernel.documents());

        let saving = kernel.documents().save(Some("a"), SaveOptions::default());
        rt::run_until_stalled();
        assert_eq!(saving.peek().expect("the save returns"), Ok(SaveOutcome::Saved));
        let bytes = json!({ "$bytes": "AQI=" });
        assert_eq!(*read.borrow(), [bytes.clone(), bytes]);
    }

    /// Nor does a print of the same document wait for the save that waits for it.
    #[test]
    fn a_print_inside_save_file_returns() {
        let documents: Rc<RefCell<Option<Documents>>> = Rc::default();
        let log: Rc<RefCell<Vec<String>>> = Rc::default();
        let (given, said) = (documents.clone(), log.clone());
        let save_file: SaveFile = Rc::new(move |_, context| {
            let printing = given
                .borrow()
                .as_ref()
                .unwrap()
                .print(context.document_id.as_deref(), PrintOptions::default());
            let said = said.clone();
            Promise::spawn(async move {
                printing.await?;
                said.borrow_mut().push("printed".into());
                Ok(())
            })
        });
        let printer = Printer { log: log.clone(), latch: Rc::default(), refuse: false };
        let (kernel, _actions) = opened_with(KernelOptions {
            printer: Some(Rc::new(printer)),
            app_functions: AppFunctions { save_file: Some(save_file), ..Default::default() },
            ..KernelOptions::default()
        });
        *documents.borrow_mut() = Some(kernel.documents());

        let saving = kernel.documents().save(Some("a"), SaveOptions::default());
        rt::run_until_stalled();
        assert_eq!(saving.peek().expect("the save returns"), Ok(SaveOutcome::Saved));
        assert_eq!(log.borrow().last().map(String::as_str), Some("printed"), "{:?}", log.borrow());
    }

    /// Every row `decision`, for `print`.
    fn print_rule(decision: ActionPolicyDecision) -> ActionsSettingsPatch {
        let row = PartialActionPolicyRow {
            user: Some(decision),
            hover: Some(decision),
            lifecycle: Some(decision),
        };
        ActionsSettingsPatch {
            policy: Some(ActionPolicyPatch { print: Some(row), ..Default::default() }),
            ..Default::default()
        }
    }

    /// A printer that logs what it stages and prints, and whether the
    /// document's print verb (the actions plugin's `aroundPrint` wrap) held
    /// the print latch while the dialog opened.
    struct Printer {
        log: Rc<RefCell<Vec<String>>>,
        latch: Rc<RefCell<Option<ActionsCapability>>>,
        /// `stage` rejects: the host could not get the pages ready.
        refuse: bool,
    }
    struct Staged(Rc<RefCell<Vec<String>>>, Rc<RefCell<Option<ActionsCapability>>>);
    impl epdf_kernel::print::StagedPrint for Staged {
        fn print(&self) -> Promise<()> {
            let held = self.1.borrow().as_ref().map(|a| a.0.print_latch.get());
            self.0.borrow_mut().push(format!("print latch={held:?}"));
            Promise::resolved(())
        }
        fn dispose(&self) {
            self.0.borrow_mut().push("dispose".into());
        }
    }
    impl epdf_kernel::print::HostPrinter for Printer {
        fn stage(
            &self,
            sheets: Vec<epdf_kernel::print::PrintSheet>,
            _: epdf_kernel::print::StageOptions,
        ) -> Promise<Rc<dyn epdf_kernel::print::StagedPrint>> {
            self.log.borrow_mut().push(format!("stage {}", sheets.len()));
            if self.refuse {
                return Promise::rejected(epdf_kernel::Error::new("the printer is offline"));
            }
            Promise::resolved(Rc::new(Staged(self.log.clone(), self.latch.clone()))
                as Rc<dyn epdf_kernel::print::StagedPrint>)
        }
    }

    fn with_printer() -> (Kernel, ActionsCapability, Rc<RefCell<Vec<String>>>) {
        printing(false)
    }

    fn printing(refuse: bool) -> (Kernel, ActionsCapability, Rc<RefCell<Vec<String>>>) {
        let log: Rc<RefCell<Vec<String>>> = Rc::default();
        let latch: Rc<RefCell<Option<ActionsCapability>>> = Rc::default();
        let printer = Printer { log: log.clone(), latch: latch.clone(), refuse };
        let (kernel, actions) = opened_with(KernelOptions {
            printer: Some(Rc::new(printer)),
            ..KernelOptions::default()
        });
        *latch.borrow_mut() = Some(actions.clone());
        (kernel, actions, log)
    }

    #[test]
    fn with_a_printer_a_user_print_prints_through_the_kernel_inside_the_print_verb() {
        // document-events.ts firePrintThroughAdapter: documentPrint.available()
        // → documentPrint.start(), status executed, the adapter never called;
        // controller.ts:94 aroundPrint runs the print inside
        // runDocumentVerb('print'), which holds the print latch.
        let (_kernel, actions, log) = with_printer();
        let adapter_prints = Rc::new(RefCell::new(0));
        let count = adapter_prints.clone();
        let _adapter = actions.set_ui_adapter(Some(Rc::new(ActionUiAdapter {
            print: Some(Rc::new(move |_| {
                *count.borrow_mut() += 1;
                Ok(())
            })),
            ..Default::default()
        })));
        let (outcome, said) = script_print(&actions, ActionOrigin::User);
        assert_eq!(outcome, (ActionNodeStatus::Executed, None));
        assert!(said.is_empty());
        assert_eq!(*log.borrow(), ["stage 0", "print latch=Some(true)", "dispose"]);
        assert_eq!(*adapter_prints.borrow(), 0);
        assert!(!actions.0.print_latch.get());

        // The dispatch path (no UI context) prints too.
        log.borrow_mut().clear();
        let outcome =
            Promise::spawn(actions.clone().fire_print_through_adapter(None, Rc::new(|_| {})));
        rt::run_until_stalled();
        assert_eq!(outcome.peek().unwrap().unwrap(), (ActionNodeStatus::Executed, None));
        assert_eq!(*log.borrow(), ["stage 0", "print latch=Some(true)", "dispose"]);
    }

    #[test]
    fn with_a_printer_a_print_that_fails_is_executed_and_reported_trigger_failed() {
        // document-events.ts firePrintThroughAdapter: the request is
        // executed once `start()` is called; its failure comes later, as a
        // `trigger-failed` diagnostic `print: <message>`.
        let (_kernel, actions, log) = printing(true);
        let (outcome, said) = script_print(&actions, ActionOrigin::User);
        assert_eq!(outcome, (ActionNodeStatus::Executed, None));
        assert_eq!(*log.borrow(), ["stage 0"]);
        let [diagnostic] = said.as_slice() else { panic!("{said:?}") };
        assert_eq!(diagnostic.code, ActionDiagnosticCode::TriggerFailed);
        assert_eq!(diagnostic.message, "print: the printer is offline");
        assert!(!actions.0.print_latch.get());
    }

    const ORIGINS: [ActionOrigin; 3] =
        [ActionOrigin::User, ActionOrigin::Hover, ActionOrigin::Lifecycle];

    #[test]
    fn with_a_printer_the_print_rule_decides_for_every_origin() {
        // document-events.ts firePrintThroughAdapter: `permits('print', ...)`
        // stands before documentPrint.start().
        let (_kernel, actions, log) = with_printer();
        // By default only a click prints, and the rest is stopped quietly.
        for origin in ORIGINS {
            let (outcome, said) = script_print(&actions, origin);
            let prints = origin == ActionOrigin::User;
            let status =
                if prints { ActionNodeStatus::Executed } else { ActionNodeStatus::Blocked };
            assert_eq!(outcome, (status, None), "{origin:?}");
            assert!(said.is_empty(), "{said:?}");
            assert_eq!(log.take().len(), if prints { 3 } else { 0 });
        }
        for origin in ORIGINS {
            for decision in [ActionPolicyDecision::Allow, ActionPolicyDecision::Adapter] {
                actions.update_settings(&print_rule(decision));
                let (outcome, said) = script_print(&actions, origin);
                assert_eq!(outcome, (ActionNodeStatus::Executed, None), "{origin:?}");
                assert!(said.is_empty(), "{said:?}");
                assert_eq!(log.take(), ["stage 0", "print latch=Some(true)", "dispose"]);
            }
            actions.update_settings(&print_rule(ActionPolicyDecision::Block));
            let (outcome, said) = script_print(&actions, origin);
            assert_eq!(outcome, (ActionNodeStatus::Blocked, None));
            assert!(said.is_empty(), "{said:?}");

            actions.update_settings(&print_rule(ActionPolicyDecision::Report));
            let (outcome, said) = script_print(&actions, origin);
            assert_eq!(outcome, (ActionNodeStatus::Blocked, None));
            let name = origin.as_str();
            assert_eq!(
                messages(&said),
                [format!("print: policy 'report' for origin '{name}'").as_str()]
            );
            assert!(log.take().is_empty());
        }
    }

    #[test]
    fn with_a_printer_a_start_up_scripts_print_never_counts_as_the_users() {
        let (_kernel, actions, log) = with_printer();
        let ui = ActionUiContext { origin: ActionOrigin::User, phase: ScriptPhase::Boot };
        let outcome =
            Promise::spawn(actions.clone().fire_print_through_adapter(Some(ui), Rc::new(|_| {})));
        rt::run_until_stalled();
        assert_eq!(outcome.peek().unwrap().unwrap(), (ActionNodeStatus::Blocked, None));
        surface_print(&actions, ActionOrigin::User, ScriptPhase::Boot);
        assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    }

    /// A print a script of the form pipeline asks for.
    fn surface_print(actions: &ActionsCapability, origin: ActionOrigin, phase: ScriptPhase) {
        use crate::host_contract::{ScriptRealmKind, ScriptSurfaceResult, StartedBy};
        actions
            .surface_script_result(&ScriptSurfaceResult {
                ui_effects: vec![epdf_acrojs::ScriptUiEffect::Print],
                diagnostics: vec![],
                error: None,
                started_by: StartedBy::origin(origin),
                phase,
                realm: ScriptRealmKind::Document,
            })
            .unwrap();
        rt::run_until_stalled();
    }

    #[test]
    fn with_a_printer_a_form_scripts_print_follows_the_print_rule() {
        // surface.ts: `permits('print', ...)` before documentPrint.start().
        let (_kernel, actions, log) = with_printer();
        let codes: Rc<RefCell<Vec<ActionDiagnosticCode>>> = Rc::default();
        let seen = codes.clone();
        let _off = actions.on_diagnostic_reported(move |event| {
            seen.borrow_mut().push(event.code);
            Ok(())
        });
        for origin in ORIGINS {
            surface_print(&actions, origin, ScriptPhase::User);
        }
        assert_eq!(*log.borrow(), ["stage 0", "print latch=Some(true)", "dispose"]);
        assert!(codes.borrow().is_empty());
        log.borrow_mut().clear();

        actions.update_settings(&print_rule(ActionPolicyDecision::Report));
        for origin in ORIGINS {
            surface_print(&actions, origin, ScriptPhase::User);
        }
        assert!(log.borrow().is_empty());
        assert_eq!(*codes.borrow(), [ActionDiagnosticCode::Blocked; 3]);

        actions.update_settings(&print_rule(ActionPolicyDecision::Allow));
        surface_print(&actions, ActionOrigin::Lifecycle, ScriptPhase::User);
        assert_eq!(*log.borrow(), ["stage 0", "print latch=Some(true)", "dispose"]);
    }

    #[test]
    fn the_kernels_print_runs_inside_the_documents_print_actions() {
        // controller.ts:94: every kernel print, whoever starts it, runs inside
        // runDocumentVerb('print').
        let (kernel, actions, log) = with_printer();
        let printed = kernel.documents().print(Some("a"), Default::default());
        rt::run_until_stalled();
        printed.peek().expect("settled").expect("printed");
        assert_eq!(*log.borrow(), ["stage 0", "print latch=Some(true)", "dispose"]);
        assert!(!actions.0.print_latch.get());
    }
}
