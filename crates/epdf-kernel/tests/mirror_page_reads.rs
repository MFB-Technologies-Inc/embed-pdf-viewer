//! A mirror's page reads (#1179, `packages/core/main/src/mirror.ts` at
//! upstream `2011f746d`): one read at a time, the events that arrive while a
//! page read runs folded at once and again over what it read, a failed page
//! read followed by a full load, and a change that waits for a read drawn in
//! the place of its event. Each test ports the upstream test of the same
//! name in `packages/core/main/test/mirror.test.ts` or `changes.test.ts`.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::changes::{DocumentChanges, StagedChange};
use epdf_kernel::event_hook::EventHookSource;
use epdf_kernel::mirror::{
    Fold, Loaded, Merge, Mirror, MirrorEnvironment, MirrorSpec, ResourceStatus,
};
use epdf_kernel::rt::{self, Resolver};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Promise};
use serde_json::{Map, Value, json};

type FoldFn = Rc<dyn Fn(Rc<Value>, &Value) -> Result<Fold, Error>>;
/// The page reads the mirror made: the pages each read, and its answer.
type PageReads = Rc<RefCell<Vec<(Vec<u64>, Resolver<Value>)>>>;
/// What the plugin does when the mirror tells it of a change: it may send an event at once.
type OnChanged = Rc<dyn Fn(&epdf_kernel::mirror::MirrorChange, &EventHookSource<Value>)>;

fn page(n: u64) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": n })
}

/// An undo brought records of a page back: the event doesn't say which, so
/// the page is read again.
fn restored(n: u64) -> Value {
    json!({ "type": "annotations.restored", "page": page(n) })
}

fn upserted(id: &str, value: &str) -> Value {
    json!({ "type": "annotations.updated", "record": { "id": id, "value": value } })
}

fn deleted(id: &str) -> Value {
    json!({ "type": "annotations.deleted", "id": id })
}

fn records(pairs: &[(&str, &str)]) -> Value {
    Value::Object(pairs.iter().map(|(k, v)| ((*k).to_string(), json!(v))).collect())
}

/// `foldRecords`: an update sets its record, a delete drops it.
fn fold_records(value: Rc<Value>, event: &Value) -> Rc<Value> {
    let mut next: Map<String, Value> = value.as_object().cloned().unwrap_or_default();
    match event["type"].as_str() {
        Some("annotations.updated") => {
            let record = &event["record"];
            next.insert(record["id"].as_str().unwrap().into(), record["value"].clone());
        }
        Some("annotations.deleted") => {
            if next.remove(event["id"].as_str().unwrap()).is_none() {
                return value;
            }
        }
        _ => return value,
    }
    Rc::new(Value::Object(next))
}

fn default_fold() -> FoldFn {
    Rc::new(|value, event| {
        Ok(if event["type"] == "annotations.restored" {
            Fold::Pages(vec![event["page"].clone()])
        } else {
            Fold::Value(fold_records(value, event))
        })
    })
}

/// `loadedWithPageReads(value, fold, onChanged)`: a mirror whose every read
/// the test answers. A page read is answered with the records the engine held
/// when it made the read, which replace the mirror's.
struct Rig {
    mirror: Mirror,
    events: EventHookSource<Value>,
    loads: Rc<RefCell<Vec<Resolver<Loaded>>>>,
    reads: PageReads,
    reports: Rc<RefCell<Vec<String>>>,
}

impl Rig {
    fn new(
        value: Value,
        fold: FoldFn,
        changes: DocumentChanges,
        predict: bool,
        on_changed: Option<OnChanged>,
    ) -> Rig {
        let events = EventHookSource::new(None);
        let loads: Rc<RefCell<Vec<Resolver<Loaded>>>> = Rc::default();
        let reads: PageReads = Rc::default();
        let reports: Rc<RefCell<Vec<String>>> = Rc::default();
        let loading = loads.clone();
        let mut spec = MirrorSpec::new(
            "records",
            json!({}),
            Rc::new(move |_, _| {
                let (promise, resolver) = Promise::pending();
                loading.borrow_mut().push(resolver);
                promise
            }),
            fold,
        );
        let reading = reads.clone();
        spec.load_pages = Some(Rc::new(move |_, pages: Vec<Value>, _| {
            let (read, resolver) = Promise::pending();
            let numbers = pages.iter().map(|p| p["objectNumber"].as_u64().unwrap()).collect();
            reading.borrow_mut().push((numbers, resolver));
            Promise::spawn(async move {
                let records = read.await?;
                let merge: Merge = Rc::new(move |_| Rc::new(records.clone()));
                Ok(merge)
            })
        }));
        if predict {
            spec.predict = Some(Rc::new(|value, op| {
                let mut next = value.as_object().cloned().unwrap_or_default();
                next.insert(op["id"].as_str().unwrap().into(), op["value"].clone());
                Ok(Rc::new(Value::Object(next)))
            }));
        }
        if let Some(on_changed) = on_changed {
            let source = events.clone();
            spec.changed = Some(Rc::new(move |change| {
                on_changed(&change, &source);
                Ok(())
            }));
        }
        let mut env = MirrorEnvironment::detached(events.clone(), AbortSignal::new(), changes);
        let reported = reports.clone();
        env.report = Rc::new(move |e: &Error| reported.borrow_mut().push(e.to_string()));
        let mirror = Mirror::new(spec, env);
        mirror.start();
        let first = loads.borrow()[0].clone();
        first.resolve(Loaded { value, cursor: None });
        rt::run_until_stalled();
        Rig { mirror, events, loads, reads, reports }
    }

