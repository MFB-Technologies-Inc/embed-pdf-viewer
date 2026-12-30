//! Who opens an address, shows a message or moves the view, where the
//! vectors don't look: an adapter that comes or goes while its request runs,
//! a host that can do nothing, what the default rules leave alone, and a
//! policy stored in older words.

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_acrojs::ScriptUiEffect;
use epdf_kernel::rt;
use epdf_kernel::{AppFunctions, KernelOptions};
use epdf_plugin_actions::{
    ActionContext, ActionNodeResult, ActionNodeStatus, ActionOrigin, ActionPolicy,
    ActionPolicyDecision, ActionPolicyPatch, ActionPolicyRow, ActionResultStatus, ActionSource,
    ActionTriggerEvent, ActionUiAdapter, ActionsCapability, ActionsConfig, ActionsSettingsPatch,
    Disposer, OpenSequence, PartialActionPolicyRow, ScriptPhase, ScriptRealmKind,
    ScriptSurfaceResult, StartedBy, default_policy,
};
use plugin_conformance::test_kernel::TestKernel;
use serde_json::{Value, json};
use support::{Log, Platform, opened};

const ORIGINS: [ActionOrigin; 3] =
    [ActionOrigin::User, ActionOrigin::Hover, ActionOrigin::Lifecycle];

fn quiet() -> ActionsConfig {
    ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() }
}

/// A document on a host that opens addresses and shows messages.
fn viewer() -> (TestKernel, ActionsCapability, Log) {
    let log = Log::default();
    let platform = Platform { log: Some(log.clone()) };
    let (kernel, actions) =
        opened(quiet(), KernelOptions { platform: Some(Rc::new(platform)), ..Default::default() });
    (kernel, actions, log)
}

/// An adapter with an `open_uri` and an `alert`, both logged under `name`.
/// `during` runs while either is called.
fn adapter(log: &Log, name: &'static str, during: impl Fn() + 'static) -> Rc<ActionUiAdapter> {
    let during = Rc::new(during);
    let (opens, then) = (log.clone(), during.clone());
    let shows = log.clone();
    Rc::new(ActionUiAdapter {
        open_uri: Some(Rc::new(move |uri, _| {
            opens.borrow_mut().push(format!("{name} opens {uri}"));
            then();
            Ok(())
        })),
        alert: Some(Rc::new(move |message, _| {
            shows.borrow_mut().push(format!("{name} shows {message}"));
            during();
            Ok(())
        })),
        ..Default::default()
    })
}

/// Run a URI action from `origin` and answer its node.
fn website(actions: &ActionsCapability, uri: &str, origin: ActionOrigin) -> ActionNodeResult {
    let tree = json!({
        "root": { "type": "uri", "subtype": "URI", "uri": uri, "isMap": false, "next": [] },
        "incomplete": false, "warnings": [],
    });
    let context =
        ActionContext { origin, source: ActionSource::Api, event: ActionTriggerEvent::Activate };
    let result = actions.execute(tree, context, None);
    rt::run_until_stalled();
    result.peek().expect("settled").expect("a result").nodes[0].clone()
}

fn hello() -> ScriptUiEffect {
    ScriptUiEffect::Alert { message: "Hello".into(), icon: 0.0, title: None }
}

fn asks(actions: &ActionsCapability, effect: ScriptUiEffect, origin: ActionOrigin) {
    actions
        .surface_script_result(&ScriptSurfaceResult {
            ui_effects: vec![effect],
            diagnostics: Vec::new(),
            error: None,
            started_by: StartedBy::origin(origin),
            phase: ScriptPhase::User,
            realm: ScriptRealmKind::Document,
        })
        .expect("surfaced");
    rt::run_until_stalled();
}

/// The codes `on_diagnostic_reported` gets.
fn reported(actions: &ActionsCapability) -> Rc<RefCell<Vec<Value>>> {
    let seen: Rc<RefCell<Vec<Value>>> = Rc::default();
    let log = seen.clone();
    let _ = actions.on_diagnostic_reported(move |event| {
        log.borrow_mut().push(serde_json::to_value(event.code).expect("a code"));
        Ok(())
    });
    seen
}

fn take(log: &Log) -> Vec<String> {
    log.take()
}

type Slot = Rc<RefCell<Option<Disposer>>>;

fn dispose(slot: &Slot) {
    let remove = slot.borrow().clone();
    remove.expect("installed")();
}

