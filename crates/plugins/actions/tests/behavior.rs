//! Rust-side behaviour the vectors don't pin on their own: who gets a
//! script's print and a start-up script's submit from the actual JavaScript
//! executor, a realm with no sandbox factory, a dropped
//! detached realm (A1), and the settings store's function identity.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_acrojs::{
    PartialScriptIdentity, ScriptBudget, ScriptInput, ScriptOutput, ScriptSandbox,
    ScriptSandboxFactory, ScriptUiEffect,
};
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::kernel::{OpenOptions, OpenSource};
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::{AnyPlugin, Error, Kernel, KernelOptions, Token, define, undefined};
use epdf_plugin_actions::{
    ACTIONS, ActionContext, ActionNodeStatus, ActionPolicyDecision, ActionPolicyPatch,
    ActionResultStatus, ActionUiAdapter, ActionUiContext, ActionsCapability, ActionsConfig,
    ActionsScriptIdentity, ActionsSettingsPatch, JavaScriptConfig, JavaScriptSettingsPatch,
    NO_DEFAULT_SANDBOX, OpenSequence, PartialActionPolicyRow, ScriptDocument, ScriptPhase,
    ScriptRealmKind, ScriptRealmTarget, ScriptSurfaceResult, StartedBy, actions_plugin,
};
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use serde_json::{Value, json};

// ── fixtures ──────────────────────────────────────────────────────────────────

fn page(number: u32, index: u32) -> Value {
    let box_ = json!({ "x": 0, "y": 0, "width": 600, "height": 800 });
    json!({
        "index": index,
        "ref": { "kind": "objectNumber", "objectNumber": number },
        "label": null,
        "size": { "width": 600, "height": 800 },
        "rotation": 0,
        "userUnit": 1,
        "tabOrder": null,
        "pdfCropBox": { "left": 0, "bottom": 0, "right": 600, "top": 800 },
        "boxes": { "media": box_, "crop": box_, "bleed": box_, "trim": box_, "art": box_ },
    })
}

fn document(id: &str) -> Value {
    json!({
        "id": id,
        "pages": [page(1, 0), page(2, 1)],
        "security": { "allows": "*" },
        "responses": [
            {
                "path": "forms.list",
                "value": {
                    "formKind": "acroform",
                    "needsAppearances": false,
                    "fields": [],
                    "widgets": [],
                    "calculationOrder": [],
                },
            },
            { "path": "page.annotations.list", "value": { "annotations": [] } },
            {
                "path": "actions.get",
                "value": { "nameTreeScripts": [], "openAction": null, "openDestination": null },
            },
        ],
    })
}

type Handles = Rc<RefCell<Vec<Rc<dyn DocumentHandle>>>>;

/// A sibling plugin that keeps each document's guarded handle, as the stamp
/// plugin holds the handle it mints a detached realm for.
fn handle_keeper(handles: &Handles) -> AnyPlugin {
    let handles = handles.clone();
    let token: Token<()> = Token::new("handle-keeper");
    define::<Value, Value>("handle-keeper")
        .document_scoped()
        .initial_state(undefined)
        .create(&token, move |cx| {
            handles.borrow_mut().extend(cx.doc().ok());
            Ok(((), None))
        })
        .build()
}

struct Viewer {
    kernel: Kernel,
    handles: Handles,
}

impl Viewer {
    fn new(config: ActionsConfig) -> Self {
        rt::reset();
        let mut scripted = document("scripted");
        for response in scripted["responses"].as_array_mut().expect("responses") {
            if response["path"] == "actions.get" {
                response["value"]["nameTreeScripts"] =
                    json!([{ "name": "start", "tree": script("start()") }]);
            }
        }
        let fake = FakeEngine::new(json!({
            "documents": { "a": document("a"), "b": document("b"), "scripted": scripted }
        }));
        let handles = Handles::default();
        let kernel = Kernel::new(
            Rc::new(AsEngine(fake)),
            vec![actions_plugin(config), handle_keeper(&handles)],
            KernelOptions::default(),
        )
        .expect("kernel");
        kernel.start();
        rt::run_until_stalled();
        Viewer { kernel, handles }
    }

