//! The typed API, beyond what the vectors print: the typed settings and the
//! state read, against `packages/plugin/history/src/{contract,state}.ts`.

use std::cell::RefCell;
use std::rc::Rc;

use std::sync::LazyLock;

use epdf_kernel::changes::{ChangeQueue, StagedChange};
use epdf_kernel::kernel::OpenSource;
use epdf_kernel::{AnyPlugin, Kernel, KernelOptions, OpenOptions, Token, define, rt};
use epdf_plugin_history::*;
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use serde_json::{Value, json};

/// A feature plugin whose capability is its own change queue.
static FEATURE: LazyLock<Token<ChangeQueue>> = LazyLock::new(|| Token::new("feature"));

fn feature_plugin() -> AnyPlugin {
    define::<Value, Value>("feature")
        .document_scoped()
        .create(&FEATURE, |cx| Ok((cx.changes()?, None)))
        .build()
}

fn kernel(config: HistoryConfig) -> Kernel {
    rt::reset();
    let applied = json!({ "items": [], "meta": { "affectedPages": [], "cacheDelta": null, "opId": "x", "undoable": true } });
    let doc = json!({ "pages": [], "responses": [{ "path": "apply", "value": applied }] });
    let fake = FakeEngine::new(json!({ "documents": { "a": doc } }));
    let kernel = Kernel::new(
        Rc::new(AsEngine(fake)),
        vec![history_plugin(config), feature_plugin()],
        KernelOptions {
            report: None,
            on_dispatch: None,
            release_closed_sessions: false,
            printer: None,
            fetch: None,
        },
    )
    .unwrap();
    let _ = kernel.start();
    rt::run_until_stalled();
    let _ = kernel
        .documents()
        .open(OpenSource::Input(json!({ "kind": "bytes", "id": "a" })), OpenOptions::default());
    rt::run_until_stalled();
    kernel
}

#[test]
fn the_state_read_is_empty_without_a_document() {
    assert_eq!(history_state(None), HistoryStateView::default());
}

#[test]
fn typed_settings_merge_over_the_defaults_and_reset() {
    let kernel = kernel(HistoryConfig { limit: Some(3.0) });
    let history = kernel.capability(&HISTORY, Some("a")).unwrap();
    assert_eq!(history.get_settings(), HistorySettings { limit: 3.0 });
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    let _off = history.on_settings_changed(move |event| {
        log.borrow_mut().push((event.settings.limit, event.changed_keys.clone()));
        Ok(())
    });
    history.update_settings(&HistoryConfig { limit: Some(1.0) });
    history.update_settings(&HistoryConfig::default());
    history.reset_settings();
    assert_eq!(
        *seen.borrow(),
        [(1.0, vec!["limit".to_string()]), (3.0, vec!["limit".to_string()])]
    );
    assert_eq!(history_defaults().limit, 100.0);
}

#[test]
fn an_answered_undo_reaches_the_view_and_the_event() {
    let kernel = kernel(HistoryConfig::default());
    let history = kernel.capability(&HISTORY, Some("a")).unwrap();
    let undone = Rc::new(RefCell::new(Vec::new()));
    let log = undone.clone();
    let _off = history.on_undone(move |event| {
        log.borrow_mut().push(event.clone());
        Ok(())
    });
    let queue = kernel.capability(&FEATURE, Some("a")).unwrap();
    let op = json!({ "type": "annotations.update" });
    let mut change = StagedChange::ops(json!({ "key": "a" }), vec![op.clone()]);
    change.undo = vec![op];
    queue.stage(change).unwrap();
    rt::run_until_stalled();
    let view = history_state(Some(&history));
    assert!(view.can_undo && !view.can_redo);
    assert_eq!(view.undo_label, Some(json!({ "key": "a" })));
    history.undo().unwrap();
    rt::run_until_stalled();
    let view = history_state(Some(&history));
    assert!(!view.can_undo && view.can_redo);
    assert_eq!(
        *undone.borrow(),
        [HistoryUndoneEvent { label: json!({ "key": "a" }), redo: false, skipped: 0 }]
    );
}

// ── #1227: a document closed by a listener of the event that ends undo ──────

thread_local! {
    /// The kernel the closer closes a document of, once it is built.
    static CLOSING: RefCell<Option<Kernel>> = const { RefCell::new(None) };
}

/// A feature plugin, registered before the history, that closes its
/// document from a listener of the engine's events, as an `onSigned`
/// listener can when a signing confirms.
static CLOSER: LazyLock<Token<()>> = LazyLock::new(|| Token::new("closer"));

fn closer_plugin() -> AnyPlugin {
    define::<Value, Value>("closer")
        .document_scoped()
        .create(&CLOSER, |cx| {
            let doc = cx.doc()?;
            cx.listen(doc.subscribe(Rc::new(|event: &Value| {
                if event["type"] == "document.versioned" {
                    CLOSING.with(|kernel| {
                        if let Some(kernel) = kernel.borrow().as_ref() {
                            let _ = kernel.documents().close("a");
                        }
                    });
                }
            })));
            Ok(((), None))
        })
        .build()
}

#[test]
fn an_event_that_ends_undo_after_a_listener_closed_the_document_writes_nothing() {
    rt::reset();
    let applied = json!({ "items": [], "meta": { "affectedPages": [], "cacheDelta": null, "opId": "x", "undoable": true } });
    let doc = json!({ "pages": [], "responses": [{ "path": "apply", "value": applied }] });
    let fake = FakeEngine::new(json!({ "documents": { "a": doc } }));
    let reported = Rc::new(RefCell::new(Vec::<String>::new()));
    let report = reported.clone();
    let kernel = Kernel::new(
        Rc::new(AsEngine(fake.clone())),
        vec![feature_plugin(), closer_plugin(), history_plugin(HistoryConfig::default())],
        KernelOptions {
            report: Some(Rc::new(move |error: &epdf_kernel::Error| {
                report.borrow_mut().push(error.message.clone())
            })),
            ..Default::default()
        },
    )
    .unwrap();
    let _ = kernel.start();
    rt::run_until_stalled();
    let _ = kernel
        .documents()
        .open(OpenSource::Input(json!({ "kind": "bytes", "id": "a" })), OpenOptions::default());
    rt::run_until_stalled();
    CLOSING.with(|closing| *closing.borrow_mut() = Some(kernel.clone()));
    let queue = kernel.capability(&FEATURE, Some("a")).unwrap();
    let op = json!({ "type": "annotations.update" });
    let mut change = StagedChange::ops(json!({ "key": "a" }), vec![op.clone()]);
    change.undo = vec![op];
    queue.stage(change).unwrap();
    rt::run_until_stalled();
    let history = kernel.capability(&HISTORY, Some("a")).unwrap();
    assert!(history_state(Some(&history)).can_undo);

    let versioned = json!({
        "type": "document.versioned",
        "origin": { "kind": "local", "sessionId": "s", "serverSequence": null },
    });
    fake.emit("a", &versioned).expect("the event");
    rt::run_until_stalled();
    CLOSING.with(|closing| *closing.borrow_mut() = None);
    assert_eq!(*reported.borrow(), Vec::<String>::new(), "nothing is written after the close");
}