/// A request is its adapter's once it started: nobody else gets it too.
#[test]
fn an_adapter_that_removes_itself_keeps_the_request_it_runs() {
    let (_kernel, actions, log) = viewer();
    let slot = Slot::default();
    let me = slot.clone();
    let _before = actions.set_ui_adapter(Some(adapter(&log, "first", || {})));
    let remove = actions.set_ui_adapter(Some(adapter(&log, "second", move || dispose(&me))));
    *slot.borrow_mut() = Some(remove);

    let node = website(&actions, "https://a.test", ActionOrigin::User);
    assert_eq!(node.status, ActionNodeStatus::Executed);
    asks(&actions, hello(), ActionOrigin::User);
    // The second is gone after its one request, and the first is next.
    assert_eq!(take(&log), ["second opens https://a.test", "first shows Hello"]);
    // Running the disposer again takes out nobody else.
    dispose(&slot);
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(take(&log), ["first shows Hello"]);
}

/// An adapter whose handlers come and go is read at each call: without the one a request needs, the
/// request goes on to the adapter before it. Reading it may take it out.
#[test]
fn an_adapter_that_follows_is_asked_for_the_handlers_it_has_now() {
    let (_kernel, actions, log) = viewer();
    let _before = actions.set_ui_adapter(Some(adapter(&log, "first", || {})));
    let latest: Rc<RefCell<ActionUiAdapter>> = Rc::default();
    let (reads, slot) = (latest.clone(), Slot::default());
    let (me, leaves) = (slot.clone(), Rc::new(Cell::new(false)));
    let leaving = leaves.clone();
    let remove = actions.follow_ui_adapter(Rc::new(move || {
        if leaving.get() {
            dispose(&me);
        }
        reads.borrow().clone()
    }));
    *slot.borrow_mut() = Some(remove);

    let open = || website(&actions, "https://a.test", ActionOrigin::User);
    open();
    *latest.borrow_mut() = (*adapter(&log, "second", || {})).clone();
    open();
    asks(&actions, hello(), ActionOrigin::User);
    latest.borrow_mut().open_uri = None;
    open();
    assert_eq!(
        take(&log),
        [
            "first opens https://a.test",
            "second opens https://a.test",
            "second shows Hello",
            "first opens https://a.test",
        ]
    );
    leaves.set(true);
    asks(&actions, hello(), ActionOrigin::User);
    take(&log);
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(take(&log), ["first shows Hello"]);
}

#[test]
fn an_adapter_installed_while_a_request_runs_gets_the_next_one() {
    let (_kernel, actions, log) = viewer();
    let (me, installs) = (actions.clone(), log.clone());
    let done = RefCell::new(false);
    let _first = actions.set_ui_adapter(Some(adapter(&log, "first", move || {
        if !done.replace(true) {
            let _ = me.set_ui_adapter(Some(adapter(&installs, "second", || {})));
        }
    })));
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(take(&log), ["first shows Hello"]);
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(take(&log), ["second shows Hello"]);
}

#[test]
fn turning_the_viewers_way_off_while_a_request_runs_ends_with_that_request() {
    let (_kernel, actions, log) = viewer();
    let codes = reported(&actions);
    let me = actions.clone();
    let _first = actions.set_ui_adapter(Some(adapter(&log, "first", move || {
        let _ = me.set_ui_adapter(None);
    })));
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(take(&log), ["first shows Hello"]);
    assert!(codes.borrow().is_empty());
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(
        website(&actions, "https://a.test", ActionOrigin::User).status,
        ActionNodeStatus::NoExecutor
    );
    assert!(take(&log).is_empty());
    assert_eq!(*codes.borrow(), ["no-adapter", "no-adapter"]);
}

/// Each `None` turns the viewer's own way off until its own disposer runs.
#[test]
fn the_viewers_way_stays_off_until_everyone_who_turned_it_off_lets_go() {
    let (_kernel, actions, log) = viewer();
    let first = actions.set_ui_adapter(None);
    let second = actions.set_ui_adapter(None);
    first();
    first();
    asks(&actions, hello(), ActionOrigin::User);
    assert!(take(&log).is_empty());
    second();
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(take(&log), ["host shows Hello"]);
}

/// One adapter installed twice is two: each disposer takes out its own.
#[test]
fn an_adapter_installed_twice_stays_until_both_are_out() {
    let (_kernel, actions, log) = viewer();
    let once = adapter(&log, "app", || {});
    let first = actions.set_ui_adapter(Some(once.clone()));
    let second = actions.set_ui_adapter(Some(once));
    first();
    asks(&actions, hello(), ActionOrigin::User);
    second();
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(take(&log), ["app shows Hello", "host shows Hello"]);
}

