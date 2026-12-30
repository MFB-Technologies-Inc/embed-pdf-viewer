#![recursion_limit = "256"]
#![cfg(feature = "uniffi")]
//! The uniffi handles over a kernel thread, on the re-ported capability.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use epdf_ffi::{
    AnnotationRef, CancelToken, KernelThread, PageRef, Point, ResourceStatus, ViewerError,
};
use epdf_plugin_annotation::ffi::{
    AnnotationComment, AnnotationDuplicateOptions, AnnotationEvent, AnnotationEventListener,
    AnnotationFilter, AnnotationHandle, AnnotationRemeasureSkipReason, AnnotationStampPlacement,
    AnnotationStampSource, AnnotationTextFormat, AnnotationThreadStatus,
};
use epdf_plugin_annotation::{ANNOTATION, annotation_plugin};
use epdf_plugin_interaction::{InteractionConfig, interaction_plugin};
use futures::executor::block_on;
use plugin_conformance::test_kernel::{Reply, TestKernel, TestSpec};
use serde_json::{Value, json};

fn page_json() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 1 })
}

fn ref_json(annot: u32) -> Value {
    json!({ "kind": "objectNumber", "page": page_json(), "objectNumber": annot })
}

/// A square as the engine reads it (the vectors' shape,
/// `tooling/plugin-conformance/vectors/plugins/annotation-crud.json`).
fn square(annot: u32, extra: Value) -> Value {
    let mut dto = json!({
        "subtype": "square", "ref": ref_json(annot), "page": page_json(),
        "hasAppearance": true, "appearanceState": null, "nm": null,
        "rect": { "x": 100, "y": 100, "width": 100, "height": 100 },
        "contents": "Note", "subject": null, "blendMode": "normal",
        "invisible": false, "hidden": false, "print": true, "noZoom": false, "noRotate": false,
        "noView": false, "readOnly": false, "locked": false, "toggleNoView": false,
        "lockedContents": false, "reply": null, "popup": null, "groupId": null, "author": "Ada",
        "createdAt": null, "modifiedAt": null, "userId": null, "createdBy": null,
        "modifiedBy": null, "importedBy": null, "actions": null, "color": "#ef4444", "opacity": 1,
        "strokeWidth": 2, "borderStyle": "solid", "dashArray": null, "interiorColor": null,
        "box": { "x": 100, "y": 100, "width": 100, "height": 100 }, "rotation": null,
        "cloudyIntensity": null
    });
    if let (Value::Object(dto), Value::Object(extra)) = (&mut dto, extra) {
        dto.extend(extra);
    }
    dto
}

thread_local! {
    /// Every op `apply` was sent, on the kernel thread.
    static OPS: std::cell::RefCell<Vec<Value>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn local_origin(op_id: &str) -> Value {
    json!({ "kind": "local", "sessionId": "s1",
        "subject": null, "at": "1970-01-01T00:00:00.000Z", "serverSequence": null,
        "transaction": { "id": op_id, "index": 0, "count": 1 } })
}

#[test]
fn cancelling_running_bundle_calls_ends_the_wait_and_aborts_engine_work() {
    use std::future::Future;
    use std::task::{Context, Poll};
    let thread = KernelThread::spawn(|_| {
        let mut spec = spec(vec![]);
        spec.engine["documents"]["a"]["responses"] = json!([
            {"path":"annotations.export","defer":"export"},
            {"path":"annotations.import","defer":"import"}
        ]);
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), annotation_plugin(None)],
            spec,
        )
    })
    .unwrap();
    let post = thread.post();
    let annotation = block_on(
        thread.call(move |k| AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post)),
    )
    .unwrap();
    let token = CancelToken::new();
    let mut export = Box::pin(annotation.export(None, None, token.clone()));
    let mut cx = Context::from_waker(futures::task::noop_waker_ref());
    assert!(export.as_mut().poll(&mut cx).is_pending());
    let reached = block_on(
        thread.call(|k| k.engine.log_since(0).iter().any(|e| e["path"] == "annotations.export")),
    )
    .unwrap();
    assert!(reached);
    token.cancel();
    block_on(thread.call(|_| ())).unwrap();
    assert!(
        matches!(export.as_mut().poll(&mut cx), Poll::Ready(Err(ViewerError::Kernel {code:Some(code),..})) if code == "operation-cancelled")
    );
    let token = CancelToken::new();
    let mut import = Box::pin(annotation.import(json!({"format":"embedpdf/annotations","version":1,"pages":[],"items":[],"resources":{}}).to_string(), "{}".into(), token.clone()));
    assert!(import.as_mut().poll(&mut cx).is_pending());
    let reached = block_on(
        thread.call(|k| k.engine.log_since(0).iter().any(|e| e["path"] == "annotations.import")),
    )
    .unwrap();
    assert!(reached);
    token.cancel();
    block_on(thread.call(|_| ())).unwrap();
    assert!(
        matches!(import.as_mut().poll(&mut cx), Poll::Ready(Err(ViewerError::Kernel {code:Some(code),..})) if code == "operation-cancelled")
    );
    assert_eq!(
        block_on(
            thread.call(|k| k
                .engine
                .log_since(0)
                .iter()
                .filter(|e| e.get("abort").is_some())
                .count())
        )
        .unwrap(),
        2
    );
}

#[test]
fn cancelling_selected_link_edit_still_reconciles_a_late_refusal() {
    use std::future::Future;
    use std::task::{Context, Poll};
    let thread = KernelThread::spawn(|_| {
        let mut engine = spec(vec![]).engine;
        engine["documents"]["a"]["responses"] = json!([{"path":"apply","defer":"link"}]);
        let spec = TestSpec::new(engine).respond("annotations.list", |_| {
            Ok(Reply::value(json!({"annotations":[square(10,json!({}))]})))
        });
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), annotation_plugin(None)],
            spec,
        )
    })
    .unwrap();
    let post = thread.post();
    let annotation = block_on(
        thread.call(move |k| AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post)),
    )
    .unwrap();
    let reference = epdf_ffi::AnnotationRef::from_json(&ref_json(10)).unwrap();
    block_on(annotation.selection().select(vec![reference.clone()], None)).unwrap();
    let selection = annotation.selection();
    let token = CancelToken::new();
    let mut call = Box::pin(selection.update_link(
        Some(epdf_ffi::PdfLinkTarget::Uri { uri: "https://example.test".into() }),
        token.clone(),
    ));
    let mut cx = Context::from_waker(futures::task::noop_waker_ref());
    assert!(call.as_mut().poll(&mut cx).is_pending());
    assert!(
        block_on(thread.call(|k| k.engine.log_since(0).iter().any(|e| e["path"] == "apply")))
            .unwrap()
    );
    token.cancel();
    block_on(thread.call(|_| ())).unwrap();
    assert!(
        matches!(call.as_mut().poll(&mut cx),Poll::Ready(Err(ViewerError::Kernel {code:Some(code),..})) if code == "operation-cancelled")
    );
    assert!(
        block_on(thread.call(|k| {
            k.engine.settle("link", Err(&json!({"code":"InvalidArg","message":"late refusal"})))
        }))
        .unwrap()
    );
    assert!(block_on(annotation.threads().link(reference.clone())).unwrap().is_none());
    assert_eq!(
        block_on(annotation.get(reference)).unwrap().unwrap().contents.as_deref(),
        Some("Note")
    );
}

/// The engine's answer to one op, and the event it publishes for it.
fn answer(op: &Value, op_id: &str) -> Result<(Value, Value), epdf_kernel::Error> {
    let meta = |changed: Value| {
        json!({ "affectedPages": [page_json()], "cacheDelta": null, "opId": op_id,
                "undoable": true, "changed": changed })
    };
    match op["type"].as_str() {
        Some("annotations.create") => {
            let n = op["objectNumber"].as_u64().unwrap_or(10) as u32;
            let mut made = square(n, json!({}));
            made["subtype"] = op["data"]["subtype"].clone();
            let item = json!({ "type": "annotations.create", "page": page_json(), "annotation": made,
                               "meta": meta(json!([ref_json(n)])) });
            let event = json!({ "type": "annotations.created", "page": page_json(), "annotation": made,
                                "meta": meta(json!([ref_json(n)])), "origin": local_origin(op_id) });
            Ok((item, event))
        }
        Some("annotations.update") => {
            let n = op["ref"]["objectNumber"].as_u64().unwrap_or(0) as u32;
            let updated = square(n, op["patch"].clone());
            let item = json!({ "type": "annotations.update", "annotation": updated,
                               "meta": meta(json!([ref_json(n)])) });
            let event = json!({ "type": "annotations.updated", "page": page_json(), "annotation": updated,
                                "meta": meta(json!([ref_json(n)])), "origin": local_origin(op_id) });
            Ok((item, event))
        }
        Some("annotations.delete") => {
            let n = op["ref"]["objectNumber"].as_u64().unwrap_or(0) as u32;
            if n == 99 {
                return Err(epdf_kernel::Error::engine("NotFound", "no annotation 99"));
            }
            let item = json!({ "type": "annotations.delete", "deleted": [ref_json(n)],
                               "meta": meta(json!([ref_json(n)])) });
            let event = json!({ "type": "annotations.deleted", "page": page_json(), "deleted": [ref_json(n)],
                                "meta": meta(json!([ref_json(n)])), "origin": local_origin(op_id) });
            Ok((item, event))
        }
        Some("annotations.copy") => {
            // A square per ref, under the object numbers the op took, moved by its offset.
            let numbers = op["objectNumbers"].as_array().cloned().unwrap_or_default();
            let dx = op["offset"]["x"].as_f64().unwrap_or(0.0);
            let copies: Vec<Value> = numbers
                .iter()
                .filter_map(|n| n.as_u64())
                .map(|n| {
                    square(n as u32, json!({ "rect": { "x": 100.0 + dx, "y": 100, "width": 100, "height": 100 } }))
                })
                .collect();
            let made: Vec<Value> = copies.iter().map(|c| c["ref"].clone()).collect();
            let item = json!({ "type": "annotations.copy", "annotations": copies, "dropped": [],
                               "meta": meta(json!(made)) });
            Ok((item, Value::Null))
        }
        _ => Ok((json!({ "type": op["type"], "meta": meta(json!([])) }), Value::Null)),
    }
}