    fn simple(value: Value) -> Rig {
        Rig::new(value, default_fold(), no_changes(), false, None)
    }

    fn emit(&self, event: Value) {
        self.events.emit(&event);
    }

    fn answer_read(&self, index: usize, records: Value) {
        let resolver = self.reads.borrow()[index].1.clone();
        resolver.resolve(records);
    }

    fn pages_read(&self) -> Vec<Vec<u64>> {
        self.reads.borrow().iter().map(|(pages, _)| pages.clone()).collect()
    }

    fn settled(&self) {
        let settled = self.mirror.settled();
        rt::run_until_stalled();
        assert!(matches!(settled.peek(), Some(Ok(()))), "the mirror settles");
    }
}

fn no_changes() -> DocumentChanges {
    DocumentChanges::new(
        Rc::new(|_, _| Promise::resolved(json!({}))),
        Rc::new(|| {}),
        Rc::new(|e| panic!("{e}")),
    )
}

#[test]
fn replays_the_events_that_arrived_while_it_ran_over_what_it_read() {
    rt::reset();
    let rig = Rig::simple(records(&[("a", "A"), ("b", "B")]));
    // Delete b, undo, redo: the engine made the undo's read before the redo,
    // and it lands after.
    rig.emit(deleted("b"));
    rig.emit(restored(3));
    rig.emit(deleted("b"));
    assert_eq!(*rig.mirror.get(), records(&[("a", "A")]));
    rig.answer_read(0, records(&[("a", "A"), ("b", "B")]));
    rig.settled();
    assert_eq!(*rig.mirror.get(), records(&[("a", "A")]));
}

#[test]
fn folds_an_event_that_arrives_while_it_runs_at_once_and_it_holds_once_after_it_landed() {
    rt::reset();
    // Every update adds a mark to its record: one that held twice would show two.
    let fold: FoldFn = Rc::new(|value, event| {
        if event["type"] == "annotations.restored" {
            return Ok(Fold::Pages(vec![event["page"].clone()]));
        }
        let id = event["record"]["id"].as_str().unwrap_or_default();
        let mut next = value.as_object().cloned().unwrap_or_default();
        let Some(current) = next.get(id).and_then(Value::as_str).map(str::to_string) else {
            return Ok(Fold::Value(value));
        };
        next.insert(id.into(), json!(format!("{current}+")));
        Ok(Fold::Value(Rc::new(Value::Object(next))))
    });
    let events = EventHookSource::new(None);
    let mut spec = MirrorSpec::new(
        "records",
        json!({}),
        Rc::new(|_, _| Promise::resolved(Loaded { value: records(&[("a", "A")]), cursor: None })),
        fold,
    );
    let (page_read, answer) = Promise::<Value>::pending();
    // The read brings the one page's records; those of other pages stay as they are.
    spec.load_pages = Some(Rc::new(move |_, _, _| {
        let page_read = page_read.clone();
        Promise::spawn(async move {
            let read = page_read.await?;
            let merge: Merge = Rc::new(move |value| {
                let mut next = value.as_object().cloned().unwrap_or_default();
                next.extend(read.as_object().cloned().unwrap_or_default());
                Rc::new(Value::Object(next))
            });
            Ok(merge)
        })
    }));
    let mirror = Mirror::new(
        spec,
        MirrorEnvironment::detached(events.clone(), AbortSignal::new(), no_changes()),
    );
    mirror.start();
    rt::run_until_stalled();
    events.emit(&restored(3));
    // A record on another page changes while page 3 is read.
    events.emit(&upserted("a", "A"));
    assert_eq!(*mirror.get(), records(&[("a", "A+")]));
    answer.resolve(records(&[("b", "B")]));
    let settled = mirror.settled();
    rt::run_until_stalled();
    assert!(settled.peek().is_some());
    assert_eq!(*mirror.get(), records(&[("a", "A+"), ("b", "B")]));
}