/// The adapter goes while the will-print script runs: the next one prints,
/// once, and with none left the action says so.
#[test]
fn an_adapter_removed_while_will_print_runs_does_not_print() {
    let (_kernel, actions, log) = viewer();
    let slot = Slot::default();
    let me = slot.clone();
    let _ = actions.register_executor(
        "named",
        Rc::new(move |_, _| {
            dispose(&me);
            Ok(rt::Promise::resolved(epdf_plugin_actions::ActionExecutorResult::Executed))
        }),
    );
    let printer = |name: &'static str| {
        let log = log.clone();
        Rc::new(ActionUiAdapter {
            print: Some(Rc::new(move |_| {
                log.borrow_mut().push(format!("{name} prints"));
                Ok(())
            })),
            ..Default::default()
        })
    };
    let print = || {
        let result = actions.execute_named("Print", None, None);
        rt::run_until_stalled();
        result.peek().expect("settled").expect("a result").nodes[0].clone()
    };
    let before = actions.set_ui_adapter(Some(printer("first")));
    *slot.borrow_mut() = Some(actions.set_ui_adapter(Some(printer("second"))));
    assert_eq!(print().status, ActionNodeStatus::Executed);
    assert_eq!(take(&log), ["first prints"]);

    *slot.borrow_mut() = Some(before);
    let node = print();
    assert_eq!(node.status, ActionNodeStatus::NoExecutor);
    assert_eq!(node.detail.as_deref(), Some("UI adapter uninstalled mid-print"));
    assert!(take(&log).is_empty());
}

/// A host may have no way to open an address or show a message. Then nobody
/// does it, and the document's diagnostics say so.
#[test]
fn a_host_that_can_do_neither_leaves_both_to_nobody_and_says_so() {
    let options =
        KernelOptions { platform: Some(Rc::new(Platform::default())), ..Default::default() };
    let (_kernel, actions) = opened(quiet(), options);
    let codes = reported(&actions);
    let node = website(&actions, "https://a.test", ActionOrigin::User);
    assert_eq!(node.status, ActionNodeStatus::NoExecutor);
    asks(&actions, hello(), ActionOrigin::User);
    assert_eq!(*codes.borrow(), ["no-adapter", "no-adapter"]);
    // An address that must not open is refused all the same.
    let node = website(&actions, "javascript:alert(1)", ActionOrigin::User);
    assert_eq!(node.status, ActionNodeStatus::Blocked);
    assert_eq!(node.detail.as_deref(), Some("this address must not open"));
}

/// With nothing configured, only a click opens a website, and a message shows
/// unless the document says it by itself.
#[test]
fn by_default_a_document_that_opens_shows_nothing_and_opens_nothing() {
    let app = Log::default();
    let (opens, shows) = (app.clone(), app.clone());
    let functions = AppFunctions {
        open_uri: Some(Rc::new(move |address, _| {
            opens.borrow_mut().push(format!("app opens {address}"));
            Ok(None)
        })),
        alert: Some(Rc::new(move |message, _| {
            shows.borrow_mut().push(format!("app shows {message}"));
            Ok(None)
        })),
        ..Default::default()
    };
    let (_kernel, actions) = opened(
        quiet(),
        KernelOptions {
            platform: Some(Rc::new(Platform::default())),
            app_functions: functions,
            ..Default::default()
        },
    );
    let seen: Vec<_> = ORIGINS
        .into_iter()
        .map(|origin| {
            let node = website(&actions, "https://a.test", origin);
            asks(&actions, hello(), origin);
            (origin.as_str(), node.status, take(&app))
        })
        .collect();
    let said = |lines: &[&str]| lines.iter().map(|line| line.to_string()).collect::<Vec<_>>();
    assert_eq!(
        seen,
        [
            (
                "user",
                ActionNodeStatus::Executed,
                said(&["app opens https://a.test", "app shows Hello"])
            ),
            ("hover", ActionNodeStatus::Blocked, said(&["app shows Hello"])),
            ("lifecycle", ActionNodeStatus::Blocked, said(&[])),
        ]
    );
}

#[test]
fn the_defaults_say_allow_and_a_message_nobody_asked_for_is_reported() {
    let policy = serde_json::to_value(default_policy()).unwrap();
    let allow = json!({ "user": "allow", "hover": "allow", "lifecycle": "allow" });
    let on_a_click = json!({ "user": "allow", "hover": "block", "lifecycle": "block" });
    assert_eq!(
        policy,
        json!({
            "goto": allow, "named": allow, "hide": allow, "reset-form": allow, "javascript": allow,
            "uri": { "user": "allow", "hover": "report", "lifecycle": "report" },
            "print": on_a_click, "submit-form": on_a_click,
            "alert": { "user": "allow", "hover": "allow", "lifecycle": "report" },
        })
    );
}