/// The document with `annotations` listed and no `apply` responder.
fn listing(annotations: Vec<Value>) -> TestSpec {
    listing_on(1, annotations)
}

/// `listing`, in a document of `pages` pages numbered from 1.
fn listing_on(pages: u32, annotations: Vec<Value>) -> TestSpec {
    let page = |n: u32| {
        json!({
            "index": n - 1, "ref": { "kind": "objectNumber", "objectNumber": n }, "label": null,
            "size": { "width": 600, "height": 800 },
            "rotation": 0, "userUnit": 1, "tabOrder": null,
            "pdfCropBox": { "left": 0, "bottom": 0, "right": 600, "top": 800 },
            "boxes": { "media": { "x": 0, "y": 0, "width": 600, "height": 800 },
                       "crop": { "x": 0, "y": 0, "width": 600, "height": 800 } }
        })
    };
    let pages: Vec<Value> = (1..=pages).map(page).collect();
    let listed = json!({ "annotations": annotations });
    TestSpec::new(json!({ "documents": { "a": {
        "id": "a", "security": { "allows": "*" }, "pages": pages,
        "objectNumbers": [10, 11, 12, 13, 14, 15]
    } } }))
    .respond("annotations.list", move |_| Ok(Reply::value(listed.clone())))
}

fn spec(annotations: Vec<Value>) -> TestSpec {
    spec_on(1, annotations)
}

/// `spec`, in a document of `pages` pages numbered from 1.
fn spec_on(pages: u32, annotations: Vec<Value>) -> TestSpec {
    listing_on(pages, annotations).respond("apply", |args| {
        let ops = args[0]["ops"].as_array().cloned().unwrap_or_default();
        let op_id = "00000000-0000-7000-8000-000000000001";
        let mut items = Vec::new();
        let mut events = Vec::new();
        for op in &ops {
            OPS.with(|o| o.borrow_mut().push(op.clone()));
            let (item, event) = answer(op, op_id)?;
            items.push(item);
            if !event.is_null() {
                events.push(event);
            }
        }
        let meta = json!({ "affectedPages": [page_json()], "cacheDelta": null, "opId": op_id, "undoable": true });
        Ok(Reply { value: json!({ "items": items, "meta": meta }), events })
    })
}

fn handle_over(annotations: Vec<Value>) -> (KernelThread<TestKernel>, Arc<AnnotationHandle>) {
    handle_on(1, annotations)
}

/// `handle_over`, over a document of `pages` pages numbered from 1.
fn handle_on(
    pages: u32,
    annotations: Vec<Value>,
) -> (KernelThread<TestKernel>, Arc<AnnotationHandle>) {
    let thread = KernelThread::spawn(move |_| {
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), annotation_plugin(None)],
            spec_on(pages, annotations),
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post)),
    )
    .unwrap();
    (thread, handle)
}

fn code(error: &ViewerError) -> Option<&str> {
    match error {
        ViewerError::Kernel { code, .. } => code.as_deref(),
        ViewerError::Closed => None,
    }
}

fn token() -> Arc<CancelToken> {
    CancelToken::new()
}

fn obj(annot: u32) -> AnnotationRef {
    AnnotationRef::ObjectNumber {
        page: PageRef { page_object_number: 1 },
        annot_object_number: annot,
    }
}

fn sent_ops(thread: &KernelThread<TestKernel>) -> Vec<Value> {
    block_on(thread.call(|_| OPS.with(|o| o.borrow().clone()))).unwrap()
}

#[derive(Default)]
struct Events(Mutex<Vec<AnnotationEvent>>, AtomicUsize);

impl AnnotationEventListener for Events {
    fn on_event(&self, event: AnnotationEvent) {
        self.0.lock().unwrap().push(event);
    }
    fn on_end(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn the_records_read_as_the_engine_wrote_them() {
    let (_thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    assert_eq!(block_on(annotations.status()).unwrap(), ResourceStatus::Ready);
    let all = block_on(annotations.list(None)).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].annotation_ref, obj(5));
    assert_eq!(all[0].subtype, "square");
    assert_eq!(all[0].contents.as_deref(), Some("Note"));
    assert_eq!(all[0].author.as_deref(), Some("Ada"));
    let fields: Value = serde_json::from_str(&all[0].fields_json).unwrap();
    assert_eq!(fields["strokeWidth"], 2);
    let filtered = block_on(
        annotations
            .list(Some(AnnotationFilter { subtype: Some("ink".into()), ..Default::default() })),
    )
    .unwrap();
    assert!(filtered.is_empty());
}

#[test]
fn create_then_update_then_delete_is_observed() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let events = Arc::new(Events::default());
    let _sub = annotations.subscribe(events.clone());
    let fields =
        json!({ "subtype": "square", "box": { "x": 100, "y": 100, "width": 100, "height": 100 } });
    let created = block_on(annotations.create(
        PageRef { page_object_number: 1 },
        fields.to_string(),
        None,
        None,
        None,
        token(),
    ))
    .unwrap();
    assert_eq!(created, obj(10));
    block_on(annotations.update(
        created.clone(),
        json!({ "contents": "Edited" }).to_string(),
        None,
        token(),
    ))
    .unwrap();
    block_on(annotations.delete(created, None, token())).unwrap();
    let kinds: Vec<_> = sent_ops(&thread).iter().map(|op| op["type"].clone()).collect();
    assert_eq!(
        kinds,
        vec![json!("annotations.create"), json!("annotations.update"), json!("annotations.delete")]
    );
    let seen = events.0.lock().unwrap();
    assert!(seen.iter().any(|e| matches!(e, AnnotationEvent::Created { .. })), "{seen:?}");
    assert!(seen.iter().any(|e| matches!(e, AnnotationEvent::Updated { .. })), "{seen:?}");
    assert!(seen.iter().any(|e| matches!(e, AnnotationEvent::Deleted { .. })), "{seen:?}");
}

#[test]
fn a_refused_delete_rejects_and_the_record_stays() {
    let (_thread, annotations) = handle_over(vec![square(99, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    assert!(block_on(annotations.delete(obj(99), None, token())).is_err());
    assert_eq!(block_on(annotations.list(None)).unwrap().len(), 1);
}

#[test]
fn a_closed_documents_capability_refuses_with_instance_closed() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(thread.call(|k| k.close())).unwrap().unwrap();
    for error in [
        block_on(annotations.list(None)).map(|_| ()).unwrap_err(),
        block_on(annotations.can_create()).map(|_| ()).unwrap_err(),
        block_on(annotations.refresh(token())).unwrap_err(),
    ] {
        assert_eq!(code(&error), Some("instance-closed"), "{error:?}");
    }
}

#[test]
fn closing_the_document_ends_its_subscriptions() {
    let (thread, annotations) = handle_over(vec![]);
    let events = Arc::new(Events::default());
    let _sub = annotations.subscribe(events.clone());
    block_on(thread.call(|_| ())).unwrap();
    block_on(thread.call(|k| k.close())).unwrap().unwrap();
    assert_eq!(events.1.load(Ordering::SeqCst), 1);
}

#[test]
fn cancelling_a_create_before_it_runs_creates_nothing() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let (parked_tx, parked) = std::sync::mpsc::channel::<()>();
    let blocker = thread.call(move |_| {
        parked_tx.send(()).unwrap();
        gate.recv().unwrap();
    });
    parked.recv().unwrap();
    let cancel = token();
    let fields =
        json!({ "subtype": "square", "box": { "x": 0, "y": 0, "width": 10, "height": 10 } });
    let create = annotations.create(
        PageRef { page_object_number: 1 },
        fields.to_string(),
        None,
        None,
        None,
        cancel.clone(),
    );
    cancel.cancel();
    release.send(()).unwrap();
    block_on(blocker).unwrap();
    let error = block_on(create).unwrap_err();
    assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}");
    assert!(block_on(annotations.list(None)).unwrap().is_empty());
}

// ── what a list says of deleting each row ───────────────────────────────────

/// `square` on page `page`.
fn square_on(page: u32, annot: u32, extra: Value) -> Value {
    let page = json!({ "kind": "objectNumber", "objectNumber": page });
    let mut dto = square(annot, extra);
    dto["ref"]["page"] = page.clone();
    dto["page"] = page;
    dto
}

