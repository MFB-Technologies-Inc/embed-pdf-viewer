//! The `ink-eraser` tool, driven through the interaction hub as a touch
//! screen drives it: a plugin built with the eraser lists the tool, one
//! gesture writes every cut it made in one engine call, and an ink the
//! session may not change, or that another tool has engaged, is left alone.

use std::rc::Rc;

use epdf_annotation_core::update::defaults_for;
use epdf_geometry::Point;
use epdf_kernel::geometry::PageRef;
use epdf_kernel::kernel::OpenSource;
use epdf_kernel::{Kernel, KernelOptions, OpenOptions, rt};
use epdf_plugin_annotation::{
    ANNOTATION, AnnotationCapability, AnnotationPluginOptions, annotation_plugin,
    annotation_plugin_with,
};
use epdf_plugin_interaction::{
    INTERACTION, InteractionCapability, InteractionConfig, PageHit, Phase, PointerKind,
    PointerSample, ToolTouch, interaction_plugin,
};
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use serde_json::{Value, json};

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 1 })
}

fn page_row() -> Value {
    json!({
        "index": 0, "ref": page(), "label": null,
        "size": { "width": 600, "height": 800 }, "rotation": 0, "userUnit": 1, "tabOrder": null,
        "pdfCropBox": { "left": 0, "bottom": 0, "right": 600, "top": 800 },
        "boxes": {
            "media": { "x": 0, "y": 0, "width": 600, "height": 800 },
            "crop": { "x": 0, "y": 0, "width": 600, "height": 800 },
            "bleed": { "x": 0, "y": 0, "width": 600, "height": 800 },
            "trim": { "x": 0, "y": 0, "width": 600, "height": 800 },
            "art": { "x": 0, "y": 0, "width": 600, "height": 800 }
        }
    })
}

fn ink_ref(object_number: u32) -> Value {
    json!({ "kind": "objectNumber", "page": page(), "objectNumber": object_number })
}

/// A confirmed ink of width 2 with these paths, as the engine reads it, with `extra` over it.
fn ink(object_number: u32, paths: &[&[(f64, f64)]], extra: Value) -> Value {
    let points: Vec<(f64, f64)> = paths.iter().flat_map(|p| p.iter().copied()).collect();
    let x0 = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min) - 1.0;
    let y0 = points.iter().map(|p| p.1).fold(f64::INFINITY, f64::min) - 1.0;
    let x1 = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max) + 1.0;
    let y1 = points.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max) + 1.0;
    let ink_list: Vec<Value> = paths
        .iter()
        .map(|path| Value::Array(path.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect()))
        .collect();
    let mut record = json!({
        "subtype": "ink", "ref": ink_ref(object_number), "page": page(),
        "hasAppearance": true, "appearanceState": null, "nm": null,
        "rect": { "x": x0, "y": y0, "width": x1 - x0, "height": y1 - y0 },
        "contents": null, "subject": null, "blendMode": "normal",
        "invisible": false, "hidden": false, "print": true, "noZoom": false, "noRotate": false,
        "noView": false, "readOnly": false, "locked": false, "toggleNoView": false,
        "lockedContents": false, "reply": null, "popup": null, "groupId": null, "author": null,
        "createdAt": null, "modifiedAt": null, "userId": null, "createdBy": null,
        "modifiedBy": null, "importedBy": null, "actions": null, "color": "#ef4444", "opacity": 1,
        "strokeWidth": 2, "borderStyle": "solid", "dashArray": null,
        "inkList": ink_list, "intent": null, "rotation": null
    });
    if let (Some(record), Some(extra)) = (record.as_object_mut(), extra.as_object()) {
        for (k, v) in extra {
            record.insert(k.clone(), v.clone());
        }
    }
    record
}

/// The ink this file's gestures cross in the middle: from (100, 300) to (200, 300).
fn long_ink(object_number: u32) -> Value {
    ink(object_number, &[&[(100.0, 300.0), (200.0, 300.0)]], json!({}))
}

