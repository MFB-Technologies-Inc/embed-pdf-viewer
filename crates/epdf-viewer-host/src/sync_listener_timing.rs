//! `sync-listener-timing.test.ts`'s "where a handler ends" on the native
//! engine (`describe.each(['wasm', 'native'])`, one runtime here): a
//! handler gets the writes asked for while it listens, from the moment it
//! joined to the moment it stopped or the document closed.
//!
//! A write is "still running" while the kernel thread has not read its
//! answer: calls asked for in one turn of the kernel thread are all asked
//! for before any answer is read, as the TypeScript's are before an
//! `await`. A handler is an `Rc`, and "the same function" is the same `Rc`
//! (P-8).

use std::any::Any;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use epdf_ffi::{CancelToken, PageRef, ViewerError};
use epdf_kernel::engine::DocumentHandle;
use epdf_kernel::{Promise, Unsubscribe};
use futures::executor::block_on;
use serde_json::{Value, json};

use super::handle;
use crate::{OpenDocumentOptions, OpenSync, ViewerConfig, ViewerDelegate, ViewerHost};

struct Quiet;

impl ViewerDelegate for Quiet {
    fn state_changed(&self, _revision: u64) {}
    fn report(&self, _error: ViewerError) {}
}

thread_local! {
    /// What a test keeps on the kernel thread between its turns there: its
    /// handlers, their stops and the promises of running writes, by name.
    static HELD: RefCell<HashMap<String, Box<dyn Any>>> = RefCell::new(HashMap::new());
}

fn hold<T: 'static>(name: &str, value: T) {
    HELD.with(|held| held.borrow_mut().insert(name.to_owned(), Box::new(value)));
}

fn take<T: 'static>(name: &str) -> T {
    HELD.with(|held| held.borrow_mut().remove(name))
        .and_then(|value| value.downcast::<T>().ok())
        .map(|value| *value)
        .unwrap_or_else(|| panic!("nothing held as {name}"))
}

/// The contents of each record of each change a handler got, in order.
type Got = Arc<Mutex<Vec<Vec<Option<String>>>>>;

/// A handler that keeps what it gets in `got`.
fn recorder(got: &Got) -> Rc<dyn Fn(&Value)> {
    let got = got.clone();
    Rc::new(move |change: &Value| {
        let contents = change["records"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|record| record["data"]["contents"].as_str().map(str::to_owned))
            .collect();
        got.lock().unwrap().push(contents);
    })
}

fn contents(got: &Got) -> Vec<Vec<Option<String>>> {
    got.lock().unwrap().clone()
}

fn named(names: &[&str]) -> Vec<Vec<Option<String>>> {
    names.iter().map(|name| vec![Some((*name).to_owned())]).collect()
}

struct Doc {
    host: Arc<ViewerHost>,
    id: String,
    page: PageRef,
}

impl Doc {
    /// A fresh copy of the report opened in `order`, its first page, and a
    /// square of its own to edit (the TypeScript's `SQUARE`).
    fn open(order: OpenSync) -> Doc {
        let config = ViewerConfig {
            interaction: true,
            annotation: Some(String::new()),
            ..Default::default()
        };
        let host = ViewerHost::new(config, Arc::new(Quiet)).unwrap();
        block_on(host.start()).unwrap();
        let options = OpenDocumentOptions {
            name: None,
            password: None,
            activate: true,
            sync: Some(order),
            annotation_name_prefix: None,
            sync_storage: None,
        };
        let bytes = test_support::fixture(test_support::REPORT);
        let id = block_on(host.open_document(bytes, options)).unwrap().id;
        let page = block_on(host.pages(id.clone())).unwrap()[0].page;
        Doc { host, id, page }
    }