/// An annotation can be deleted when all that goes with it can: its replies,
/// their replies, its grouped parts and its popup, on its own page.
#[test]
fn a_list_says_which_annotations_can_be_deleted_with_what_goes_with_them() {
    let reply = |to: u32| json!({ "to": ref_json(to), "type": "reply" });
    let part = |to: u32| json!({ "to": ref_json(to), "type": "group" });
    let (_thread, annotations) = handle_on(
        2,
        vec![
            // A thread listed out of order, its last reply locked.
            square(7, json!({ "reply": reply(6), "locked": true })),
            square(5, json!({})),
            square(6, json!({ "reply": reply(5) })),
            square(8, json!({ "reply": reply(5) })),
            // A group with a locked part, and one without.
            square(10, json!({})),
            square(11, json!({ "reply": part(10), "locked": true })),
            square(12, json!({})),
            square(13, json!({ "reply": part(12) })),
            // A locked popup.
            square(14, json!({})),
            square(15, json!({ "subtype": "popup", "parent": ref_json(14), "locked": true })),
            // Locked on another page: it goes with nothing here.
            square_on(2, 20, json!({ "reply": reply(13), "locked": true })),
        ],
    );
    block_on(annotations.refresh(token())).unwrap();
    let deletable = || -> Vec<(u32, bool)> {
        block_on(annotations.list(None))
            .unwrap()
            .iter()
            .map(|a| match a.annotation_ref {
                AnnotationRef::ObjectNumber { annot_object_number, .. } => {
                    (annot_object_number, a.can_delete)
                }
                ref other => panic!("{other:?}"),
            })
            .collect()
    };
    let rows = [
        (7, false),
        (5, false),
        (6, false),
        (8, true),
        (10, false),
        (11, false),
        (12, true),
        (13, true),
        (14, false),
        (15, false),
        (20, false),
    ];
    assert_eq!(deletable(), rows);
    for (annot, can) in rows.into_iter().filter(|(annot, _)| *annot != 20) {
        assert_eq!(block_on(annotations.can_delete(obj(annot))).unwrap(), can, "{annot}");
    }
    // What blocks a thread, in the order the delete would take it.
    let blocked = block_on(annotations.threads().delete_thread(obj(5), token())).unwrap().failed;
    let blocked: Vec<AnnotationRef> = blocked.into_iter().map(|f| f.annotation_ref).collect();
    assert_eq!(blocked, [obj(7)]);
    // The answers follow a change of the records.
    block_on(annotations.update(
        obj(7),
        json!({ "subtype": "square", "locked": false }).to_string(),
        None,
        token(),
    ))
    .unwrap();
    assert_eq!(deletable()[..4], [(7, true), (5, true), (6, true), (8, true)]);
}

/// `list` of 4,000 annotations, over 100 pages and on one, finishes well
/// inside a hang ceiling: how a page's annotations hang together is worked
/// out once, not once per row. The ceiling catches a quadratic walk (minutes
/// in a debug build), not a slow machine.
#[test]
fn listing_four_thousand_annotations_stays_linear() {
    const COUNT: u32 = 4_000;
    for pages in [100, 1] {
        let all = (0..COUNT).map(|i| square_on(1 + i % pages, 1_000 + i, json!({}))).collect();
        let (_thread, annotations) = handle_on(pages, all);
        block_on(annotations.refresh(token())).unwrap();
        let started = std::time::Instant::now();
        let listed = block_on(annotations.list(None)).unwrap();
        let took = started.elapsed();
        println!("list of {COUNT} over {pages} pages: {took:?}");
        assert_eq!(listed.len(), COUNT as usize);
        assert!(listed.iter().all(|a| a.can_delete));
        assert!(took < std::time::Duration::from_secs(10), "over {pages} pages: {took:?}");
    }
}

#[test]
fn selecting_two_annotations_and_grouping_them() {
    let (_thread, annotations) = handle_over(vec![
        square(5, json!({})),
        square(6, json!({ "rect": { "x": 300, "y": 300, "width": 50, "height": 50 } })),
    ]);
    block_on(annotations.refresh(token())).unwrap();
    let selection = annotations.selection();
    block_on(selection.select(vec![obj(5), obj(6)], None)).unwrap();
    assert_eq!(block_on(selection.refs()).unwrap(), vec![obj(5), obj(6)]);
    assert!(block_on(selection.can_group()).unwrap());
    block_on(selection.clear()).unwrap();
    assert!(block_on(selection.refs()).unwrap().is_empty());
}

#[test]
fn a_selection_properties_read_names_what_is_mixed() {
    let (_thread, annotations) =
        handle_over(vec![square(5, json!({ "opacity": 1 })), square(6, json!({ "opacity": 0.5 }))]);
    block_on(annotations.refresh(token())).unwrap();
    let selection = annotations.selection();
    block_on(selection.select(vec![obj(5), obj(6)], None)).unwrap();
    let props = block_on(selection.props()).unwrap();
    assert!(props.mixed.iter().any(|k| k == "opacity"), "{props:?}");
}

#[test]
fn toggling_bold_without_a_free_text_selection_writes_nothing() {
    let (thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let selection = annotations.selection();
    block_on(selection.select(vec![obj(5)], None)).unwrap();
    block_on(selection.toggle_text_format(AnnotationTextFormat::Bold, token())).unwrap();
    assert!(sent_ops(&thread).is_empty());
}

#[test]
fn the_default_tools_are_listed_and_their_defaults_change() {
    let (_thread, annotations) = handle_over(vec![]);
    let tools = annotations.tools();
    let all = block_on(tools.tools()).unwrap();
    let ink = all.iter().find(|t| t.subtype == "ink").expect("an ink tool");
    let properties = block_on(tools.properties(ink.id.clone())).unwrap();
    assert!(properties.properties.iter().any(|p| p.key == "strokeWidth"), "{properties:?}");
    block_on(tools.update_defaults(ink.id.clone(), json!({ "strokeWidth": 4 }).to_string()))
        .unwrap();
    let defaults: Value =
        serde_json::from_str(&block_on(tools.defaults(ink.id.clone())).unwrap()).unwrap();
    assert_eq!(defaults["strokeWidth"], 4);
}

#[test]
fn a_stamp_placed_from_png_bytes_sends_its_bytes() {
    let png = include_bytes!("../../../../tooling/engine-conformance/fixtures/tiny.png").to_vec();
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    block_on(annotations.drafts().place_stamp(
        AnnotationStampSource {
            bytes: png,
            mime_type: Some("image/png".into()),
            name: None,
            subject: None,
        },
        AnnotationStampPlacement {
            page: PageRef { page_object_number: 1 },
            center: epdf_ffi::Point { x: 300.0, y: 400.0 },
            rotation: None,
        },
        Some(120.0),
        token(),
    ))
    .unwrap();
    let ops = sent_ops(&thread);
    let create = ops.iter().find(|op| op["type"] == "annotations.create").expect("a create");
    assert_eq!(create["data"]["subtype"], "stamp", "{create}");
}

#[test]
fn a_reply_lands_in_its_thread() {
    let (_thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let threads = annotations.threads();
    let reply = block_on(threads.reply(obj(5), "Agreed".into(), token())).unwrap();
    assert_eq!(reply, obj(10));
    assert!(block_on(threads.permissions(obj(5))).unwrap().can_reply);
    block_on(threads.set_status(obj(5), AnnotationThreadStatus::Accepted, token())).unwrap();
}

/// A thread carries the comments of its root's grouped parts, apart from the
/// replies.
#[test]
fn a_thread_has_the_comments_of_its_grouped_parts() {
    let to = |kind: &str| json!({ "to": ref_json(5), "type": kind });
    let (_thread, annotations) = handle_over(vec![
        square(5, json!({ "contents": "Root" })),
        square(6, json!({ "contents": "Part", "author": "Grace", "reply": to("group") })),
        square(7, json!({ "contents": "Reply", "reply": to("reply") })),
    ]);
    block_on(annotations.refresh(token())).unwrap();
    let threads = block_on(annotations.threads().threads()).unwrap();
    assert_eq!(threads.len(), 1);
    let refs = |list: &[AnnotationComment]| -> Vec<AnnotationRef> {
        list.iter().map(|c| c.annotation_ref.clone()).collect()
    };
    assert_eq!(refs(&threads[0].replies), [obj(7)]);
    assert_eq!(refs(&threads[0].grouped_parts), [obj(6)]);
    assert_eq!(threads[0].grouped_parts[0].contents.as_deref(), Some("Part"));
    assert_eq!(threads[0].grouped_parts[0].author.as_deref(), Some("Grace"));
    // Any member of the thread names it.
    let of_part = block_on(annotations.threads().thread(obj(6))).unwrap();
    assert_eq!(of_part.as_ref(), Some(&threads[0]));
}

#[test]
fn a_polygon_draft_has_nothing_to_finish_before_drawing() {
    let (_thread, annotations) = handle_over(vec![]);
    let drafts = annotations.drafts();
    assert!(block_on(drafts.creation_draft()).unwrap().is_none());
    assert_eq!(block_on(drafts.finish_creation_draft(token())).unwrap(), None);
    assert!(!block_on(drafts.has_creation_awaiting_click()).unwrap());
}

use epdf_plugin_annotation::ffi::{
    AnnotationFilePicker, AnnotationFilePromptRequest, AnnotationPickedFile,
};

/// Make `id` the hub's active tool, as a toolbar tap would.
fn activate(thread: &KernelThread<TestKernel>, id: &'static str) {
    block_on(thread.call(move |k| {
        k.capability(&epdf_plugin_interaction::INTERACTION).unwrap().activate_tool(id)
    }))
    .unwrap()
    .unwrap();
}

fn tiny_png() -> AnnotationPickedFile {
    AnnotationPickedFile {
        bytes: include_bytes!("../../../../tooling/engine-conformance/fixtures/tiny.png").to_vec(),
        name: Some("tiny.png".into()),
        mime_type: Some("image/png".into()),
    }
}

struct OnePng(Mutex<Vec<AnnotationFilePromptRequest>>);

#[async_trait::async_trait]
impl AnnotationFilePicker for OnePng {
    async fn pick(&self, request: AnnotationFilePromptRequest) -> Option<AnnotationPickedFile> {
        self.0.lock().unwrap().push(request);
        Some(tiny_png())
    }
}

struct Cancels;

#[async_trait::async_trait]
impl AnnotationFilePicker for Cancels {
    async fn pick(&self, _request: AnnotationFilePromptRequest) -> Option<AnnotationPickedFile> {
        None
    }
}

/// Wait (bounded) for the picked file's create to reach the engine.
fn wait_for_create(thread: &KernelThread<TestKernel>) -> Option<Value> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        if let Some(op) = sent_ops(thread).into_iter().find(|op| op["type"] == "annotations.create")
        {
            return Some(op);
        }
        if std::time::Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[test]
fn a_requested_stamp_asks_the_picker_and_places_what_it_returns() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    activate(&thread, "stamp");
    let picker = Arc::new(OnePng(Mutex::new(Vec::new())));
    block_on(annotations.set_file_picker(Some(picker.clone()))).unwrap();
    let page = PageRef { page_object_number: 1 };
    assert!(
        block_on(annotations.drafts().request_stamp_at(
            page,
            epdf_ffi::Point { x: 100.0, y: 100.0 },
            None
        ))
        .unwrap()
    );
    let create = wait_for_create(&thread).expect("a stamp was created");
    assert_eq!(create["data"]["subtype"], "stamp", "{create}");
    assert_eq!(picker.0.lock().unwrap().len(), 1);
}

#[test]
fn a_cancelled_pick_places_nothing() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    activate(&thread, "stamp");
    block_on(annotations.set_file_picker(Some(Arc::new(Cancels)))).unwrap();
    let page = PageRef { page_object_number: 1 };
    assert!(
        block_on(annotations.drafts().request_stamp_at(
            page,
            epdf_ffi::Point { x: 100.0, y: 100.0 },
            None
        ))
        .unwrap()
    );
    std::thread::sleep(std::time::Duration::from_millis(100));
    block_on(thread.call(|_| ())).unwrap();
    assert!(block_on(annotations.list(None)).unwrap().is_empty());
    assert!(sent_ops(&thread).is_empty());
}