/// An ink wholly under the gesture: from (145, 310) to (155, 310).
fn short_ink(object_number: u32, extra: Value) -> Value {
    ink(object_number, &[&[(145.0, 310.0), (155.0, 310.0)]], extra)
}

/// A kernel with the interaction hub and the annotation plugin over the
/// conformance fake engine, the document's annotations `listed` and the
/// session's permissions `allows`.
fn kernel_with(
    listed: Vec<Value>,
    allows: Value,
    annotation: epdf_kernel::AnyPlugin,
) -> (Kernel, Rc<FakeEngine>) {
    kernel_answering(listed, allows, annotation, Vec::new())
}

/// [`kernel_with`], with `responses` tried before the list.
fn kernel_answering(
    listed: Vec<Value>,
    allows: Value,
    annotation: epdf_kernel::AnyPlugin,
    responses: Vec<Value>,
) -> (Kernel, Rc<FakeEngine>) {
    rt::reset();
    let mut responses = responses;
    responses.push(json!({ "path": "annotations.list", "value": { "annotations": listed } }));
    let fake = FakeEngine::new(json!({
        "documents": { "a": {
            "pages": [page_row()],
            "security": { "allows": allows },
            "objectNumbers": [10001, 10002, 10003],
            "responses": responses
        } }
    }));
    let kernel = Kernel::new(
        Rc::new(AsEngine(fake.clone())),
        vec![interaction_plugin(InteractionConfig::default()), annotation],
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
    let _ = kernel.documents().open(
        OpenSource::Input(json!({ "kind": "bytes", "id": "a", "bytes": { "$bytes": "" } })),
        OpenOptions::default(),
    );
    rt::run_until_stalled();
    (kernel, fake)
}

fn with_eraser(config: Option<Value>) -> epdf_kernel::AnyPlugin {
    annotation_plugin_with(config, AnnotationPluginOptions { ink_eraser: true })
}

/// A kernel whose annotation plugin has the eraser, every permission granted.
fn kernel(listed: Vec<Value>) -> (Kernel, Rc<FakeEngine>) {
    kernel_with(listed, json!("*"), with_eraser(None))
}

fn annotation(kernel: &Kernel) -> AnnotationCapability {
    kernel.capability(&ANNOTATION, Some("a")).expect("the annotation capability")
}

fn interaction(kernel: &Kernel) -> InteractionCapability {
    kernel.capability(&INTERACTION, Some("a")).expect("the interaction capability")
}

/// One finger's sample on page 1 at 100% zoom.
fn touch(hub: &InteractionCapability, phase: Phase, x: f64, y: f64) {
    let hit = PageHit {
        page: PageRef::new(1),
        point: Point { x, y },
        scale: Some(1.0),
        rotation: None,
        zoom: Some(1.0),
    };
    let mut sample = PointerSample::new(phase, Point { x, y }, Some(hit));
    sample.pointer_type = Some(PointerKind::Touch);
    hub.dispatch_pointer(&sample);
}

/// The eraser pressed at (150, 280), moved down across `long_ink` and
/// `short_ink` to (150, 320), and not yet released.
fn sweep(hub: &InteractionCapability) {
    touch(hub, Phase::Down, 150.0, 280.0);
    touch(hub, Phase::Move, 150.0, 300.0);
    touch(hub, Phase::Move, 150.0, 320.0);
}

fn erase(hub: &InteractionCapability) {
    sweep(hub);
    touch(hub, Phase::Up, 150.0, 320.0);
    rt::run_until_stalled();
}

fn applied_since(fake: &FakeEngine, from: usize) -> Vec<Value> {
    fake.log_since(from).into_iter().filter(|call| call["path"] == "apply").collect()
}

#[test]
fn the_eraser_is_a_tool_only_when_the_plugin_is_built_with_it() {
    let (plain, _) = kernel_with(Vec::new(), json!("*"), annotation_plugin(None));
    assert!(interaction(&plain).get_tool("ink-eraser").is_none());
    assert!(annotation(&plain).list_resolved_tools().iter().all(|t| t.id != "ink-eraser"));

    let (k, _) = kernel(Vec::new());
    let tool = interaction(&k).get_tool("ink-eraser").expect("the eraser on the hub");
    assert_eq!(tool.enables, vec!["annotation-erase".to_string()]);
    assert_eq!(tool.touch, Some(ToolTouch::Draw));
    let ids: Vec<String> =
        annotation(&k).list_resolved_tools().iter().map(|t| t.id.clone()).collect();
    assert_eq!(ids.iter().position(|id| id == "ink-eraser"), Some(24), "{ids:?}");
    assert_eq!(ids.len(), 25);
}

#[test]
fn an_apps_tools_entry_changes_the_eraser() {
    let config = json!({ "tools": [{ "id": "ink-eraser", "defaults": { "strokeWidth": 30 } }] });
    let (k, _) = kernel_with(Vec::new(), json!("*"), with_eraser(Some(config)));
    let defaults = defaults_for(&annotation(&k).model(), "ink-eraser");
    assert_eq!(defaults.get("strokeWidth"), Some(&json!(30)));
}

#[test]
fn one_erase_over_two_inks_is_one_write() {
    let (k, fake) = kernel(vec![long_ink(7), short_ink(8, json!({}))]);
    let hub = interaction(&k);
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    erase(&hub);
    let applied = applied_since(&fake, before);
    assert_eq!(applied.len(), 1, "{applied:?}");
    let ops = applied[0]["args"][0]["ops"].as_array().cloned().unwrap_or_default();
    let types: Vec<&str> = ops.iter().filter_map(|op| op["type"].as_str()).collect();
    assert_eq!(types.iter().filter(|t| **t == "annotations.update").count(), 1, "{ops:?}");
    assert_eq!(types.iter().filter(|t| **t == "annotations.delete").count(), 1, "{ops:?}");
    let update = ops.iter().find(|op| op["type"] == "annotations.update").unwrap();
    assert_eq!(update["ref"], ink_ref(7));
    assert_eq!(update["patch"]["inkList"].as_array().map(Vec::len), Some(2), "{update}");
    let delete = ops.iter().find(|op| op["type"] == "annotations.delete").unwrap();
    assert_eq!(delete["ref"], ink_ref(8), "{delete}");
}

#[test]
fn moving_the_eraser_writes_nothing() {
    let (k, fake) = kernel(vec![long_ink(7)]);
    let hub = interaction(&k);
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    sweep(&hub);
    rt::run_until_stalled();
    assert!(applied_since(&fake, before).is_empty());
}

#[test]
fn a_locked_ink_is_not_erased() {
    let (k, fake) = kernel(vec![short_ink(8, json!({ "locked": true }))]);
    let hub = interaction(&k);
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    erase(&hub);
    assert!(applied_since(&fake, before).is_empty());
}

struct Engaged;

impl epdf_plugin_annotation::host_contract::Behavior for Engaged {
    fn id(&self) -> String {
        "engaged".into()
    }
    fn matches(&self, annotation: &epdf_plugin_annotation::js::Object) -> bool {
        annotation.get("subtype") == Some(&json!("ink"))
    }
    fn engaged(&self, _: &epdf_plugin_annotation::js::Object) -> bool {
        true
    }
}

#[test]
fn an_engaged_ink_is_not_erased() {
    let (k, fake) = kernel(vec![short_ink(8, json!({}))]);
    let hub = interaction(&k);
    let _off = annotation(&k).register_behavior(Rc::new(Engaged));
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    erase(&hub);
    assert!(applied_since(&fake, before).is_empty());
}

#[test]
fn an_ink_that_may_not_be_deleted_keeps_its_last_path() {
    // A locked reply goes with the ink when it is deleted, and blocks that.
    let reply = json!({
        "subtype": "text", "ref": ink_ref(9), "page": page(),
        "rect": { "x": 400, "y": 400, "width": 20, "height": 20 },
        "locked": true, "reply": { "to": ink_ref(8), "type": "reply" }
    });
    let (k, fake) = kernel(vec![short_ink(8, json!({})), reply]);
    assert!(!annotation(&k).can_delete(&ink_ref(8)), "the reply blocks the delete");
    assert!(annotation(&k).can_update(&ink_ref(8)));
    let hub = interaction(&k);
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    erase(&hub);
    assert!(applied_since(&fake, before).is_empty());
}

#[test]
fn a_session_that_may_not_modify_cannot_use_the_eraser() {
    let allows = json!(["doc.annotate.read", "doc.annotate.create"]);
    let (k, fake) = kernel_with(vec![long_ink(7)], allows, with_eraser(None));
    let hub = interaction(&k);
    assert!(!hub.can_use_tool("ink-eraser"));
    assert!(hub.can_use_tool("ink"), "drawing needs only the right to create");
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    erase(&hub);
    assert!(applied_since(&fake, before).is_empty());
    assert!(annotation(&k).model().draft().is_none());
}

#[test]
fn an_ink_deleted_mid_gesture_ends_it() {
    let (k, fake) = kernel(vec![long_ink(7)]);
    let hub = interaction(&k);
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    sweep(&hub);
    let deleted = json!({
        "type": "annotations.deleted", "page": page(), "deleted": [ink_ref(7)],
        "origin": { "kind": "remote", "sessionId": "s2",
            "subject": "u-9", "at": "1970-01-01T00:00:00.000Z", "serverSequence": null },
        "meta": { "affectedPages": [page()], "cacheDelta": null, "changed": [],
            "opId": "remote-delete", "undoable": true }
    });
    fake.emit("a", &deleted).expect("the event");
    assert!(annotation(&k).model().draft().is_none(), "the gesture went with its ink");
    touch(&hub, Phase::Up, 150.0, 320.0);
    rt::run_until_stalled();
    assert!(applied_since(&fake, before).is_empty());
}

#[test]
fn a_waiting_pen_drawing_is_kept_and_can_be_erased() {
    // The engine holds its answer to the create, so the new ink stays in the session.
    let responses = vec![json!({ "path": "apply", "times": 1, "defer": "pen" })];
    let (k, fake) = kernel_answering(Vec::new(), json!("*"), with_eraser(None), responses);
    let hub = interaction(&k);
    hub.activate_tool("ink").unwrap();
    let before = fake.log_len();
    touch(&hub, Phase::Down, 100.0, 300.0);
    touch(&hub, Phase::Move, 150.0, 300.0);
    touch(&hub, Phase::Move, 200.0, 300.0);
    touch(&hub, Phase::Up, 200.0, 300.0);
    rt::run_until_stalled();
    assert!(applied_since(&fake, before).is_empty(), "the pen waits for its next stroke");
    hub.activate_tool("ink-eraser").unwrap();
    rt::run_until_stalled();
    erase(&hub);
    let applied = applied_since(&fake, before);
    assert_eq!(applied.len(), 2, "{applied:?}");
    assert_eq!(applied[0]["args"][0]["ops"][0]["type"], "annotations.create");
    let update = &applied[1]["args"][0]["ops"][0];
    assert_eq!(update["type"], "annotations.update", "{update}");
    assert_eq!(update["patch"]["inkList"].as_array().map(Vec::len), Some(2), "{update}");
}

#[test]
fn changing_tools_mid_gesture_writes_nothing() {
    let (k, fake) = kernel(vec![long_ink(7)]);
    let hub = interaction(&k);
    hub.activate_tool("ink-eraser").unwrap();
    let before = fake.log_len();
    sweep(&hub);
    hub.activate_tool("ink").unwrap();
    assert!(annotation(&k).model().draft().is_none());
    touch(&hub, Phase::Up, 150.0, 320.0);
    rt::run_until_stalled();
    assert!(applied_since(&fake, before).is_empty());
}