    fn open(&self, id: &str) -> ActionsCapability {
        self.kernel.documents().open(
            OpenSource::Input(json!({ "kind": "bytes", "id": id, "bytes": { "$bytes": "" } })),
            OpenOptions::default(),
        );
        rt::run_until_stalled();
        self.kernel.capability(&ACTIONS, Some(id)).expect("actions")
    }
}

/// A sandbox whose every run asks to print; `log` records what reaches it.
struct PrintingSandbox {
    log: Rc<RefCell<Vec<String>>>,
    /// What the start-up scripts ask for.
    boot: Vec<ScriptUiEffect>,
}

fn submit_form() -> ScriptUiEffect {
    ScriptUiEffect::SubmitForm {
        url: None,
        field_names: None,
        include_empty: false,
        format: None,
        method: None,
    }
}

impl ScriptSandbox for PrintingSandbox {
    fn destroyed(&self) -> bool {
        false
    }

    fn boot(
        &self,
        _sources: &[String],
        _input: &ScriptInput,
        _budget: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        Ok(ScriptOutput { ui_effects: self.boot.clone(), ..ScriptOutput::empty() })
    }

    fn run(
        &self,
        source: &str,
        _input: &ScriptInput,
        _budget: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        self.log.borrow_mut().push(format!("run {source}"));
        let mut output = ScriptOutput::empty();
        output.ui_effects.push(ScriptUiEffect::Print);
        Ok(output)
    }

    fn destroy(&self) {
        self.log.borrow_mut().push("dispose".into());
    }
}

fn printing_factory(log: &Rc<RefCell<Vec<String>>>) -> ScriptSandboxFactory {
    let log = log.clone();
    Rc::new(move || {
        log.borrow_mut().push("factory".into());
        Promise::resolved(Rc::new(PrintingSandbox { log: log.clone(), boot: Vec::new() })
            as Rc<dyn ScriptSandbox>)
    })
}

