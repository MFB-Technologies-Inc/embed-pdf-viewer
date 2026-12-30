//! What a document does by itself as it opens, and what counts for whom: a
//! start-up script that runs once and whose requests count once, an origin
//! that stays with what it started, and `this.pageNum`. The vectors hold the
//! order and the results; these hold what they don't look at: a document
//! opened again or closed in the middle, a realm built anew, a second view,
//! and the script budget.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_acrojs::{
    ScriptBudget, ScriptEventInput, ScriptEventKind, ScriptInput, ScriptOutput, ScriptSandbox,
    ScriptUiEffect, ScriptWorldInput,
};
use epdf_kernel::geometry::PageRef;
use epdf_kernel::rt::{self, Promise, Resolver};
use epdf_kernel::{Error, KernelOptions, OpenOptions, OpenSource};
use epdf_plugin_actions::*;
use plugin_conformance::test_kernel::{DOCUMENT, Reply, TestKernel, TestSpec};
use serde_json::{Value, json};

type Log = Rc<RefCell<Vec<String>>>;
/// Lets a script engine that waits be ready.
type Loading = Rc<RefCell<Option<Resolver<Rc<dyn ScriptSandbox>>>>>;

/// A sandbox that notes what runs. The start-up scripts show "start-up", a
/// script `ask N` goes to page `N`, and one named `break` breaks the realm.
struct Sandbox {
    log: Log,
    broken: Cell<bool>,
}

fn alert(message: &str) -> ScriptUiEffect {
    ScriptUiEffect::Alert { message: message.into(), icon: 0.0, title: None }
}

impl ScriptSandbox for Sandbox {
    fn destroyed(&self) -> bool {
        self.broken.get()
    }

    fn boot(
        &self,
        _: &[String],
        _: &ScriptInput,
        _: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        self.log.borrow_mut().push("start-up".into());
        Ok(ScriptOutput { ui_effects: vec![alert("start-up")], ..ScriptOutput::empty() })
    }

    fn run(
        &self,
        source: &str,
        input: &ScriptInput,
        _: Option<&ScriptBudget>,
    ) -> Result<ScriptOutput, Error> {
        let source = source.trim_end_matches([';', '\n']);
        self.log.borrow_mut().push(format!(
            "{source} on page {}, annotations of {:?}",
            input.document.page_number,
            input.annot_pages.clone().unwrap_or_default()
        ));
        self.broken.set(source == "break");
        let page = source.strip_prefix("ask ").map(|page| page.parse().expect("a page"));
        Ok(ScriptOutput {
            ui_effects: page
                .map(|page_index| ScriptUiEffect::GoToPage { page_index })
                .into_iter()
                .collect(),
            ..ScriptOutput::empty()
        })
    }

    fn destroy(&self) {}
}

fn tree(root: Value) -> Value {
    json!({ "root": root, "incomplete": false, "warnings": [] })
}

fn script(source: &str, next: &[Value]) -> Value {
    json!({ "type": "javascript", "subtype": "JavaScript", "script": source, "next": next })
}

fn named(name: &str) -> Value {
    json!({ "type": "named", "subtype": "Named", "name": name, "next": [] })
}

fn goto(page: u32) -> Value {
    let destination = json!({ "kind": "fit", "page": PageRef::new(page).to_json() });
    json!({ "type": "goto", "subtype": "GoTo", "destination": destination, "next": [] })
}

fn page_ref(page: u32) -> Value {
    PageRef::new(page).to_json()
}

struct Opened {
    kernel: TestKernel,
    actions: ActionsCapability,
    log: Log,
    diagnostics: Rc<RefCell<Vec<ActionDiagnosticCode>>>,
    /// The sandbox that is still loading, for a document opened with one that
    /// waits.
    loading: Loading,
}

#[derive(Default)]
struct Opening {
    config: ActionsConfig,
    open_action: Value,
    open_destination: Value,
    /// Whether the script engine waits to be let through.
    waits: bool,
    /// Runs as a page's annotations are listed, with their page.
    listing: Option<Rc<dyn Fn(u32)>>,
}