/// `None` takes the picker away, which gives the viewer's own way back; it doesn't turn the tools
/// off, as a `null` provider does. This kernel has no host to pick with, so its way is a refusal in
/// the log, with the click taken.
#[test]
fn no_picker_is_the_viewers_own_way() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    activate(&thread, "stamp");
    let picker = Arc::new(OnePng(Mutex::new(Vec::new())));
    block_on(annotations.set_file_picker(Some(picker.clone()))).unwrap();
    block_on(annotations.set_file_picker(None)).unwrap();
    let page = PageRef { page_object_number: 1 };
    let point = epdf_ffi::Point { x: 100.0, y: 100.0 };
    assert!(block_on(annotations.drafts().request_stamp_at(page, point, None)).unwrap());
    block_on(thread.call(|_| ())).unwrap();
    assert!(picker.0.lock().unwrap().is_empty());
    assert!(sent_ops(&thread).is_empty());
}

#[test]
fn a_pick_that_lands_after_a_tool_change_places_nothing() {
    struct Slow;
    #[async_trait::async_trait]
    impl AnnotationFilePicker for Slow {
        async fn pick(&self, _r: AnnotationFilePromptRequest) -> Option<AnnotationPickedFile> {
            std::thread::sleep(std::time::Duration::from_millis(150));
            Some(tiny_png())
        }
    }
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    activate(&thread, "stamp");
    block_on(annotations.set_file_picker(Some(Arc::new(Slow)))).unwrap();
    let page = PageRef { page_object_number: 1 };
    assert!(
        block_on(annotations.drafts().request_stamp_at(
            page,
            epdf_ffi::Point { x: 100.0, y: 100.0 },
            None
        ))
        .unwrap()
    );
    // The user switches tools while the picker is still open.
    activate(&thread, "note");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(block_on(annotations.list(None)).unwrap().is_empty());
    assert!(sent_ops(&thread).is_empty());
}

/// `createFromSelection` resolves `{ annotations }` (`write/markup.ts`
/// `createFromSelection`); the handle answers the created annotations'
/// refs. Over the engine of the `annotation-markup.json` vector
/// `create-from-selection-anchors-at-the-end-glyph`, which has the text a
/// selection needs, with that case's selection and tool: its tables answer
/// the creates the case recorded.
#[test]
fn creating_from_the_selection_answers_the_created_refs() {
    use epdf_ffi::KernelBound;
    use epdf_plugin_selection::{SELECTION, SelectionRangeInput, selection_plugin};
    let vectors: Value = serde_json::from_str(&plugin_conformance::read_vector_text(
        "plugins/annotation-markup.json",
    ))
    .unwrap();
    let engine = vectors["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "create-from-selection-anchors-at-the-end-glyph")
        .expect("the vector case")["engine"]
        .clone();
    let thread = KernelThread::spawn(move |_| {
        TestKernel::open(
            vec![
                interaction_plugin(InteractionConfig::default()),
                selection_plugin(Default::default()),
                annotation_plugin(None),
            ],
            TestSpec::new(engine),
        )
    })
    .unwrap();
    let post = thread.post();
    let (annotations, selection) = block_on(thread.call(move |k| {
        (
            AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post.clone()),
            KernelBound::new(k.capability(&SELECTION).unwrap(), post),
        )
    }))
    .unwrap();
    block_on(annotations.refresh(token())).unwrap();
    let page = epdf_kernel::geometry::PageRef::new(1);
    block_on(selection.call_promise(move |s| Ok(s.ensure_loaded(page)), |_| ())).unwrap();
    block_on(
        selection.call(move |s| s.select(SelectionRangeInput::Span { page, start: 0, count: 3 })),
    )
    .unwrap();
    let before = block_on(annotations.list(None)).unwrap().len();
    let refs =
        block_on(annotations.drafts().create_from_selection("replace-text".into(), None, token()))
            .unwrap();
    assert!(!refs.is_empty(), "no refs answered");
    let listed = block_on(annotations.list(None)).unwrap();
    assert!(listed.len() > before, "{listed:?}");
    for made in &refs {
        assert!(listed.iter().any(|a| &a.annotation_ref == made), "{made:?} is not listed");
    }
}

fn sent_of(thread: &KernelThread<TestKernel>, kind: &str) -> Vec<Value> {
    sent_ops(thread).into_iter().filter(|op| op["type"] == kind).collect()
}