fn scripting(factory: Option<ScriptSandboxFactory>) -> ActionsConfig {
    ActionsConfig {
        open_sequence: Some(OpenSequence::Off),
        javascript: Some(JavaScriptConfig {
            enabled: Some(true),
            sandbox_factory: factory,
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// An adapter that records each print with its context.
fn print_adapter(prints: &Rc<RefCell<Vec<Option<ActionUiContext>>>>) -> Rc<ActionUiAdapter> {
    let prints = prints.clone();
    Rc::new(ActionUiAdapter {
        print: Some(Rc::new(move |ctx| {
            prints.borrow_mut().push(ctx.cloned());
            Ok(())
        })),
        ..Default::default()
    })
}

fn context(origin: &str) -> ActionContext {
    serde_json::from_value(json!({
        "origin": origin,
        "source": { "kind": "api" },
        "event": { "type": "activate" },
    }))
    .expect("context")
}

fn script(source: &str) -> Value {
    json!({
        "root": { "type": "javascript", "subtype": "JavaScript", "script": source, "next": [] },
        "incomplete": false, "warnings": [],
    })
}

/// Every diagnostic the capability reports, as `code: message` where the
/// run lists one.
fn diagnostics(actions: &ActionsCapability) -> Rc<RefCell<Vec<Value>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let _ = actions.on_diagnostic_reported(move |event| {
        log.borrow_mut().push(serde_json::to_value(event).expect("an event"));
        Ok(())
    });
    seen
}

fn print_row(user: ActionPolicyDecision) -> ActionsSettingsPatch {
    ActionsSettingsPatch {
        policy: Some(ActionPolicyPatch {
            print: Some(PartialActionPolicyRow { user: Some(user), ..Default::default() }),
            ..Default::default()
        }),
        ..Default::default()
    }
}

// ── a script's print, without a kernel printer ────────────────────────────────

/// The adapter decides for itself, so the `print` rule stops none of a
/// script's requests on their way to it, whatever started the script. The
/// context says what did.
#[test]
fn a_scripts_print_reaches_the_adapter_whatever_the_print_rule_says() {
    use epdf_plugin_actions::ActionOrigin::{Lifecycle, User};
    let log = Rc::new(RefCell::new(Vec::new()));
    let viewer = Viewer::new(scripting(Some(printing_factory(&log))));
    let actions = viewer.open("a");
    let prints = Rc::new(RefCell::new(Vec::new()));
    let _adapter = actions.set_ui_adapter(Some(print_adapter(&prints)));
    let reported = diagnostics(&actions);
    let asked = |origin| Some(ActionUiContext { origin, phase: ScriptPhase::User });

    // By default the `print` rule blocks `lifecycle`.
    for (origin, expected) in [("lifecycle", Lifecycle), ("user", User)] {
        for decision in [ActionPolicyDecision::Block, ActionPolicyDecision::Report] {
            actions.update_settings(&print_row(decision));
            let result = actions.execute(script("this.print()"), context(origin), None);
            rt::run_until_stalled();
            let result = result.peek().expect("settled").expect("a result");
            assert_eq!(result.status, ActionResultStatus::Executed);
            assert_eq!(prints.take(), [asked(expected)]);
            // A form script's print takes the same way.
            actions
                .surface_script_result(&ScriptSurfaceResult {
                    ui_effects: vec![ScriptUiEffect::Print],
                    diagnostics: Vec::new(),
                    error: None,
                    started_by: StartedBy::origin(expected),
                    phase: ScriptPhase::User,
                    realm: ScriptRealmKind::Document,
                })
                .expect("surfaced");
            assert_eq!(prints.take(), [asked(expected)]);
        }
    }
    assert!(reported.borrow().is_empty(), "{:?}", reported.borrow());
}

/// A script that runs before the document opened starts the start-up scripts
/// ahead of its own. The adapter gets both prints with that script's origin, so
/// only the phase tells them apart.
#[test]
fn a_start_up_scripts_print_ahead_of_a_script_reaches_the_adapter_in_the_boot_phase() {
    use epdf_plugin_actions::ActionOrigin::Hover;
    let sandbox: Rc<dyn ScriptSandbox> =
        Rc::new(PrintingSandbox { log: Rc::default(), boot: vec![ScriptUiEffect::Print] });
    let factory: ScriptSandboxFactory = Rc::new(move || Promise::resolved(sandbox.clone()));
    let viewer = Viewer::new(ActionsConfig { open_sequence: None, ..scripting(Some(factory)) });
    let actions = viewer.open("scripted");
    let prints = Rc::new(RefCell::new(Vec::new()));
    let _ = actions.execute(script("this.print()"), context("hover"), None);
    let _adapter = actions.set_ui_adapter(Some(print_adapter(&prints)));
    rt::run_until_stalled();
    assert_eq!(
        prints.take(),
        [ScriptPhase::Boot, ScriptPhase::User]
            .map(|phase| Some(ActionUiContext { origin: Hover, phase }))
    );
}

/// The document's own print action follows the rule: the walk applies it.
#[test]
fn the_named_print_verb_follows_the_print_rule() {
    let viewer =
        Viewer::new(ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() });
    let actions = viewer.open("a");
    let prints = Rc::new(RefCell::new(Vec::new()));
    let _adapter = actions.set_ui_adapter(Some(print_adapter(&prints)));
    let print = || {
        let result = actions.execute_named("Print", None, None);
        rt::run_until_stalled();
        result.peek().expect("settled").expect("a result").nodes[0].status
    };
    assert_eq!(print(), ActionNodeStatus::Executed);
    assert_eq!(prints.take(), [None]);
    actions.update_settings(&print_row(ActionPolicyDecision::Block));
    assert_eq!(print(), ActionNodeStatus::Blocked);
    assert!(prints.borrow().is_empty());
}

/// A click can run the document's start-up scripts first. What those submit
/// is the document's own doing, and the default rules stop it.
#[test]
fn a_start_up_scripts_submit_never_counts_as_the_users() {
    let submits = |policy: Option<ActionPolicyPatch>| {
        let sandbox: Rc<dyn ScriptSandbox> =
            Rc::new(PrintingSandbox { log: Rc::default(), boot: vec![submit_form()] });
        let factory: ScriptSandboxFactory = Rc::new(move || Promise::resolved(sandbox.clone()));
        let viewer =
            Viewer::new(ActionsConfig { policy, open_sequence: None, ..scripting(Some(factory)) });
        let actions = viewer.open("scripted");
        let origins = Rc::new(RefCell::new(Vec::new()));
        let seen = origins.clone();
        let _ = actions.register_submit_resolver(Rc::new(move |_, context, _| {
            seen.borrow_mut().push(context.origin);
            Err(Error::new("no form"))
        }));
        let _ = actions.execute(script("x()"), context("user"), None);
        rt::run_until_stalled();
        origins.take()
    };
    assert!(submits(None).is_empty());
    let allowed = json!({ "submit-form": { "lifecycle": "allow" } });
    assert_eq!(
        submits(Some(serde_json::from_value(allowed).unwrap())),
        [epdf_plugin_actions::ActionOrigin::Lifecycle]
    );
}

// ── no sandbox factory ────────────────────────────────────────────────────────

#[test]
fn scripting_on_without_a_factory_has_a_realm_whose_runs_fail() {
    let viewer = Viewer::new(scripting(None));
    let actions = viewer.open("a");
    // The realm exists, as the TypeScript's lazily loaded default VM does.
    assert!(actions.is_scripting_enabled());
    assert!(actions.script_realm().is_some());
    let result = actions.execute(script("app.alert(1)"), context("user"), None);
    rt::run_until_stalled();
    let result = result.peek().expect("settled").expect("a result");
    assert_eq!(result.status, ActionResultStatus::Partial);
    assert_eq!(result.nodes[0].status, ActionNodeStatus::Failed);
    assert_eq!(result.nodes[0].detail.as_deref(), Some(NO_DEFAULT_SANDBOX));
}

// ── A1 through the actions plugin ─────────────────────────────────────────────

#[test]
fn a_detached_realm_dropped_without_dispose_releases_its_sandbox() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let viewer = Viewer::new(scripting(Some(printing_factory(&log))));
    let actions = viewer.open("a");
    let doc = viewer.handles.borrow().first().cloned().expect("a handle");
    let realm = actions
        .create_detached_script_realm(ScriptRealmTarget {
            doc,
            document: Rc::new(|| {
                Some(ScriptDocument { name: None, page_count: 1, pages: Rc::new(json!([])) })
            }),
            boot_sources: Rc::new(|| Ok(Promise::resolved(Vec::new()))),
        })
        .expect("scripting is on");
    let ran = realm.transaction(|txn| {
        Ok(Promise::spawn(async move {
            let world = epdf_acrojs::ScriptWorldInput {
                fields: Vec::new(),
                annots: None,
                annot_pages: None,
                annots_cover_document: None,
                page_number: None,
                event: epdf_acrojs::ScriptEventInput::of(
                    epdf_acrojs::ScriptEventKind::WidgetActivate,
                ),
            };
            txn.run("x()", world, None).await?;
            Ok(())
        }))
    });
    rt::run_until_stalled();
    assert!(ran.peek().expect("settled").is_ok());
    assert_eq!(*log.borrow(), ["factory", "run x()"]);
    drop(realm);
    rt::run_until_stalled();
    assert_eq!(*log.borrow(), ["factory", "run x()", "dispose"]);
}

// ── the settings ──────────────────────────────────────────────────────────────

#[test]
fn a_function_identity_keeps_its_identity_through_the_store() {
    let viewer =
        Viewer::new(ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() });
    let actions = viewer.open("a");
    let identity: Rc<dyn Fn() -> PartialScriptIdentity> =
        Rc::new(|| PartialScriptIdentity { name: Some("Fn".into()), ..Default::default() });
    actions.update_settings(&ActionsSettingsPatch {
        javascript: Some(JavaScriptSettingsPatch {
            enabled: None,
            identity: Some(Some(ActionsScriptIdentity::Function(identity.clone()))),
        }),
        ..Default::default()
    });
    match actions.get_settings().javascript.identity {
        Some(ActionsScriptIdentity::Function(stored)) => {
            assert!(std::ptr::addr_eq(Rc::as_ptr(&stored), Rc::as_ptr(&identity)));
        }
        _ => panic!("the identity is not the function given"),
    }
    actions.reset_settings();
    assert!(actions.get_settings().javascript.identity.is_none());
}