impl Opened {
    /// Three pages, a start-up script, `O-1` as page 1 opens, and a button on
    /// page 1 (annotation 50) that runs `click`, then goes to page 2.
    fn new(opening: Opening) -> Self {
        let Opening { config, open_action, open_destination, waits, listing } = opening;
        let pages: Vec<Value> = (1..=3)
            .map(|page| {
                let open = if page == 1 { tree(named("O-1")) } else { Value::Null };
                json!({ "index": page - 1, "ref": page_ref(page), "label": null,
                    "size": { "width": 600, "height": 800 }, "rotation": 0, "userUnit": 1,
                    "actions": { "open": open } })
            })
            .collect();
        let spec = TestSpec::new(json!({ "documents": {
            "a": { "id": "a", "security": { "allows": "*" }, "pages": pages } } }))
        .respond("actions.get", move |_| {
            Ok(Reply::value(json!({
                "nameTreeScripts": [{ "name": "start", "action": tree(script("start()", &[])) }],
                "openAction": open_action, "openDestination": open_destination,
            })))
        })
        .respond("forms.list", |_| {
            Ok(Reply::value(json!({ "formKind": "none", "needsAppearances": false,
                "fields": [], "widgets": [], "calculationOrder": [] })))
        })
        .respond_page("page.annotations.list", move |page, _| {
            if let Some(listing) = &listing {
                listing(page);
            }
            let button = json!({ "subtype": "square", "nm": "button",
                "ref": { "kind": "objectNumber", "objectNumber": 50, "page": page_ref(1) },
                "page": page_ref(1), "rect": { "x": 0, "y": 0, "width": 9, "height": 9 },
                "actions": {
                    "activate": tree(script("click", &[goto(2)])),
                    "cursorEnter": tree(script("enter", &[goto(2)])),
                } });
            let listed = if page == 1 { vec![button] } else { Vec::new() };
            Ok(Reply::value(json!({ "annotations": listed })))
        });
        let log = Log::default();
        let loading = Loading::default();
        let (seen, holds) = (log.clone(), loading.clone());
        let environment = config.javascript.clone().unwrap_or_default();
        let config = ActionsConfig {
            javascript: Some(JavaScriptConfig {
                enabled: Some(true),
                sandbox_factory: Some(Rc::new(move || {
                    seen.borrow_mut().push("engine".into());
                    if waits {
                        let (promise, resolver) = Promise::pending();
                        *holds.borrow_mut() = Some(resolver);
                        return promise;
                    }
                    Promise::resolved(sandbox(&seen))
                })),
                ..environment
            }),
            ..config
        };
        let kernel =
            TestKernel::open_with(vec![actions_plugin(config)], spec, KernelOptions::default())
                .expect("kernel");
        let mut opened = Opened {
            actions: kernel.capability(&ACTIONS).expect("actions"),
            kernel,
            log,
            diagnostics: Rc::default(),
            loading,
        };
        opened.watch();
        opened
    }

    /// Note what the open document's actions do.
    fn watch(&mut self) {
        self.actions = self.kernel.capability(&ACTIONS).expect("actions");
        for kind in ["goto", "named"] {
            let log = self.log.clone();
            let _ = self.actions.register_executor(
                kind,
                Rc::new(move |node, context| {
                    let view = match context.view {
                        Some(StartedView::Opening) => " opening",
                        Some(StartedView::Stays) => " stays",
                        None => "",
                    };
                    let what = node["name"].as_str().map_or_else(
                        || node["destination"]["page"]["objectNumber"].to_string(),
                        str::to_string,
                    );
                    log.borrow_mut().push(format!("{what} by {}{view}", context.origin.as_str()));
                    Ok(Promise::resolved(ActionExecutorResult::Executed))
                }),
            );
        }
        let log = self.diagnostics.clone();
        let _ = self.actions.on_diagnostic_reported(move |event| {
            log.borrow_mut().push(event.code);
            Ok(())
        });
    }

    /// The app shows a script's messages.
    fn show_messages(&self) {
        let log = self.log.clone();
        let _ = self.actions.set_ui_adapter(Some(Rc::new(ActionUiAdapter {
            alert: Some(Rc::new(move |message, options| {
                log.borrow_mut().push(format!("says {message} {:?}", options.phase));
                Ok(())
            })),
            ..Default::default()
        })));
        rt::run_until_stalled();
    }

    fn shows(&self, page: u32) {
        self.actions.report_page_state(PageStateReport {
            current_page: Some(PageRef::new(page)),
            visible_pages: vec![PageRef::new(page)],
            placed: true,
            cause: PageStateCause::User,
        });
        rt::run_until_stalled();
    }