    /// `f` on the kernel thread, with the document's engine handle.
    fn on<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Rc<dyn DocumentHandle>, &Doc) -> T + Send + 'static,
    ) -> T {
        let (id, page) = (self.id.clone(), self.page);
        let host = self.host.clone();
        block_on(self.host.call(move |s| {
            let doc = handle(s, &id)?;
            Ok(f(&doc, &Doc { host, id, page }))
        }))
        .unwrap()
    }

    /// The promise held as `name`, awaited.
    fn wait(&self, name: &'static str) -> Result<Value, ViewerError> {
        block_on(self.host.call_promise(move |_| Ok(take::<Promise<Value>>(name)), |v| v))
    }

    /// A circle with `contents`, asked for now.
    fn create(&self, doc: &Rc<dyn DocumentHandle>, contents: &str) -> Promise<Value> {
        let draft = json!({
            "subtype": "circle",
            "box": { "x": 200, "y": 200, "width": 30, "height": 30 },
            "contents": contents,
        });
        doc.call(
            "page.annotations.create",
            Some(self.page.page_object_number),
            vec![draft, json!({})],
        )
    }

    /// `apply` of one op on annotation `reference`, asked for now.
    fn apply(&self, doc: &Rc<dyn DocumentHandle>, op: Value) -> Promise<Value> {
        doc.call("apply", None, vec![json!({ "ops": [op] }), json!({})])
    }

    fn update(
        &self,
        doc: &Rc<dyn DocumentHandle>,
        reference: &Value,
        text: &str,
    ) -> Promise<Value> {
        let op = json!({ "type": "annotations.update", "ref": reference, "patch": { "contents": text } });
        self.apply(doc, op)
    }

    /// The square every test edits: made and answered before it starts.
    fn square(&self) -> Value {
        let (id, page) = (self.id.clone(), self.page.page_object_number);
        let made = block_on(self.host.call_promise(
            move |s| {
                let draft = json!({
                    "subtype": "square",
                    "box": { "x": 30, "y": 60, "width": 40, "height": 20 },
                    "contents": "square",
                });
                Ok(handle(s, &id)?.call(
                    "page.annotations.create",
                    Some(page),
                    vec![draft, json!({})],
                ))
            },
            |v| v,
        ));
        let made = made.unwrap();
        made["annotation"]["ref"].clone()
    }

    fn close(&self) -> Result<Value, ViewerError> {
        let id = self.id.clone();
        block_on(
            self.host.call_promise(move |s| Ok(handle(s, &id)?.call("close", None, vec![])), |v| v),
        )
    }
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:291
#[test]
fn a_write_still_running_when_its_handler_stops_is_sent_to_it_one_asked_for_after_is_not() {
    let doc = Doc::open(OpenSync::Client);
    let square = doc.square();
    let got = Got::default();
    let seen = got.clone();
    doc.on(move |handle, doc| {
        let stop = handle.on_sync_change(recorder(&seen)).unwrap();
        hold("running", doc.update(handle, &square, "asked before stop"));
        stop.call();
        hold("after", doc.update(handle, &square, "asked after stop"));
    });
    doc.wait("running").unwrap();
    doc.wait("after").unwrap();
    assert_eq!(contents(&got), named(&["asked before stop"]));
    doc.close().unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:309
#[test]
fn every_write_still_running_when_the_handler_stops_is_sent_in_the_order_asked_for() {
    let doc = Doc::open(OpenSync::Client);
    let got = Got::default();
    let seen = got.clone();
    let names = ["one", "two", "three", "four", "five"];
    doc.on(move |handle, doc| {
        let stop = handle.on_sync_change(recorder(&seen)).unwrap();
        for name in names {
            hold(name, doc.create(handle, name));
        }
        stop.call();
    });
    for name in names {
        doc.wait(name).unwrap();
    }
    assert_eq!(contents(&got), named(&names));
    doc.close().unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:325
#[test]
fn a_handler_that_takes_over_gets_the_writes_asked_for_from_then_on_each_write_goes_to_one_of_them()
{
    let doc = Doc::open(OpenSync::Client);
    let square = doc.square();
    let (first, next) = (Got::default(), Got::default());
    let (to_first, to_next) = (first.clone(), next.clone());
    doc.on(move |handle, doc| {
        let stop = handle.on_sync_change(recorder(&to_first)).unwrap();
        hold("one", doc.update(handle, &square, "one"));
        stop.call();
        handle.on_sync_change(recorder(&to_next)).unwrap();
        hold("two", doc.update(handle, &square, "two"));
    });
    doc.wait("one").unwrap();
    doc.wait("two").unwrap();
    assert_eq!(contents(&first), named(&["one"]));
    assert_eq!(contents(&next), named(&["two"]));
    doc.close().unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:348
#[test]
fn the_same_function_stopped_and_added_again_gets_a_running_write_once() {
    let doc = Doc::open(OpenSync::Client);
    let square = doc.square();
    let got = Got::default();
    let seen = got.clone();
    doc.on(move |handle, doc| {
        let handler = recorder(&seen);
        let stop = handle.on_sync_change(handler.clone()).unwrap();
        hold("running", doc.update(handle, &square, "running"));
        stop.call();
        handle.on_sync_change(handler).unwrap();
    });
    doc.wait("running").unwrap();
    assert_eq!(contents(&got), named(&["running"]));
    doc.close().unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:366
#[test]
fn a_write_is_sent_before_its_own_promise_resolves() {
    let doc = Doc::open(OpenSync::Client);
    let got = Got::default();
    let seen = got.clone();
    // Each answer is read with how many changes the handler had by then.
    let counts = Arc::new(Mutex::new(Vec::<usize>::new()));
    let (heard, count) = (got.clone(), counts.clone());
    let answered = move |answer: &Result<Value, epdf_kernel::Error>| {
        assert!(answer.is_ok(), "{answer:?}");
        count.lock().unwrap().push(heard.lock().unwrap().len());
    };
    let (on_create, on_update, on_delete) = (answered.clone(), answered.clone(), answered.clone());
    doc.on(move |handle, doc| {
        handle.on_sync_change(recorder(&seen)).unwrap();
        let created = doc.create(handle, "created");
        created.on_settle(on_create);
        hold("created", created);
    });
    let created = doc.wait("created").unwrap();
    let reference = created["annotation"]["ref"].clone();
    doc.on(move |handle, doc| {
        let updated = doc.update(handle, &reference, "updated");
        updated.on_settle(on_update);
        hold("updated", updated);
        let removed = doc.apply(handle, json!({ "type": "annotations.delete", "ref": reference }));
        removed.on_settle(on_delete);
        hold("removed", removed);
    });
    doc.wait("updated").unwrap();
    let removed = doc.wait("removed").unwrap();
    let op_id = removed["meta"]["opId"].clone();
    assert!(op_id.is_string(), "{removed}");
    doc.on(move |handle, _| {
        let undone = handle.call("apply", None, vec![json!({ "undoOf": op_id }), json!({})]);
        undone.on_settle(answered);
        hold("undone", undone);
    });
    doc.wait("undone").unwrap();
    assert_eq!(*counts.lock().unwrap(), [1, 2, 3, 4]);
    doc.close().unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:384
#[test]
fn close_hands_over_a_write_still_running_before_it_resolves() {
    let doc = Doc::open(OpenSync::Client);
    let got = Got::default();
    let seen = got.clone();
    doc.on(move |handle, doc| {
        handle.on_sync_change(recorder(&seen)).unwrap();
        hold("running", doc.create(handle, "asked before close"));
        hold("closing", handle.call("close", None, vec![]));
    });
    doc.wait("closing").unwrap();
    assert_eq!(contents(&got), named(&["asked before close"]));
    let running = doc.wait("running").unwrap();
    assert_eq!(running["annotation"]["contents"], "asked before close");
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:398
#[test]
fn close_hands_over_every_write_still_running_in_the_order_asked_for() {
    let doc = Doc::open(OpenSync::Client);
    let got = Got::default();
    let seen = got.clone();
    let names = ["one", "two", "three", "four", "five"];
    doc.on(move |handle, doc| {
        handle.on_sync_change(recorder(&seen)).unwrap();
        for name in names {
            hold(name, doc.create(handle, name));
        }
        hold("closing", handle.call("close", None, vec![]));
    });
    doc.wait("closing").unwrap();
    assert_eq!(contents(&got), named(&names));
    for name in names {
        doc.wait(name).unwrap();
    }
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:412
#[test]
fn a_second_close_resolves_after_the_write_is_handed_over_as_the_first_does() {
    let doc = Doc::open(OpenSync::Client);
    let got = Got::default();
    let seen = got.clone();
    doc.on(move |handle, doc| {
        handle.on_sync_change(recorder(&seen)).unwrap();
        hold("running", doc.create(handle, "asked before both"));
        hold("first", handle.call("close", None, vec![]));
        hold("second", handle.call("close", None, vec![]));
    });
    doc.wait("second").unwrap();
    assert_eq!(contents(&got), named(&["asked before both"]));
    doc.wait("first").unwrap();
    doc.wait("running").unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:426
#[test]
fn a_close_no_longer_waited_for_still_closes_and_hands_the_running_write_over() {
    let doc = Doc::open(OpenSync::Client);
    let got = Got::default();
    let seen = got.clone();
    doc.on(move |handle, doc| {
        handle.on_sync_change(recorder(&seen)).unwrap();
        hold("running", doc.create(handle, "asked before the cancel"));
        let closing = handle.call("close", None, vec![]);
        closing.abort(Some(json!("stopped waiting")));
        hold("closing", closing);
    });
    let refused = doc.wait("closing").unwrap_err();
    assert!(
        matches!(&refused, ViewerError::Kernel { name, .. } if name == "AbortError"),
        "{refused:?}"
    );
    let running = doc.wait("running").unwrap();
    assert_eq!(running["annotation"]["contents"], "asked before the cancel");
    // The close went on: a later call joins it, and resolves after the
    // handler has the write.
    doc.on(|handle, _| hold("again", handle.call("close", None, vec![])));
    doc.wait("again").unwrap();
    assert_eq!(contents(&got), named(&["asked before the cancel"]));
    doc.on(|handle, _| hold("listed", handle.call("pages.list", None, vec![])));
    let ViewerError::Kernel { code, detail, .. } = doc.wait("listed").unwrap_err() else {
        panic!("closed")
    };
    assert_eq!(code.as_deref(), Some("not-ready"), "{detail}");
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:445
#[test]
fn close_does_not_wait_for_what_a_handler_returns() {
    let doc = Doc::open(OpenSync::Client);
    let sent = Arc::new(Mutex::new(false));
    let marks = sent.clone();
    doc.on(move |handle, doc| {
        // The handler's own work waits for `finish`, as an async handler's
        // promise does.
        let (sending, finish) = Promise::<()>::pending();
        hold("finish", finish);
        handle
            .on_sync_change(Rc::new(move |_: &Value| {
                let (sending, marks) = (sending.clone(), marks.clone());
                epdf_kernel::rt::spawn(async move {
                    let _ = sending.await;
                    *marks.lock().unwrap() = true;
                });
            }))
            .unwrap();
        hold("created", doc.create(handle, "slow"));
    });
    doc.wait("created").unwrap();
    doc.close().unwrap();
    assert!(!*sent.lock().unwrap());
    doc.on(|_, _| take::<epdf_kernel::rt::Resolver<()>>("finish").resolve(()));
    // A turn of the kernel thread for the handler's work.
    doc.on(|_, _| ());
    assert!(*sent.lock().unwrap());
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:464
#[test]
fn a_stop_called_again_leaves_the_same_function_listening_when_it_was_added_again() {
    let doc = Doc::open(OpenSync::Client);
    let square = doc.square();
    let got = Got::default();
    let seen = got.clone();
    doc.on(move |handle, _| {
        let handler = recorder(&seen);
        let stop = handle.on_sync_change(handler.clone()).unwrap();
        stop.call();
        handle.on_sync_change(handler).unwrap();
        stop.call();
    });
    doc.on(move |handle, doc| hold("written", doc.update(handle, &square, "after both stops")));
    doc.wait("written").unwrap();
    assert_eq!(contents(&got), named(&["after both stops"]));
    doc.close().unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:482
#[test]
fn a_function_added_twice_gets_a_write_once_and_listens_until_both_have_stopped() {
    let doc = Doc::open(OpenSync::Client);
    let square = doc.square();
    let got = Got::default();
    let seen = got.clone();
    let edit = |doc: &Doc, square: &Value, text: &'static str| {
        let square = square.clone();
        doc.on(move |handle, doc| hold(text, doc.update(handle, &square, text)));
        doc.wait(text).unwrap();
    };
    doc.on(move |handle, _| {
        let handler = recorder(&seen);
        hold("first", handle.on_sync_change(handler.clone()).unwrap());
        hold("second", handle.on_sync_change(handler).unwrap());
    });
    edit(&doc, &square, "both listen");
    doc.on(|_, _| take::<Unsubscribe>("first").call());
    edit(&doc, &square, "one listens");
    doc.on(|_, _| take::<Unsubscribe>("second").call());
    edit(&doc, &square, "none listens");
    assert_eq!(contents(&got), named(&["both listen", "one listens"]));
    doc.close().unwrap();
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:502
#[test]
fn stopping_twice_or_after_the_document_closed_does_nothing() {
    let doc = Doc::open(OpenSync::Client);
    doc.on(|handle, _| {
        let stop = handle.on_sync_change(Rc::new(|_: &Value| {})).unwrap();
        stop.call();
        stop.call();
        hold("stop", stop);
    });
    doc.close().unwrap();
    doc.on(|_, _| take::<Unsubscribe>("stop").call());
}

// ts: packages/engine/main/test/sync-listener-timing.test.ts:511
#[test]
fn a_closing_document_sends_no_hint_of_pending_work_pending_could_not_answer_it() {
    let doc = Doc::open(OpenSync::Server);
    let hinted = Arc::new(Mutex::new(0));
    let hints = hinted.clone();
    doc.on(move |handle, doc| {
        handle.on_sync_pending(Rc::new(move || *hints.lock().unwrap() += 1)).unwrap();
        hold("running", doc.create(handle, "asked before close"));
        hold("closing", handle.call("close", None, vec![]));
    });
    doc.wait("closing").unwrap();
    doc.wait("running").unwrap();
    doc.on(|_, _| ());
    assert_eq!(*hinted.lock().unwrap(), 0);
}

// ts: packages/engine/main/test/sync-opt-in.test.ts:193
#[test]
fn javascript_calls_outside_the_chosen_order_report_a_sync_conflict() {
    for (open, order) in [
        (OpenSync::Off, None),
        (OpenSync::Client, Some("client")),
        (OpenSync::Server, Some("server")),
    ] {
        let doc = Doc::open(open);
        let refusals = doc.on(move |handle, _| {
            let mut refusals = Vec::new();
            if order != Some("client") {
                let error = handle.on_sync_change(Rc::new(|_: &Value| {})).err();
                refusals.push(("client", error));
            }
            if order != Some("server") {
                let error = handle.on_sync_pending(Rc::new(|| {})).err();
                refusals.push(("server", error));
                for kind in ["sync.pending", "sync.answer"] {
                    let error =
                        handle.call(kind, None, vec![json!({})]).peek().and_then(Result::err);
                    refusals.push(("server", error));
                }
            }
            refusals
                .into_iter()
                .map(|(expected, error)| {
                    let error = error.expect("refused at once");
                    let details = error.member("details").cloned().unwrap_or_default();
                    (expected, error.code().map(str::to_owned), details)
                })
                .collect::<Vec<_>>()
        });
        let calls = match order {
            None => 4,
            Some("client") => 3,
            _ => 1,
        };
        assert_eq!(refusals.len(), calls, "{order:?}");
        for (expected, code, details) in refusals {
            assert_eq!(code.as_deref(), Some("Conflict"), "{order:?} {details}");
            let wanted = match order {
                None => json!({ "reason": "sync-disabled" }),
                Some(actual) => {
                    json!({ "reason": "wrong-sync-order", "expected": expected, "actual": actual })
                }
            };
            assert_eq!(details, wanted, "{order:?}");
        }
        doc.close().unwrap();
    }
}

// One case of `sync-keys-as-opened.test.ts` on the same document helpers:
// the reason `mixed-base-change` end to end.
// ts: packages/engine/main/test/sync-keys-as-opened.test.ts:645
#[test]
fn a_server_batch_cannot_hide_edits_behind_a_page_change_in_either_order() {
    let doc = Doc::open(OpenSync::Server);
    let square = doc.square();
    // Settle the square, so no submission waits (`pending-submissions`
    // would answer first).
    let pending = block_on(doc.host.sync_pending(doc.id.clone(), CancelToken::new())).unwrap();
    let submission = &pending[0];
    let answer = crate::sync::SyncAnswer {
        base: submission.change.base.clone(),
        submission_id: submission.submission_id.clone(),
        records: submission.change.records.clone(),
        none: Vec::new(),
        resources: submission.change.resources.clone(),
    };
    block_on(doc.host.sync_answer(doc.id.clone(), answer, CancelToken::new())).unwrap();
    let pages = block_on(doc.host.pages(doc.id.clone())).unwrap();
    let second =
        json!({ "kind": "objectNumber", "objectNumber": pages[1].page.page_object_number });
    let rotate = json!({ "type": "pages.rotate", "pages": [second], "rotation": 90 });
    let edit =
        json!({ "type": "annotations.update", "ref": square, "patch": { "contents": "lost" } });
    for ops in [json!([rotate, edit]), json!([edit, rotate])] {
        doc.on(move |handle, _| {
            hold("batch", handle.call("apply", None, vec![json!({ "ops": ops }), json!({})]));
        });
        let ViewerError::Kernel { code, .. } = doc.wait("batch").unwrap_err() else {
            panic!("closed")
        };
        assert_eq!(code.as_deref(), Some("mixed-base-change"));
    }
    let rotations: Vec<u32> = block_on(doc.host.pages(doc.id.clone()))
        .unwrap()
        .iter()
        .map(|page| page.rotation)
        .collect();
    assert!(rotations.iter().all(|rotation| *rotation == 0), "{rotations:?}");
    assert!(
        block_on(doc.host.sync_pending(doc.id.clone(), CancelToken::new())).unwrap().is_empty()
    );
    doc.close().unwrap();
}