#[test]
fn javascript_enabled_applies_to_documents_opened_after_the_change() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let viewer = Viewer::new(ActionsConfig {
        open_sequence: Some(OpenSequence::Off),
        javascript: Some(JavaScriptConfig {
            sandbox_factory: Some(printing_factory(&log)),
            ..Default::default()
        }),
        ..Default::default()
    });
    let a = viewer.open("a");
    assert!(!a.is_scripting_enabled());
    a.update_settings(&ActionsSettingsPatch {
        javascript: Some(JavaScriptSettingsPatch { enabled: Some(true), identity: None }),
        ..Default::default()
    });
    assert!(!a.is_scripting_enabled(), "an open document keeps the realm it opened with");
    let b = viewer.open("b");
    assert!(b.is_scripting_enabled());
    assert!(b.get_settings().javascript.enabled);
}

#[test]
fn a_policy_change_reaches_every_open_document() {
    let viewer =
        Viewer::new(ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() });
    let a = viewer.open("a");
    let b = viewer.open("b");
    let changed = Rc::new(RefCell::new(Vec::new()));
    let log = changed.clone();
    let _off = b.on_settings_changed(move |event| {
        log.borrow_mut().push(event.changed.clone());
        Ok(())
    });
    a.update_settings(&print_row(ActionPolicyDecision::Block));
    assert_eq!(b.get_settings().policy.print.user, ActionPolicyDecision::Block);
    assert_eq!(*changed.borrow(), [vec!["policy".to_string()]]);
    assert!(!b.can_execute_named("Print", None));
}