    fn runs(&self, source: &str) -> ActionDispatchResult {
        let context = serde_json::from_value(json!({
            "origin": "user", "source": { "kind": "api" }, "event": { "type": "activate" } }))
        .expect("a context");
        let ran = self.actions.execute(tree(script(source, &[])), context, None);
        rt::run_until_stalled();
        ran.peek().expect("settled").expect("a result")
    }

    fn times(&self, entry: &str) -> usize {
        self.log.borrow().iter().filter(|seen| seen.starts_with(entry)).count()
    }
}

fn sandbox(log: &Log) -> Rc<dyn ScriptSandbox> {
    Rc::new(Sandbox { log: log.clone(), broken: Cell::new(false) })
}

/// Lets a document's scripts show messages by themselves.
fn loud() -> ActionsConfig {
    ActionsConfig {
        triggers: Some(TriggerGates { annotation: Some(true), ..Default::default() }),
        ..Default::default()
    }
}

/// The page, the start-up scripts, the rest of the opening action, then the
/// first page's own.
#[test]
fn opens_on_its_page_then_starts_its_scripts_then_acts() {
    let opened = Opened::new(Opening {
        open_destination: json!({ "kind": "fit", "page": page_ref(3) }),
        open_action: tree(script("open", &[named("OpenAction")])),
        ..Default::default()
    });
    assert!(opened.log.borrow().is_empty(), "nobody is there yet");
    opened.shows(1);
    assert_eq!(
        *opened.log.borrow(),
        [
            "3 by lifecycle opening",
            "engine",
            "start-up",
            "open on page 0, annotations of [0.0]",
            "OpenAction by lifecycle opening",
            "O-1 by lifecycle",
        ]
    );
}

/// A second view, an adapter and a click are three more signs of someone.
#[test]
fn starts_its_scripts_once_however_many_signs_of_someone_there_are() {
    let opened = Opened::new(Opening::default());
    opened.shows(1);
    opened.shows(2);
    opened.show_messages();
    opened.runs("click");
    assert_eq!((opened.times("engine"), opened.times("start-up")), (1, 1));
    assert_eq!(opened.times("says start-up"), 0, "the app came after the opening");
}

/// Opened again, the document opens again: once.
#[test]
fn a_document_opened_again_starts_its_scripts_again() {
    let mut opened = Opened::new(Opening::default());
    opened.shows(1);
    opened.kernel.close().expect("closed");
    opened.kernel.kernel.documents().open(
        OpenSource::Input(json!({ "kind": "bytes", "id": DOCUMENT, "bytes": { "$bytes": "" } })),
        OpenOptions::default(),
    );
    rt::run_until_stalled();
    opened.watch();
    opened.log.borrow_mut().clear();
    opened.shows(1);
    opened.shows(1);
    assert_eq!(*opened.log.borrow(), ["engine", "start-up", "O-1 by lifecycle"]);
}

/// A document closed while the scripts' engine loads starts nothing.
#[test]
fn a_document_closed_in_the_middle_of_its_opening_does_no_more() {
    let opened = Opened::new(Opening {
        open_action: tree(named("OpenAction")),
        waits: true,
        ..Default::default()
    });
    opened.shows(1);
    assert_eq!(*opened.log.borrow(), ["engine"]);
    let completed = Rc::new(Cell::new(0));
    let seen = completed.clone();
    let _ = opened.actions.on_open_sequence_completed(move |_| {
        seen.set(seen.get() + 1);
        Ok(())
    });
    opened.kernel.close().expect("closed");
    let resolver = opened.loading.borrow_mut().take().expect("still loading");
    resolver.resolve(sandbox(&opened.log));
    rt::run_until_stalled();
    assert_eq!(opened.times("says"), 0);
    assert_eq!(opened.times("O-1"), 0);
    assert_eq!(completed.get(), 0);
}

/// The start-up scripts run again in a realm built anew: the other scripts
/// need their functions. What they ask for counts once.
#[test]
fn a_realm_built_anew_asks_for_nothing_a_second_time() {
    let policy = json!({ "alert": { "lifecycle": "allow" } });
    let opened = Opened::new(Opening {
        config: ActionsConfig {
            policy: Some(serde_json::from_value(policy).expect("a policy")),
            ..loud()
        },
        ..Default::default()
    });
    opened.show_messages();
    assert_eq!((opened.times("start-up"), opened.times("says start-up Boot")), (1, 1));
    opened.runs("break");
    opened.runs("again");
    assert_eq!((opened.times("start-up"), opened.times("says")), (2, 1));
}