#[test]
fn keeps_the_order_of_an_event_and_one_that_is_sent_as_soon_as_the_mirror_tells_of_it() {
    rt::reset();
    // Whoever hears that a was updated deletes it at once: the delete arrives
    // inside the update.
    let rig = Rig::new(
        records(&[("a", "A")]),
        default_fold(),
        no_changes(),
        false,
        Some(Rc::new(|change, events| {
            if change.event.as_ref().is_some_and(|e| e["type"] == "annotations.updated") {
                events.emit(&deleted("a"));
            }
        })),
    );
    rig.emit(restored(3));
    rig.emit(upserted("a", "A2"));
    assert_eq!(*rig.mirror.get(), json!({}));
    // The engine made the read after both: a is gone in it.
    rig.answer_read(0, records(&[("b", "B")]));
    rig.settled();
    assert_eq!(*rig.mirror.get(), records(&[("b", "B")]));
}

#[test]
fn reads_again_what_an_event_asks_for_once_it_is_folded_over_what_the_read_brought() {
    rt::reset();
    // A record names the page it goes to. When that page is deleted, the
    // record's own page (3) is read again; a mirror that holds no such record
    // has nothing to read.
    let fold: FoldFn = Rc::new(|value, event| {
        if event["type"] == "annotations.restored" {
            return Ok(Fold::Pages(vec![event["page"].clone()]));
        }
        let gone = event["gone"].as_u64().unwrap_or_default();
        let target = format!("to page {gone}");
        let holds = value.as_object().is_some_and(|o| o.values().any(|v| *v == json!(target)));
        Ok(if holds { Fold::Pages(vec![page(3)]) } else { Fold::Value(value) })
    });
    let rig = Rig::new(json!({}), fold, no_changes(), false, None);
    // An undo brings a link to page 9 back, and page 9 is deleted while the
    // link's page is read.
    rig.emit(restored(3));
    rig.emit(json!({ "type": "pages.deleted", "gone": 9 }));
    rig.answer_read(0, records(&[("link", "to page 9")]));
    rt::run_until_stalled();
    // Over what the read brought, the deletion finds the link: its page is read again.
    assert_eq!(rig.pages_read(), vec![vec![3], vec![3]]);
    rig.answer_read(1, records(&[("link", "to nowhere")]));
    rig.settled();
    assert_eq!(*rig.mirror.get(), records(&[("link", "to nowhere")]));
}

#[test]
fn never_lands_after_a_read_that_started_later() {
    rt::reset();
    let rig = Rig::simple(records(&[("a", "A")]));
    // b was deleted. Undo, redo, undo: the engine holds b again.
    rig.emit(restored(3));
    rig.emit(deleted("b"));
    rig.emit(restored(3));
    rt::run_until_stalled();
    // The second undo's read waits for the first one's, made before the redo.
    assert_eq!(rig.pages_read().len(), 1);
    rig.answer_read(0, records(&[("a", "A"), ("b", "B")]));
    rt::run_until_stalled();
    assert_eq!(rig.pages_read().len(), 2);
    rig.answer_read(1, records(&[("a", "A"), ("b", "B")]));
    rig.settled();
    assert_eq!(*rig.mirror.get(), records(&[("a", "A"), ("b", "B")]));
}

#[test]
fn is_followed_by_the_full_load_asked_for_while_it_ran() {
    rt::reset();
    let rig = Rig::simple(records(&[("a", "A"), ("b", "B")]));
    rig.emit(restored(3));
    // The document moves to new bytes, without b.
    rig.emit(json!({ "type": "document.versioned" }));
    rt::run_until_stalled();
    assert_eq!(rig.loads.borrow().len(), 1);
    // The page as the bytes before held it.
    rig.answer_read(0, records(&[("a", "A"), ("b", "B")]));
    rt::run_until_stalled();
    assert_eq!(rig.loads.borrow().len(), 2);
    let load = rig.loads.borrow()[1].clone();
    load.resolve(Loaded { value: records(&[("a", "A")]), cursor: None });
    rig.settled();
    assert_eq!(*rig.mirror.get(), records(&[("a", "A")]));
}