fn identity_patch(identity: ActionsScriptIdentity) -> ActionsSettingsPatch {
    ActionsSettingsPatch {
        javascript: Some(JavaScriptSettingsPatch { enabled: None, identity: Some(Some(identity)) }),
        ..Default::default()
    }
}

fn fields(name: Option<&str>, email: Option<&str>) -> ActionsScriptIdentity {
    ActionsScriptIdentity::Value(PartialScriptIdentity {
        name: name.map(str::to_string),
        email: email.map(str::to_string),
        ..Default::default()
    })
}

fn stored_fields(actions: &ActionsCapability) -> Option<PartialScriptIdentity> {
    match actions.get_settings().javascript.identity {
        Some(ActionsScriptIdentity::Value(fields)) => Some(fields),
        _ => None,
    }
}

#[test]
fn fields_over_a_function_identity_replace_it_as_the_typescript_merge_does() {
    // `mergeValue` (packages/core/main/src/settings.ts): a plain object over
    // a function merges into `{}`, so only the new fields remain.
    let viewer =
        Viewer::new(ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() });
    let actions = viewer.open("a");
    let function: Rc<dyn Fn() -> PartialScriptIdentity> = Rc::new(PartialScriptIdentity::default);
    let weak = Rc::downgrade(&function);
    actions.update_settings(&identity_patch(fields(Some("A"), None)));
    actions.update_settings(&identity_patch(ActionsScriptIdentity::Function(function)));
    actions.update_settings(&identity_patch(fields(None, Some("b@x.test"))));
    assert_eq!(
        stored_fields(&actions),
        Some(PartialScriptIdentity { email: Some("b@x.test".into()), ..Default::default() })
    );
    // The store no longer names the function, so the table released it.
    assert!(weak.upgrade().is_none(), "the replaced function identity is still held");
}

#[test]
fn a_function_over_fields_replaces_them() {
    let viewer =
        Viewer::new(ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() });
    let actions = viewer.open("a");
    let function: Rc<dyn Fn() -> PartialScriptIdentity> = Rc::new(PartialScriptIdentity::default);
    actions.update_settings(&identity_patch(fields(Some("A"), None)));
    actions.update_settings(&identity_patch(ActionsScriptIdentity::Function(function.clone())));
    match actions.get_settings().javascript.identity {
        Some(ActionsScriptIdentity::Function(stored)) => {
            assert!(std::ptr::addr_eq(Rc::as_ptr(&stored), Rc::as_ptr(&function)));
        }
        _ => panic!("the function did not replace the fields"),
    }
}