/// A document that may do nothing by itself only lends its functions, also
/// when the rule lets it later.
#[test]
fn a_start_up_script_that_had_no_turn_only_lends_its_functions() {
    let rule = |decision: &str| ActionsSettingsPatch {
        policy: Some(
            serde_json::from_value(json!({ "javascript": { "lifecycle": decision } }))
                .expect("a policy"),
        ),
        ..Default::default()
    };
    // The rule stops it, and lets it once the document is open.
    let opened = Opened::new(Opening::default());
    opened.actions.update_settings(&rule("block"));
    opened.show_messages();
    assert_eq!(opened.times("start-up"), 0);
    opened.actions.update_settings(&rule("allow"));
    opened.runs("click");
    assert_eq!((opened.times("start-up"), opened.times("click"), opened.times("says")), (1, 1, 0));

    // There is no opening.
    let opened = Opened::new(Opening {
        config: ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() },
        ..Default::default()
    });
    opened.show_messages();
    opened.actions.update_settings(&ActionsSettingsPatch {
        open_sequence: Some(OpenSequence::Auto),
        ..Default::default()
    });
    opened.runs("click");
    assert_eq!((opened.times("start-up"), opened.times("click"), opened.times("says")), (1, 1, 0));
}

/// The start-up scripts are no node of an action, so they take none of the
/// scripts one dispatch may run.
#[test]
fn the_start_up_scripts_take_nothing_from_the_script_budget() {
    let opened = Opened::new(Opening {
        config: ActionsConfig {
            javascript: Some(JavaScriptConfig {
                max_script_nodes_per_dispatch: Some(1.0),
                ..Default::default()
            }),
            ..Default::default()
        },
        open_action: tree(script("one", &[script("two", &[])])),
        ..Default::default()
    });
    let results = Rc::new(RefCell::new(Vec::new()));
    let seen = results.clone();
    let _ = opened.actions.on_open_sequence_completed(move |event| {
        seen.borrow_mut().push(event.result.clone());
        Ok(())
    });
    opened.shows(1);
    assert_eq!((opened.times("start-up"), opened.times("one"), opened.times("two")), (1, 1, 0));
    let statuses: Vec<_> =
        results.borrow()[0].steps[0].result.nodes.iter().map(|node| node.status).collect();
    assert_eq!(statuses, [ActionNodeStatus::Executed, ActionNodeStatus::Inert]);
}

fn click() -> ActionTrigger {
    serde_json::from_value(json!({ "type": "activate", "page": page_ref(1),
        "annotation": { "kind": "objectNumber", "objectNumber": 50, "page": page_ref(1) } }))
    .expect("a trigger")
}

fn started_by(origin: ActionOrigin, view: Option<StartedView>) -> DispatchOptions {
    DispatchOptions {
        started_by: Some(StartedBy { view, ..StartedBy::origin(origin) }),
        ..Default::default()
    }
}

/// What a script starts counts for what started the script, through the read
/// of the annotation, the script and the deferred navigation. It isn't the
/// user, so it starts no opening either.
#[test]
fn a_trigger_a_script_caused_counts_for_what_started_the_script() {
    let opened = Opened::new(Opening::default());
    let origins = Rc::new(RefCell::new(Vec::new()));
    let seen = origins.clone();
    let _ = opened.actions.register_page_navigator(Rc::new(move |_, started_by| {
        seen.borrow_mut().push((started_by.origin, started_by.view));
        true
    }));
    for (options, expected) in [
        (started_by(ActionOrigin::Lifecycle, Some(StartedView::Stays)), "2 by lifecycle stays"),
        (started_by(ActionOrigin::Hover, None), "2 by hover"),
    ] {
        let _ = opened.actions.dispatch_with(click(), options);
        rt::run_until_stalled();
        assert_eq!(opened.log.borrow().last().map(String::as_str), Some(expected));
    }
    assert_eq!(opened.times("O-1"), 0);
    opened.shows(1);
    assert_eq!(opened.times("O-1"), 1, "the opening still waited for someone");
    let _ = opened.actions.dispatch(click(), None);
    rt::run_until_stalled();
    assert_eq!(opened.log.borrow().last().map(String::as_str), Some("2 by user"));
}