#[test]
fn duplicating_answers_the_copies_and_sends_one_copy_op() {
    let (thread, annotations) = handle_over(vec![square(5, json!({})), square(6, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let options = AnnotationDuplicateOptions {
        offset: Some(Point { x: 10.0, y: 10.0 }),
        ..Default::default()
    };
    let result = block_on(annotations.duplicate(vec![obj(5), obj(6)], options, token())).unwrap();
    let copies: Vec<AnnotationRef> =
        result.annotations.iter().map(|a| a.annotation_ref.clone()).collect();
    assert_eq!(copies.len(), 2, "{result:?}");
    assert!(!copies.contains(&obj(5)) && !copies.contains(&obj(6)), "{copies:?}");
    assert_eq!(result.dropped_json, "[]");
    let ops = sent_of(&thread, "annotations.copy");
    assert_eq!(ops.len(), 1, "{ops:?}");
    assert_eq!(ops[0]["refs"].as_array().map(Vec::len), Some(2));
    assert_eq!(ops[0]["offset"], json!({ "x": 10.0, "y": 10.0 }));
}

#[test]
fn duplicating_nothing_sends_nothing() {
    let (thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let result =
        block_on(annotations.duplicate(vec![], AnnotationDuplicateOptions::default(), token()))
            .unwrap();
    assert!(result.annotations.is_empty());
    assert!(sent_ops(&thread).is_empty());
}

#[test]
fn duplicating_a_missing_annotation_is_not_found() {
    let (thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let error = block_on(annotations.duplicate(
        vec![obj(77)],
        AnnotationDuplicateOptions::default(),
        token(),
    ))
    .unwrap_err();
    assert_eq!(code(&error), Some("not-found"), "{error:?}");
    assert!(sent_of(&thread, "annotations.copy").is_empty());
}

#[test]
fn can_duplicate_is_false_for_a_locked_or_missing_annotation() {
    let (_thread, annotations) =
        handle_over(vec![square(5, json!({})), square(6, json!({ "locked": true }))]);
    block_on(annotations.refresh(token())).unwrap();
    assert!(block_on(annotations.can_duplicate(vec![obj(5)])).unwrap());
    assert!(!block_on(annotations.can_duplicate(vec![obj(6)])).unwrap());
    assert!(!block_on(annotations.can_duplicate(vec![obj(5), obj(6)])).unwrap());
    assert!(!block_on(annotations.can_duplicate(vec![obj(77)])).unwrap());
    assert!(!block_on(annotations.can_duplicate(vec![])).unwrap());
}

#[test]
fn a_square_is_movable_and_a_missing_one_is_not() {
    let (_thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    assert!(block_on(annotations.is_movable(obj(5))).unwrap());
    assert!(!block_on(annotations.is_movable(obj(77))).unwrap());
}

#[test]
fn the_selection_duplicates_and_reports_whether_it_can() {
    let (thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let selection = annotations.selection();
    assert!(!block_on(selection.can_duplicate()).unwrap());
    let nothing = block_on(selection.duplicate(None, token())).unwrap();
    assert!(nothing.annotations.is_empty());
    assert!(sent_ops(&thread).is_empty());
    block_on(selection.select(vec![obj(5)], None)).unwrap();
    assert!(block_on(selection.can_duplicate()).unwrap());
    let result = block_on(selection.duplicate(Some(Point { x: 20.0, y: 0.0 }), token())).unwrap();
    assert_eq!(result.annotations.len(), 1, "{result:?}");
    assert_ne!(result.annotations[0].annotation_ref, obj(5));
    assert_eq!(sent_of(&thread, "annotations.copy")[0]["offset"], json!({ "x": 20.0, "y": 0.0 }));
}

/// A rectilinear scale: 1 in on the page is `feet` ft.
fn scale_json(feet: f64) -> String {
    let format = |unit: &str, c: f64| json!({ "unit": unit, "conversion": c, "precision": 100 });
    json!({ "subtype": "rectilinear", "ratio": format!("1 in = {feet} ft"),
        "x": [format("ft", feet / 72.0)], "distance": [format("ft", 1.0)],
        "area": [format("sq ft", 1.0)] })
    .to_string()
}

#[test]
fn remeasuring_a_page_without_measurements_updates_nothing() {
    let (thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    block_on(annotations.when_remeasurable(token())).unwrap();
    let page = PageRef { page_object_number: 1 };
    let report = block_on(annotations.stage_remeasure(page, scale_json(2.0))).unwrap();
    assert_eq!(report.page, page);
    assert!(report.updated.is_empty() && report.skipped.is_empty() && report.failed.is_empty());
    assert_eq!(report.error, None);
    assert!(sent_ops(&thread).is_empty());
}

#[test]
fn remeasuring_before_the_annotations_load_reports_an_error() {
    let thread = KernelThread::spawn(|_| {
        // `annotations.list` never answers, so the records never load.
        let mut engine = spec(vec![]).engine;
        engine["documents"]["a"]["responses"] =
            json!([{ "path": "annotations.list", "defer": "list" }]);
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), annotation_plugin(None)],
            TestSpec::new(engine),
        )
    })
    .unwrap();
    let post = thread.post();
    let annotations = block_on(
        thread.call(move |k| AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post)),
    )
    .unwrap();
    let report =
        block_on(annotations.stage_remeasure(PageRef { page_object_number: 1 }, scale_json(2.0)))
            .unwrap();
    assert!(report.error.is_some(), "{report:?}");
    assert!(report.updated.is_empty());
}

#[test]
fn a_scale_that_is_not_an_object_is_invalid_input() {
    let (_thread, annotations) = handle_over(vec![]);
    let error =
        block_on(annotations.stage_remeasure(PageRef { page_object_number: 1 }, "[1]".into()))
            .unwrap_err();
    assert_eq!(code(&error), Some("invalid-input"), "{error:?}");
}

/// A handle whose engine holds every `apply` until it is settled or aborted.
fn handle_deferring_apply(
    annotations: Vec<Value>,
) -> (KernelThread<TestKernel>, Arc<AnnotationHandle>) {
    let thread = KernelThread::spawn(move |_| {
        let mut spec = listing(annotations);
        spec.engine["documents"]["a"]["responses"] = json!([{ "path": "apply", "defer": "apply" }]);
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), annotation_plugin(None)],
            spec,
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post)),
    )
    .unwrap();
    (thread, handle)
}

/// Poll `call` until the engine holds its `apply`, cancel `token`, and
/// expect `operation-cancelled`.
fn cancel_mid_apply<T: std::fmt::Debug>(
    thread: &KernelThread<TestKernel>,
    call: impl std::future::Future<Output = Result<T, ViewerError>>,
    token: Arc<CancelToken>,
) {
    use std::task::{Context, Poll};
    let mut call = Box::pin(call);
    let mut cx = Context::from_waker(futures::task::noop_waker_ref());
    assert!(call.as_mut().poll(&mut cx).is_pending());
    let applying =
        block_on(thread.call(|k| k.engine.log_since(0).iter().any(|e| e["path"] == "apply")))
            .unwrap();
    assert!(applying, "the copy never reached the engine");
    token.cancel();
    block_on(thread.call(|_| ())).unwrap();
    match call.as_mut().poll(&mut cx) {
        Poll::Ready(Err(error)) => {
            assert_eq!(code(&error), Some("operation-cancelled"), "{error:?}")
        }
        other => panic!("the cancel did not end the call: {other:?}"),
    }
}

#[test]
fn cancelling_a_duplicate_while_the_engine_copies_ends_it() {
    let (thread, annotations) = handle_deferring_apply(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let cancel = token();
    let call =
        annotations.duplicate(vec![obj(5)], AnnotationDuplicateOptions::default(), cancel.clone());
    cancel_mid_apply(&thread, call, cancel);
}

#[test]
fn cancelling_a_selection_duplicate_while_the_engine_copies_ends_it() {
    let (thread, annotations) = handle_deferring_apply(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let selection = annotations.selection();
    block_on(selection.select(vec![obj(5)], None)).unwrap();
    let cancel = token();
    let call = selection.duplicate(None, cancel.clone());
    cancel_mid_apply(&thread, call, cancel);
}

/// A line dimension with `extra` over it.
fn dimension(annot: u32, extra: Value) -> Value {
    let mut line = square(
        annot,
        json!({ "subtype": "line", "intent": "line-dimension",
        "measure": serde_json::from_str::<Value>(&scale_json(1.0)).unwrap() }),
    );
    if let (Value::Object(line), Value::Object(extra)) = (&mut line, extra) {
        line.extend(extra);
    }
    line
}

#[test]
fn remeasuring_reports_each_measurement_it_skips_and_why() {
    let (thread, annotations) = handle_over(vec![
        dimension(5, json!({ "locked": true })),
        dimension(6, json!({ "measure": { "subtype": "geospatial" } })),
        // No line points: there is nothing to read at the new scale.
        dimension(7, json!({})),
    ]);
    block_on(annotations.refresh(token())).unwrap();
    let report =
        block_on(annotations.stage_remeasure(PageRef { page_object_number: 1 }, scale_json(2.0)))
            .unwrap();
    let reasons: Vec<(AnnotationRef, AnnotationRemeasureSkipReason)> =
        report.skipped.iter().map(|s| (s.annotation_ref.clone(), s.reason)).collect();
    assert_eq!(
        reasons,
        vec![
            (obj(5), AnnotationRemeasureSkipReason::Locked),
            (obj(6), AnnotationRemeasureSkipReason::ForeignMeasure),
            (obj(7), AnnotationRemeasureSkipReason::Unavailable),
        ],
        "{report:?}"
    );
    assert!(report.updated.is_empty() && report.failed.is_empty() && report.error.is_none());
    assert!(sent_ops(&thread).is_empty());
}

#[test]
fn a_duplicate_offset_that_is_not_finite_is_invalid_input() {
    let (thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let options = AnnotationDuplicateOptions {
        offset: Some(Point { x: f64::NAN, y: 0.0 }),
        ..Default::default()
    };
    let error = block_on(annotations.duplicate(vec![obj(5)], options, token())).unwrap_err();
    assert_eq!(code(&error), Some("invalid-input"), "{error:?}");
    let selection = annotations.selection();
    block_on(selection.select(vec![obj(5)], None)).unwrap();
    let error = block_on(selection.duplicate(Some(Point { x: 0.0, y: f64::INFINITY }), token()))
        .unwrap_err();
    assert_eq!(code(&error), Some("invalid-input"), "{error:?}");
    assert!(sent_ops(&thread).is_empty());
}

/// CU-C8 (CU-C6-D5): a native drag preview takes the page's display
/// rotation, so an upright tool previews on a turned page the box its commit
/// will place, not the one it would place upright.
#[test]
fn a_native_drag_preview_lays_out_by_the_pages_display_rotation() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let drafts = annotations.drafts();
    let preview = |rotation: Option<f64>| {
        block_on(drafts.preview_placement(
            "free-text".into(),
            PageRef { page_object_number: 1 },
            Point { x: 100.0, y: 100.0 },
            Point { x: 300.0, y: 160.0 },
            rotation,
        ))
        .unwrap();
        let items = block_on(thread.call(|k| {
            k.capability(&ANNOTATION)
                .unwrap()
                .list_page_items(&page_json(), None)
                .unwrap()
                .as_ref()
                .clone()
        }))
        .unwrap();
        let placing: Vec<Value> = items.as_array().unwrap().to_vec();
        assert_eq!(placing.len(), 1, "{items}");
        placing[0].clone()
    };
    let upright = preview(None);
    let turned = preview(Some(90.0));
    assert_eq!(preview(Some(0.0)), upright);
    assert_ne!(turned, upright, "the display rotation did not reach the preview");
    block_on(drafts.clear_placement_preview()).unwrap();
}

/// A record the annotation plugin owns carries no accent; only a lent form
/// widget does (`a_lent_widget_shows_its_group_accent` in epdf-viewer-host).
#[test]
fn an_owned_record_has_no_accent() {
    let (_thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let all = block_on(annotations.list(None)).unwrap();
    assert_eq!(all[0].accent, None);
}

/// The `opId` an `import(bundle, options)` sends its verb, `options` as
/// JSON text, or the import's refusal when it sends nothing.
fn import_op_id(options: &str) -> Result<Value, String> {
    use std::future::Future;
    use std::task::{Context, Poll};
    let thread = KernelThread::spawn(|_| {
        let mut spec = spec(vec![]);
        spec.engine["documents"]["a"]["responses"] =
            json!([{"path":"annotations.import","defer":"import"}]);
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), annotation_plugin(None)],
            spec,
        )
    })
    .unwrap();
    let post = thread.post();
    let annotation = block_on(
        thread.call(move |k| AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post)),
    )
    .unwrap();
    let token = CancelToken::new();
    let bundle =
        json!({"format":"embedpdf/annotations","version":1,"pages":[],"items":[],"resources":{}});
    let mut import = Box::pin(annotation.import(bundle.to_string(), options.into(), token.clone()));
    let mut cx = Context::from_waker(futures::task::noop_waker_ref());
    // Polled again only while pending: a settled `async fn` must not resume.
    let first = import.as_mut().poll(&mut cx);
    block_on(thread.call(|_| ())).unwrap();
    let sent =
        block_on(thread.call(|k| {
            k.engine.log_since(0).into_iter().find(|e| e["path"] == "annotations.import")
        }))
        .unwrap();
    let settled = match first {
        Poll::Pending => import.as_mut().poll(&mut cx),
        ready => ready,
    };
    match settled {
        Poll::Ready(Err(error)) => {
            assert!(sent.is_none(), "a refused import reached the engine: {sent:?}");
            Err(format!("{error:?}"))
        }
        Poll::Ready(Ok(_)) => panic!("a deferred import settled"),
        Poll::Pending => {
            token.cancel();
            Ok(sent.expect("the import reached the engine")["args"][1]["opId"].clone())
        }
    }
}