#[test]
fn script_focus_routes_to_the_form_before_the_ui_adapter_and_old_release_is_safe() {
    let viewer =
        Viewer::new(ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() });
    let actions = viewer.open("a");
    let heard = Rc::new(RefCell::new(Vec::new()));
    let old = actions.register_form_focus(Rc::new(|_, _, _| panic!("replaced target")));
    let log = heard.clone();
    let current = actions.register_form_focus(Rc::new(move |name, _, _| {
        log.borrow_mut().push(name.to_string());
        true
    }));
    old();
    let surface = ScriptSurfaceResult {
        ui_effects: vec![ScriptUiEffect::FocusField { field: "email".into() }],
        diagnostics: vec![],
        error: None,
        started_by: StartedBy::origin(epdf_plugin_actions::ActionOrigin::User),
        phase: ScriptPhase::User,
        realm: ScriptRealmKind::Document,
    };
    let reports = Rc::new(RefCell::new(Vec::new()));
    let log = reports.clone();
    let _off = actions.on_script_diagnostic_reported(move |d| {
        log.borrow_mut().push(d.clone());
        Ok(())
    });
    actions.surface_script_result(&surface).unwrap();
    assert_eq!(*heard.borrow(), vec!["email"]);
    assert!(reports.borrow().is_empty());
    current();
    actions.surface_script_result(&surface).unwrap();
    assert_eq!(
        reports.borrow().last().unwrap().code,
        epdf_acrojs::ScriptDiagnosticCode::UiEffectSuppressed
    );
    let mut detached = surface;
    detached.realm = ScriptRealmKind::Detached;
    actions.surface_script_result(&detached).unwrap();
    assert_eq!(heard.borrow().len(), 1);
}

/// The pin of `MO-submit-request`: the TypeScript hands a submit handler
/// the resolver's request object, `charSet` last when the resolver added it
/// last; Rust prints `ActionSubmitRequest` in field order, `charSet` after
/// `format`.
#[test]
fn a_submit_request_prints_in_field_order_not_the_resolvers() {
    let given = json!({
        "url": "https://example.test/submit",
        "method": "POST",
        "format": "html",
        "entries": [],
        "origin": "user",
        "event": { "type": "activate" },
        "charSet": "utf-8",
    });
    let request: epdf_plugin_actions::contract::ActionSubmitRequest =
        serde_json::from_value(given).unwrap();
    assert_eq!(
        serde_json::to_string(&request).unwrap(),
        r#"{"url":"https://example.test/submit","method":"POST","format":"html","charSet":"utf-8","entries":[],"origin":"user","event":{"type":"activate"}}"#
    );
}

// ── widget rows ───────────────────────────────────────────────────────────────

/// A widget row of the form on page `page`.
fn widget_row(number: u32, page: u32) -> Value {
    json!({
        "subtype": "widget",
        "ref": { "kind": "objectNumber", "page": { "kind": "objectNumber", "objectNumber": page }, "objectNumber": number },
        "page": { "kind": "objectNumber", "objectNumber": page },
        "rect": { "x": 0, "y": 0, "width": 10, "height": 10 },
    })
}

/// A page trigger reads the page's widgets out of the form in place, as
/// the TypeScript's `snapshot.widgets.filter(...)` does: it copies the rows
/// it keeps and no other. A click finds its widget by reference too.
#[test]
fn page_trigger_rows_do_not_clone_all_widgets() {
    use epdf_kernel::geometry::PageRef;
    use epdf_plugin_actions::services::annotation_rows::widget_row_copies;
    use epdf_plugin_actions::{ActionTrigger, PageEventKind};
    let viewer = Viewer::new(ActionsConfig::default());
    let actions = viewer.open("a");
    let widgets: Vec<Value> =
        (0..5).map(|n| widget_row(100 + n, if n < 2 { 1 } else { 2 })).collect();
    let form = Rc::new(json!({ "formKind": "acroform", "fields": [], "widgets": widgets }));
    let _reader = actions.register_form_reader(Rc::new(move || Some(form.clone())));
    let before = widget_row_copies();
    let page = ActionTrigger::Page { event: PageEventKind::Open, page: PageRef::new(1) };
    let _ = actions.dispatch(page, None);
    rt::run_until_stalled();
    assert_eq!(widget_row_copies(), before + 2, "the two rows on page 1");
    let before = widget_row_copies();
    let click = ActionTrigger::Activate {
        annotation: widget_row(103, 2)["ref"].clone(),
        page: PageRef::new(2),
        source: None,
    };
    let _ = actions.dispatch(click, None);
    rt::run_until_stalled();
    assert_eq!(widget_row_copies(), before + 1, "the one row clicked");
}