/// An app that stored its policy before may hold `adapter`, and no `alert`.
#[test]
fn a_stored_policy_that_says_adapter_lets_the_same_things_happen() {
    let mut stored = serde_json::to_value(default_policy()).unwrap();
    let rows = stored.as_object_mut().unwrap();
    rows.remove("alert");
    for kind in ["uri", "print", "submit-form"] {
        rows[kind]["user"] = json!("adapter");
    }
    let policy: ActionPolicy = serde_json::from_value(stored.clone()).expect("it still reads");
    assert_eq!(policy.uri.user, ActionPolicyDecision::Adapter);
    assert_eq!(policy.alert, default_policy().alert);

    let patch: ActionPolicyPatch = serde_json::from_value(stored).expect("so does a change");
    let (_kernel, actions, log) = viewer();
    actions.update_settings(&ActionsSettingsPatch { policy: Some(patch), ..Default::default() });
    assert_eq!(actions.get_settings().policy, policy);
    assert_eq!(
        website(&actions, "https://a.test", ActionOrigin::User).status,
        ActionNodeStatus::Executed
    );
    assert_eq!(
        website(&actions, "https://a.test", ActionOrigin::Lifecycle).status,
        ActionNodeStatus::Blocked
    );
    asks(&actions, hello(), ActionOrigin::Lifecycle);
    assert_eq!(take(&log), ["host opens https://a.test"]);
}

/// The rows an app sets, over the defaults, as they are now.
// ts: packages/plugin/actions/test/public-contract.test.ts:247
#[test]
fn the_policy_setting_merges_row_wise_over_the_defaults_and_a_change_applies_to_the_next_action() {
    use ActionPolicyDecision::{Allow, Block, Report};
    let uri =
        |row: PartialActionPolicyRow| ActionPolicyPatch { uri: Some(row), ..Default::default() };
    let registered = uri(PartialActionPolicyRow { hover: Some(Allow), ..Default::default() });
    let (_kernel, actions) =
        opened(ActionsConfig { policy: Some(registered), ..quiet() }, KernelOptions::default());
    let row = |user| ActionPolicyRow { user, hover: Allow, lifecycle: Report };
    let before = actions.get_settings();
    assert_eq!(before.policy.uri, row(Allow));
    let tree = json!({
        "root": { "type": "uri", "subtype": "URI", "uri": "https://a.test/", "isMap": false, "next": [] },
        "incomplete": false, "warnings": [],
    });
    let context = ActionContext {
        origin: ActionOrigin::User,
        source: ActionSource::Api,
        event: ActionTriggerEvent::Activate,
    };
    assert!(actions.can_execute(&tree, &context));

    let changes: Rc<RefCell<Vec<Vec<String>>>> = Rc::default();
    let log = changes.clone();
    let _ = actions.on_settings_changed(move |event| {
        log.borrow_mut().push(event.changed.clone());
        Ok(())
    });
    actions.update_settings(&ActionsSettingsPatch {
        policy: Some(uri(PartialActionPolicyRow { user: Some(Block), ..Default::default() })),
        ..Default::default()
    });
    let after = actions.get_settings();
    assert_eq!(after.policy.uri, row(Block));
    assert_eq!(after.policy.named, before.policy.named);
    assert!(!actions.can_execute(&tree, &context));
    assert_eq!(*changes.borrow(), [["policy"]]);

    // Reset goes back to what was registered, not to the defaults.
    actions.reset_settings();
    assert_eq!(actions.get_settings().policy.uri, row(Allow));
}

/// Nobody takes a page a script goes to while no Stage registered itself.
#[test]
fn a_page_goes_to_the_navigator_that_is_registered_now() {
    let (_kernel, actions, log) = viewer();
    let codes = reported(&actions);
    let page = || ScriptUiEffect::GoToPage { page_index: 2.0 };
    let stage = |name: &'static str| {
        let log = log.clone();
        actions.register_page_navigator(Rc::new(move |page, by| {
            log.borrow_mut().push(format!("{name} goes to {page} for {}", by.origin.as_str()));
            true
        }))
    };
    asks(&actions, page(), ActionOrigin::User);
    assert_eq!(*codes.borrow(), ["no-adapter"]);
    let first = stage("first");
    let second = stage("second");
    first();
    asks(&actions, page(), ActionOrigin::User);
    assert_eq!(take(&log), ["second goes to 2 for user"]);
    second();
    asks(&actions, page(), ActionOrigin::User);
    assert_eq!(*codes.borrow(), ["no-adapter", "no-adapter"]);
}

#[test]
fn a_print_with_nobody_to_print_is_reported() {
    let (_kernel, actions, _log) = viewer();
    let codes = reported(&actions);
    asks(&actions, ScriptUiEffect::Print, ActionOrigin::User);
    assert_eq!(*codes.borrow(), ["no-adapter"]);
    let result = actions.execute_named("Print", None, None);
    rt::run_until_stalled();
    let result = result.peek().expect("settled").expect("a result");
    assert_eq!(result.status, ActionResultStatus::Inert);
    assert_eq!(*codes.borrow(), ["no-adapter", "no-adapter"]);
}