/// `import(bundle, { opId })` stages its change under the caller's `opId`
/// as given, and `opIdOf` reads a number as `String(n)`: the import is sent
/// under `"42"`, not under an id of its own.
#[test]
fn an_import_runs_under_a_numeric_op_id_as_its_string() {
    assert_eq!(import_op_id(r#"{"opId":42}"#), Ok(json!("42")));
}

/// One rule on every path: an `opId` that is neither a string nor a
/// number is refused with `InvalidArg` before anything is staged or sent,
/// as `op_id_of` refuses it, so the change's id and the id its verb runs
/// under are always the same. A `null` one is no `opId`: one fresh id is
/// minted, and the verb runs under it.
#[test]
fn an_import_refuses_an_op_id_it_cannot_read_before_staging() {
    for options in [r#"{"opId":{}}"#, r#"{"opId":true}"#, r#"{"opId":[1,2]}"#] {
        let refused = import_op_id(options).expect_err(options);
        // `InvalidArg`, as the kernel hands a plugin caller an engine refusal.
        assert!(refused.contains(r#"code: Some("invalid-input")"#), "{options}: {refused}");
        assert!(refused.contains("opId must be 1 to 255"), "{options}: {refused}");
    }
    let fresh = import_op_id(r#"{"opId":null}"#).unwrap();
    assert!(fresh.as_str().is_some_and(|id| id.len() == 36), "{fresh}");
}

// ── overlay items: draft and ghost draw lists ───────────────────────────────

use epdf_plugin_annotation::ffi::{
    AnnotationOverlayItem, AnnotationOverlaySource, AnnotationPageQuads, AnnotationPathSegment,
    AnnotationSceneNode, AnnotationScenePaint, AnnotationViewEnv,
};

fn overlay(annotations: &AnnotationHandle) -> Vec<AnnotationOverlayItem> {
    block_on(annotations.drafts().overlay_items(
        PageRef { page_object_number: 1 },
        AnnotationViewEnv { zoom: 1.0, rotation: 0.0 },
    ))
    .unwrap()
}

/// Send one pointer sample of `tool`'s drawing, in page space, as the
/// hub's draw handler does (`tools/handlers.rs`, `DrawHandler`).
fn draw(
    thread: &KernelThread<TestKernel>,
    tool: &'static str,
    phase: &'static str,
    x: f64,
    y: f64,
) {
    block_on(thread.call(move |k| {
        k.capability(&ANNOTATION).unwrap().create_pointer(
            tool,
            phase,
            &page_json(),
            Point { x, y }.into(),
            false,
            None,
        )
    }))
    .unwrap()
    .unwrap();
}

/// Draw a stroke with `tool`, leaving the pointer down.
fn stroke_down(thread: &KernelThread<TestKernel>, tool: &'static str) {
    activate(thread, tool);
    draw(thread, tool, "down", 100.0, 100.0);
    draw(thread, tool, "move", 140.0, 120.0);
    draw(thread, tool, "move", 180.0, 160.0);
}

fn paint_of(node: &AnnotationSceneNode) -> &AnnotationScenePaint {
    match node {
        AnnotationSceneNode::Rectangle { paint, .. }
        | AnnotationSceneNode::Ellipse { paint, .. }
        | AnnotationSceneNode::Line { paint, .. }
        | AnnotationSceneNode::Poly { paint, .. }
        | AnnotationSceneNode::Path { paint, .. }
        | AnnotationSceneNode::Text { paint, .. } => paint,
    }
}

fn tool_default(annotations: &AnnotationHandle, tool: &str, key: &str) -> Value {
    let defaults: Value =
        serde_json::from_str(&block_on(annotations.tools().defaults(tool.into())).unwrap())
            .unwrap();
    defaults[key].clone()
}

/// The pen groups strokes into one draft: a finished stroke draws as its
/// fitted curves (a path), the one under the pointer as a polyline.
#[test]
fn an_ink_stroke_being_drawn_is_one_draft_item_with_a_path() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    stroke_down(&thread, "ink");
    draw(&thread, "ink", "up", 180.0, 160.0);
    draw(&thread, "ink", "down", 300.0, 300.0);
    draw(&thread, "ink", "move", 320.0, 330.0);
    let items = overlay(&annotations);
    assert_eq!(items.len(), 1, "{items:?}");
    let item = &items[0];
    assert_eq!(item.source, AnnotationOverlaySource::Draft);
    assert_eq!(item.opacity, 1.0);
    assert!(!item.nodes.is_empty());
    assert!(
        item.nodes.iter().all(|n| matches!(
            n,
            AnnotationSceneNode::Path { .. } | AnnotationSceneNode::Poly { .. }
        )),
        "{:?}",
        item.nodes
    );
    let first_path = item
        .nodes
        .iter()
        .find_map(|n| match n {
            AnnotationSceneNode::Path { segments, .. } => Some(segments),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a path node: {:?}", item.nodes));
    assert_eq!(first_path[0], AnnotationPathSegment::MoveTo { to: Point { x: 100.0, y: 100.0 } });
    let colour = tool_default(&annotations, "ink", "color");
    assert_eq!(paint_of(&item.nodes[0]).stroke.as_deref(), colour.as_str(), "{:?}", item.nodes);
}

/// A highlighter stroke keeps its blend on the exported paint, so the
/// overlay composites it once, as the page will after commit.
#[test]
fn a_highlighter_stroke_carries_its_blend_and_opacity() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    stroke_down(&thread, "ink-highlight");
    let items = overlay(&annotations);
    assert_eq!(items.len(), 1, "{items:?}");
    let paint = paint_of(&items[0].nodes[0]);
    assert_eq!(paint.blend.as_deref(), Some("multiply"), "{paint:?}");
    let opacity = tool_default(&annotations, "ink-highlight", "opacity").as_f64().unwrap_or(1.0);
    assert_eq!(paint.opacity, opacity, "{paint:?}");
}

#[test]
fn a_finished_stroke_leaves_no_overlay_item() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    stroke_down(&thread, "ink");
    draw(&thread, "ink", "up", 180.0, 160.0);
    block_on(annotations.drafts().finish_ink_draft()).unwrap();
    let items = overlay(&annotations);
    assert!(items.is_empty(), "{items:?}");
}

/// A sibling's drag-to-place preview is a draft (`ghost_items_on` makes it
/// one), drawn at full opacity.
#[test]
fn a_drag_preview_is_a_draft_item() {
    let (_thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    block_on(annotations.drafts().preview_placement(
        "free-text".into(),
        PageRef { page_object_number: 1 },
        Point { x: 100.0, y: 100.0 },
        Point { x: 300.0, y: 160.0 },
        None,
    ))
    .unwrap();
    let items = overlay(&annotations);
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].source, AnnotationOverlaySource::Draft);
    assert_eq!(items[0].opacity, 1.0);
}

/// A tool's hover ghost draws at `ghostOpacity ?? 0.5`.
#[test]
fn a_tool_ghost_is_a_ghost_at_its_opacity() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    block_on(annotations.drafts().hover_ghost_at(
        "note".into(),
        PageRef { page_object_number: 1 },
        Point { x: 100.0, y: 100.0 },
        None,
        None,
    ))
    .unwrap();
    let listed = block_on(thread.call(|k| {
        k.capability(&ANNOTATION).unwrap().list_page_items(&page_json(), None).unwrap()[0].clone()
    }))
    .unwrap();
    let items = overlay(&annotations);
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].source, AnnotationOverlaySource::Ghost);
    assert_eq!(items[0].opacity, listed["ghostOpacity"].as_f64().unwrap_or(0.5), "{listed}");
    assert!(!items[0].nodes.is_empty());
}