/// Nothing puts the user in a trigger that isn't theirs.
#[test]
fn no_started_by_makes_a_trigger_the_users() {
    let opened = Opened::new(Opening::default());
    let enters: ActionTrigger = serde_json::from_value(json!({
        "type": "annotation", "event": "cursorEnter", "page": page_ref(1),
        "annotation": { "kind": "objectNumber", "objectNumber": 50, "page": page_ref(1) } }))
    .expect("a trigger");
    let _ = opened.actions.dispatch_with(enters, started_by(ActionOrigin::User, None));
    rt::run_until_stalled();
    assert_eq!(opened.log.borrow().last().map(String::as_str), Some("2 by hover"));
    assert_eq!(opened.times("O-1"), 0);
}

// ts: packages/plugin/actions/test/triggers.test.ts:196
#[test]
fn keeps_this_page_num_with_the_annotations_read_for_that_action_while_the_reader_scrolls() {
    let shown: Rc<RefCell<Option<ActionsCapability>>> = Rc::default();
    let scrolls = shown.clone();
    let opened = Opened::new(Opening {
        config: ActionsConfig {
            open_sequence: Some(OpenSequence::Off),
            triggers: Some(TriggerGates {
                page: Some(false),
                annotation: Some(false),
                ..Default::default()
            }),
            ..Default::default()
        },
        listing: Some(Rc::new(move |_| {
            let actions = scrolls.borrow().clone();
            if let Some(actions) = actions {
                actions.report_page_state(PageStateReport {
                    current_page: Some(PageRef::new(2)),
                    visible_pages: vec![PageRef::new(2)],
                    placed: true,
                    cause: PageStateCause::User,
                });
            }
        })),
        ..Default::default()
    });
    opened.shows(1);
    *shown.borrow_mut() = Some(opened.actions.clone());
    opened.runs("first");
    opened.runs("second");
    let log = opened.log.borrow().clone();
    assert!(log.contains(&"first on page 0, annotations of [0.0]".into()), "{log:?}");
    assert!(log.contains(&"second on page 1, annotations of [0.0, 1.0]".into()), "{log:?}");
    shown.take();
}

/// Another plugin's scripts read the page that shows, in this document's realm
/// and in one of its own.
#[test]
fn the_shown_page_is_this_page_num_in_every_realm_of_the_document() {
    let opened = Opened::new(Opening::default());
    let realm = opened.actions.script_realm().expect("a realm");
    let scratch = opened.actions.create_scratch_script_realm().expect("a scratch realm");
    let world = || ScriptWorldInput {
        fields: Vec::new(),
        annots: None,
        annot_pages: None,
        annots_cover_document: None,
        page_number: Some(1.0),
        event: ScriptEventInput::of(ScriptEventKind::FieldValidate),
    };
    let read = |port: &ScriptRealmPort, source: &'static str| {
        let world = world();
        let ran = port.transaction(move |scripts| Ok(scripts.run(source, world, None)));
        rt::run_until_stalled();
        ran.peek().expect("settled").expect("ran");
    };
    read(&realm, "before");
    opened.shows(3);
    read(&realm, "own");
    read(&scratch.port, "scratch");
    for expected in ["before on page 1", "own on page 2", "scratch on page 2"] {
        assert_eq!(opened.times(expected), 1, "{expected}: {:?}", opened.log.borrow());
    }
}

/// What a rule stops a script from is in the result of its run, and reported
/// once.
#[test]
fn what_a_rule_stops_a_script_from_is_in_the_result_of_the_run() {
    let policy = json!({ "goto": { "user": "report" } });
    let opened = Opened::new(Opening {
        config: ActionsConfig {
            policy: Some(serde_json::from_value(policy).expect("a policy")),
            ..Default::default()
        },
        ..Default::default()
    });
    opened.shows(1);
    opened.diagnostics.borrow_mut().clear();
    let result = opened.runs("ask 2");
    assert_eq!(result.status, ActionResultStatus::Executed);
    let codes: Vec<_> = result.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(codes, [ActionDiagnosticCode::Blocked]);
    assert_eq!(*opened.diagnostics.borrow(), codes);
}