#[test]
fn that_fails_is_reported_and_a_full_load_follows() {
    rt::reset();
    let rig = Rig::simple(records(&[("a", "A")]));
    rig.emit(restored(3));
    let read = rig.reads.borrow()[0].1.clone();
    read.reject(Error::new("offline"));
    rt::run_until_stalled();
    assert_eq!(rig.reports.borrow().len(), 1);
    // The page is read with everything else: nothing is stale for good.
    assert_eq!(rig.loads.borrow().len(), 2);
    assert_eq!(rig.mirror.get_status(), ResourceStatus::Ready);
    let load = rig.loads.borrow()[1].clone();
    load.resolve(Loaded { value: records(&[("a", "A"), ("b", "B")]), cursor: None });
    rig.settled();
    assert_eq!(rig.mirror.get_status(), ResourceStatus::Ready);
    assert_eq!(*rig.mirror.get(), records(&[("a", "A"), ("b", "B")]));
}

#[test]
fn that_fails_and_the_full_load_after_it_error_until_a_full_load_succeeds() {
    rt::reset();
    let rig = Rig::simple(records(&[("a", "A")]));
    rig.emit(restored(3));
    let read = rig.reads.borrow()[0].1.clone();
    read.reject(Error::new("offline"));
    rt::run_until_stalled();
    let load = rig.loads.borrow()[1].clone();
    load.reject(Error::new("offline"));
    rig.settled();
    // The page could not be read: the value is stale and says so.
    assert_eq!(*rig.mirror.get(), records(&[("a", "A")]));
    assert_eq!(rig.mirror.get_status(), ResourceStatus::Error);

    let refreshed = rig.mirror.refresh();
    rt::run_until_stalled();
    let load = rig.loads.borrow()[2].clone();
    load.resolve(Loaded { value: records(&[("a", "A"), ("b", "B")]), cursor: None });
    rt::run_until_stalled();
    assert!(matches!(refreshed.peek(), Some(Ok(()))));
    assert_eq!(rig.mirror.get_status(), ResourceStatus::Ready);
    assert_eq!(*rig.mirror.get(), records(&[("a", "A"), ("b", "B")]));
}

/// `changes.test.ts`: an undo says only which page it changed, so its page
/// is read again, and the redo is confirmed before that read lands. The redo
/// shows over the undo, which waits in the place of its event; once the read
/// lands, the redo folded over it holds in the value, and the view is the
/// value.
#[test]
fn a_change_confirmed_while_a_page_read_runs_is_shown_over_the_change_the_read_is_for() {
    rt::reset();
    let answers: Rc<RefCell<Vec<Resolver<Value>>>> = Rc::default();
    let answering = answers.clone();
    let changes = DocumentChanges::new(
        Rc::new(move |_, _| {
            let (answer, resolver) = Promise::pending();
            answering.borrow_mut().push(resolver);
            answer
        }),
        Rc::new(|| {}),
        Rc::new(|e| panic!("{e}")),
    );
    let rig = Rig::new(
        records(&[("1", "one"), ("2", "two")]),
        default_fold(),
        changes.clone(),
        true,
        None,
    );
    let own = |op_id: &str| json!({ "transaction": { "id": op_id, "index": 0, "count": 1 } });
    let write = |value: &str| vec![json!({ "id": "1", "value": value })];

    let undo = changes
        .for_plugin("probe", None)
        .stage(StagedChange::ops(json!({ "key": "history.undo" }), write("uno")))
        .unwrap();
    rt::run_until_stalled();
    rig.emit(
        json!({ "type": "annotations.restored", "page": page(3), "origin": own(undo.op_id()) }),
    );
    let first = answers.borrow()[0].clone();
    first.resolve(json!({}));
    rt::run_until_stalled();
    // The redo, confirmed before the undo's read lands.
    let redo = changes
        .for_plugin("probe", None)
        .stage(StagedChange::ops(json!({ "key": "history.redo" }), write("one")))
        .unwrap();
    rt::run_until_stalled();
    let mut updated = upserted("1", "one");
    updated["origin"] = own(redo.op_id());
    rig.emit(updated);
    let second = answers.borrow()[1].clone();
    second.resolve(json!({}));
    rt::run_until_stalled();
    assert!(changes.shown().is_empty(), "both changes left the queue");
    assert_eq!(*rig.mirror.view(), records(&[("1", "one"), ("2", "two")]));

    // The engine made the read before the redo.
    rig.answer_read(0, records(&[("1", "uno"), ("2", "two")]));
    rig.settled();
    assert_eq!(*rig.mirror.get(), records(&[("1", "one"), ("2", "two")]));
    assert!(Rc::ptr_eq(&rig.mirror.view(), &rig.mirror.get()), "the view is the value");
}