#[test]
fn a_markup_preview_is_a_draft_item() {
    let (_thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let quad = json!({
        "upperLeft": { "x": 10, "y": 10 }, "upperRight": { "x": 110, "y": 10 },
        "lowerLeft": { "x": 10, "y": 22 }, "lowerRight": { "x": 110, "y": 22 }
    });
    block_on(annotations.drafts().preview_markup(
        "highlight".into(),
        vec![AnnotationPageQuads {
            page: PageRef { page_object_number: 1 },
            quads_json: json!([quad]).to_string(),
        }],
        None,
    ))
    .unwrap();
    let items = overlay(&annotations);
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].source, AnnotationOverlaySource::Draft);
    assert!(!items[0].nodes.is_empty());
    for node in &items[0].nodes {
        assert!(matches!(node, AnnotationSceneNode::Poly { closed: true, .. }), "{node:?}");
        assert_eq!(paint_of(node).blend.as_deref(), Some("multiply"), "{node:?}");
    }
}

#[test]
fn a_page_with_only_committed_annotations_has_no_overlay_items() {
    let (_thread, annotations) = handle_over(vec![square(5, json!({}))]);
    block_on(annotations.refresh(token())).unwrap();
    let items = overlay(&annotations);
    assert!(items.is_empty(), "{items:?}");
}

// ── overlay subscription: change signal and commits ─────────────────────────

use epdf_plugin_annotation::ffi::AnnotationOverlayListener;

/// Every `on_changed` call's `committed` pages, in order, and the `on_end` count.
#[derive(Default)]
struct OverlayCalls(Mutex<Vec<Vec<PageRef>>>, AtomicUsize);

impl AnnotationOverlayListener for OverlayCalls {
    fn on_changed(&self, committed: Vec<PageRef>) {
        self.0.lock().unwrap().push(committed);
    }
    fn on_end(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }
}

impl OverlayCalls {
    fn calls(&self) -> Vec<Vec<PageRef>> {
        self.0.lock().unwrap().clone()
    }

    /// Wait (bounded) until some call reports a commit; a create may wait
    /// for its object number before it lands.
    fn wait_for_commit(&self, thread: &KernelThread<TestKernel>) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
        while !self.calls().iter().any(|c| !c.is_empty()) && std::time::Instant::now() < deadline {
            block_on(thread.call(|_| ())).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// Subscribe a recorder, and wait until the kernel thread has registered it.
fn overlay_listener(
    thread: &KernelThread<TestKernel>,
    annotations: &AnnotationHandle,
) -> (Arc<OverlayCalls>, Arc<epdf_ffi::Subscription>) {
    let calls = Arc::new(OverlayCalls::default());
    let subscription = annotations.drafts().subscribe_overlay(calls.clone());
    block_on(thread.call(|_| ())).unwrap();
    (calls, subscription)
}

const PAGE_ONE: PageRef = PageRef { page_object_number: 1 };

/// The calls hold exactly one commit, of page 1, and nothing commits before it.
fn assert_one_commit_after(calls: &[Vec<PageRef>], before_finish: usize) {
    let commits: Vec<usize> =
        calls.iter().enumerate().filter(|(_, c)| !c.is_empty()).map(|(i, _)| i).collect();
    assert_eq!(commits.len(), 1, "{calls:?}");
    assert!(commits[0] >= before_finish, "committed before the finish: {calls:?}");
    assert_eq!(calls[commits[0]], vec![PAGE_ONE], "{calls:?}");
}

#[test]
fn an_ink_stroke_reports_each_move_and_its_commit() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    stroke_down(&thread, "ink");
    draw(&thread, "ink", "up", 180.0, 160.0);
    let before_finish = calls.calls().len();
    assert!(before_finish >= 3, "{:?}", calls.calls());
    block_on(annotations.drafts().finish_ink_draft()).unwrap();
    calls.wait_for_commit(&thread);
    let all = calls.calls();
    assert!(all.len() >= 3, "{all:?}");
    assert!(all[..all.len() - 1].iter().all(Vec::is_empty), "{all:?}");
    assert_eq!(all.last(), Some(&vec![PAGE_ONE]), "{all:?}");
    assert_one_commit_after(&all, before_finish);
}

/// The pen's pause commits the drawing on its own (`wait_for_next_stroke`),
/// with no `finish_ink_draft`.
#[test]
fn an_ink_stroke_left_to_pause_reports_its_commit() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    stroke_down(&thread, "ink");
    draw(&thread, "ink", "up", 180.0, 160.0);
    let before_pause = calls.calls().len();
    assert!(calls.calls().iter().all(Vec::is_empty), "{:?}", calls.calls());
    block_on(thread.call(|_| epdf_kernel::rt::advance(60_000.0))).unwrap();
    calls.wait_for_commit(&thread);
    assert_one_commit_after(&calls.calls(), before_pause);
}

/// A commit spans several store changes: the record arrives while the
/// draft is still shown, and the draft clears changes later. The commit is
/// reported once, on the change that ends the draft, and that is the last.
#[test]
fn a_commit_over_several_changes_is_reported_when_the_draft_ends() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    activate(&thread, "square");
    draw(&thread, "square", "down", 100.0, 100.0);
    draw(&thread, "square", "move", 200.0, 180.0);
    let before_up = calls.calls().len();
    draw(&thread, "square", "up", 200.0, 180.0);
    calls.wait_for_commit(&thread);
    let all = calls.calls();
    assert!(all.len() - before_up >= 2, "the commit is one change: {all:?}");
    assert_eq!(all.last(), Some(&vec![PAGE_ONE]), "{all:?}");
    assert_one_commit_after(&all, before_up);
}

#[test]
fn a_cancelled_stroke_commits_nothing() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    stroke_down(&thread, "ink");
    draw(&thread, "ink", "up", 180.0, 160.0);
    let before_cancel = calls.calls().len();
    block_on(annotations.drafts().cancel()).unwrap();
    block_on(thread.call(|_| ())).unwrap();
    let all = calls.calls();
    assert!(all.len() > before_cancel, "the cancel signals: {all:?}");
    assert_eq!(all.last(), Some(&vec![]), "{all:?}");
    assert!(all.iter().all(Vec::is_empty), "{all:?}");
}

/// A cancelled stroke leaves nothing waiting to commit: a record that
/// arrives on the page later (from code, not a drawing) is not a commit.
#[test]
fn a_record_after_a_cancelled_stroke_is_not_a_commit() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    stroke_down(&thread, "ink");
    draw(&thread, "ink", "up", 180.0, 160.0);
    block_on(annotations.drafts().cancel()).unwrap();
    let fields =
        json!({ "subtype": "square", "box": { "x": 0, "y": 0, "width": 10, "height": 10 } });
    block_on(annotations.create(PAGE_ONE, fields.to_string(), None, None, None, token())).unwrap();
    block_on(thread.call(|_| ())).unwrap();
    let all = calls.calls();
    assert!(all.iter().all(Vec::is_empty), "{all:?}");
}

#[test]
fn a_square_drag_reports_its_commit() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    activate(&thread, "square");
    draw(&thread, "square", "down", 100.0, 100.0);
    draw(&thread, "square", "move", 200.0, 180.0);
    let before_up = calls.calls().len();
    draw(&thread, "square", "up", 200.0, 180.0);
    calls.wait_for_commit(&thread);
    assert_one_commit_after(&calls.calls(), before_up);
}

#[test]
fn a_polygon_reports_its_commit_when_finished() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    activate(&thread, "polygon");
    for (x, y) in [(100.0, 100.0), (200.0, 100.0), (150.0, 200.0)] {
        draw(&thread, "polygon", "down", x, y);
        draw(&thread, "polygon", "up", x, y);
    }
    let before_finish = calls.calls().len();
    assert!(
        block_on(annotations.drafts().creation_draft()).unwrap().is_some(),
        "{:?}",
        calls.calls()
    );
    let made = block_on(annotations.drafts().finish_creation_draft(token())).unwrap();
    assert_eq!(made, Some(obj(10)), "the polygon made");
    calls.wait_for_commit(&thread);
    assert_one_commit_after(&calls.calls(), before_finish);
}

#[test]
fn closing_the_document_ends_the_overlay_subscription() {
    let (thread, annotations) = handle_over(vec![]);
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    block_on(thread.call(|k| k.close())).unwrap().unwrap();
    assert_eq!(calls.1.load(Ordering::SeqCst), 1);
}

// ── tool behaviour: ink joining and highlighter straightening ───────────────

fn register_tool(thread: &KernelThread<TestKernel>, definition: Value) {
    block_on(thread.call(move |k| {
        // The remover is dropped: a registration stays until the kernel does.
        let _ = k.capability(&ANNOTATION).unwrap().tools_register(definition).unwrap();
    }))
    .unwrap();
}

fn created_inks(thread: &KernelThread<TestKernel>) -> Vec<Value> {
    sent_ops(thread).into_iter().filter(|op| op["type"] == "annotations.create").collect()
}

/// Two quick strokes, each pointer-down, a move and pointer-up.
fn two_strokes(thread: &KernelThread<TestKernel>, tool: &'static str) {
    activate(thread, tool);
    for (x, y) in [(100.0, 100.0), (100.0, 300.0)] {
        draw(thread, tool, "down", x, y);
        draw(thread, tool, "move", x + 40.0, y + 20.0);
        draw(thread, tool, "move", x + 80.0, y + 60.0);
        draw(thread, tool, "up", x + 80.0, y + 60.0);
    }
}

#[test]
fn ink_strokes_join_into_one_annotation_by_default() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    two_strokes(&thread, "ink");
    block_on(annotations.drafts().finish_ink_draft()).unwrap();
    let ops = created_inks(&thread);
    eprintln!("{ops:#?}");
    assert_eq!(ops.len(), 1, "{ops:?}");
}

#[test]
fn registering_a_zero_join_window_makes_each_stroke_its_own_annotation() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    register_tool(&thread, json!({ "id": "ink", "ink": { "groupStrokesMs": 0 } }));
    two_strokes(&thread, "ink");
    // Committed at stroke end: nothing is left in a draft.
    let ops = created_inks(&thread);
    assert_eq!(ops.len(), 2, "{ops:?}");
    assert!(overlay(&annotations).is_empty());
}

/// One nearly straight stroke, left to right with a small wobble.
fn wobbly_stroke(thread: &KernelThread<TestKernel>, tool: &'static str) -> usize {
    activate(thread, tool);
    draw(thread, tool, "down", 100.0, 100.0);
    for (x, y) in [(140.0, 103.0), (180.0, 99.0), (220.0, 102.0), (260.0, 100.0)] {
        draw(thread, tool, "move", x, y);
    }
    draw(thread, tool, "up", 260.0, 100.0);
    block_on(thread.call(|k| {
        k.capability(&ANNOTATION).unwrap().finish_ink_draft().unwrap();
    }))
    .unwrap();
    let ops = created_inks(thread);
    ops.last().map_or(0, |op| op["data"]["inkList"][0].as_array().map_or(0, Vec::len))
}

#[test]
fn the_highlighter_straightens_a_nearly_straight_stroke_by_default() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    assert_eq!(wobbly_stroke(&thread, "ink-highlight"), 2);
}

#[test]
fn registering_a_null_straighten_leaves_a_highlighter_stroke_as_drawn() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    register_tool(&thread, json!({ "id": "ink-highlight", "ink": { "straighten": null } }));
    assert_eq!(wobbly_stroke(&thread, "ink-highlight"), 5);
}

/// The handle's registration is the one `tools.register` returns: its
/// `unregister` puts the tool back as it was. (`tools()` projects a tool
/// without its `ink` member, as the reference's `projectTool` does, so the
/// effect is read off the strokes.)
#[test]
fn unregistering_restores_the_tool_the_registration_changed() {
    let (thread, annotations) = handle_over(vec![]);
    block_on(annotations.refresh(token())).unwrap();
    let tools = annotations.tools();
    let registration = block_on(
        tools.register(json!({ "id": "ink", "ink": { "groupStrokesMs": 0 } }).to_string()),
    )
    .unwrap();
    two_strokes(&thread, "ink");
    assert_eq!(created_inks(&thread).len(), 2);
    registration.unregister();
    // `unregister` runs on the kernel thread after it returns; a call queues behind it.
    block_on(thread.call(|_| ())).unwrap();
    two_strokes(&thread, "ink");
    block_on(annotations.drafts().finish_ink_draft()).unwrap();
    // The two new strokes joined into one more annotation.
    assert_eq!(created_inks(&thread).len(), 3);
    let refused = block_on(tools.register("not json".into())).err().expect("refused");
    assert_eq!(code(&refused), Some("invalid-input"));
}

/// `tool_json` is the public projection and leaves out `ink`; `ink_settings`
/// reads the resolved tool.
#[test]
fn ink_settings_reads_the_resolved_ink_member() {
    let (_thread, annotations) = handle_over(vec![]);
    let tools = annotations.tools();
    let read = |id: &str| -> Option<Value> {
        block_on(tools.ink_settings(id.into())).unwrap().map(|j| serde_json::from_str(&j).unwrap())
    };
    assert_eq!(read("ink"), Some(json!({ "groupStrokesMs": 800 })));
    assert_eq!(
        read("ink-highlight"),
        Some(json!({
            "groupStrokesMs": 800,
            "straighten": { "deviationThreshold": 0.15, "axisSnapDegrees": 15 }
        }))
    );
    assert_eq!(read("square"), None);
    assert_eq!(read("no-such-tool"), None);
    let registration = block_on(
        tools.register(json!({ "id": "ink-highlight", "ink": { "straighten": null } }).to_string()),
    )
    .unwrap();
    assert_eq!(read("ink-highlight").unwrap()["straighten"], Value::Null);
    registration.unregister();
}

// ── the ink eraser on the overlay ───────────────────────────────────────────

/// `handle_over`, with the annotation plugin built with the ink eraser.
fn handle_with_eraser(
    annotations: Vec<Value>,
) -> (KernelThread<TestKernel>, Arc<AnnotationHandle>) {
    let thread = KernelThread::spawn(move |_| {
        let plugin = epdf_plugin_annotation::annotation_plugin_with(
            None,
            epdf_plugin_annotation::AnnotationPluginOptions { ink_eraser: true },
        );
        TestKernel::open(
            vec![interaction_plugin(InteractionConfig::default()), plugin],
            spec(annotations),
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| AnnotationHandle::new(k.capability(&ANNOTATION).unwrap(), post)),
    )
    .unwrap();
    (thread, handle)
}

/// An ink of width 2 from (100, 300) to (200, 300).
fn line_ink(annot: u32) -> Value {
    let mut ink = square(
        annot,
        json!({
            "subtype": "ink", "rect": { "x": 99, "y": 299, "width": 102, "height": 2 },
            "inkList": [[{ "x": 100, "y": 300 }, { "x": 200, "y": 300 }]], "intent": null
        }),
    );
    let record = ink.as_object_mut().unwrap();
    for key in ["box", "interiorColor", "cloudyIntensity"] {
        record.remove(key);
    }
    ink
}

/// One finger's sample on page 1, sent through the hub as a touch screen sends it.
fn touch(thread: &KernelThread<TestKernel>, phase: epdf_plugin_interaction::Phase, x: f64, y: f64) {
    block_on(thread.call(move |k| {
        use epdf_plugin_interaction::{PageHit, PointerKind, PointerSample};
        let hit = PageHit {
            page: epdf_kernel::geometry::PageRef::new(1),
            point: epdf_geometry::Point { x, y },
            scale: Some(1.0),
            rotation: None,
            zoom: Some(1.0),
        };
        let mut sample = PointerSample::new(phase, epdf_geometry::Point { x, y }, Some(hit));
        sample.pointer_type = Some(PointerKind::Touch);
        k.capability(&epdf_plugin_interaction::INTERACTION).unwrap().dispatch_pointer(&sample);
    }))
    .unwrap();
}

/// The eraser pressed above `line_ink` and moved down across it, not released.
fn erase_across(thread: &KernelThread<TestKernel>) {
    use epdf_plugin_interaction::Phase;
    activate(thread, "ink-eraser");
    touch(thread, Phase::Down, 150.0, 280.0);
    touch(thread, Phase::Move, 150.0, 320.0);
}

#[test]
fn an_erase_in_progress_is_one_draft_item() {
    let (thread, annotations) = handle_with_eraser(vec![line_ink(7)]);
    block_on(annotations.refresh(token())).unwrap();
    erase_across(&thread);
    let items = overlay(&annotations);
    assert_eq!(items.len(), 1, "{items:?}");
    let item = &items[0];
    assert_eq!(item.source, AnnotationOverlaySource::Draft);
    assert!(
        item.nodes.iter().all(|n| matches!(
            n,
            AnnotationSceneNode::Path { .. } | AnnotationSceneNode::Poly { .. }
        )),
        "{:?}",
        item.nodes
    );
    assert_eq!(paint_of(&item.nodes[0]).stroke.as_deref(), Some("#9ca3af"), "{:?}", item.nodes);
}

#[test]
fn releasing_the_eraser_names_its_page() {
    let (thread, annotations) = handle_with_eraser(vec![line_ink(7)]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    erase_across(&thread);
    let before_up = calls.calls().len();
    assert!(calls.calls().iter().all(Vec::is_empty), "{:?}", calls.calls());
    touch(&thread, epdf_plugin_interaction::Phase::Up, 150.0, 320.0);
    calls.wait_for_commit(&thread);
    // The `up` that ends the draft shows the cut and sends it; the engine's answer then replaces
    // the record, which is one more change and no commit. It may or may not be here by now.
    assert_one_commit_after(&calls.calls(), before_up);
}

#[test]
fn a_cancelled_erase_names_no_page() {
    let (thread, annotations) = handle_with_eraser(vec![line_ink(7)]);
    block_on(annotations.refresh(token())).unwrap();
    let (calls, _sub) = overlay_listener(&thread, &annotations);
    erase_across(&thread);
    touch(&thread, epdf_plugin_interaction::Phase::Cancel, 150.0, 320.0);
    block_on(thread.call(|_| ())).unwrap();
    let all = calls.calls();
    assert!(all.len() >= 2, "{all:?}");
    assert_eq!(all.last(), Some(&Vec::new()), "{all:?}");
    assert!(all.iter().all(Vec::is_empty), "{all:?}");
}
