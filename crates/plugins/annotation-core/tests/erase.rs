//! The ink eraser's gesture: `erasePointer` cuts the ink it crosses while
//! it moves, writes nothing until it is released, and then writes every cut
//! of the gesture from one message. Records are made the way the plugin
//! makes them: by `update` messages over a session holding object numbers.

use std::rc::Rc;

use epdf_annotation_core::json::Object;
use epdf_annotation_core::record::{shape_of, with_shape};
use epdf_annotation_core::update::initial_model;
use epdf_annotation_core::*;
use serde_json::{Value, json};

fn message(value: Value) -> Message {
    Message::read(&value).expect("a message")
}

fn page_ref(page: u32) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": page })
}

fn input_on(page: u32, x: f64, y: f64) -> Value {
    json!({ "page": page_ref(page), "point": { "x": x, "y": y }, "shift": false })
}

/// The model after a result, as the plugin lays a change set on its records
/// (`test/support.ts`'s `apply`); an empty change keeps them, as the
/// plugin's `model_after` does.
fn apply(model: &Model, result: &UpdateResult) -> Model {
    if result.change.is_empty() {
        return Model::of(result.session.clone(), model.by_id.clone(), model.order.clone());
    }
    let mut by_id = (*model.by_id).clone();
    for id in &result.change.drop {
        by_id.shift_remove(id);
    }
    let added: Vec<Id> = result
        .change
        .put
        .iter()
        .map(|r| r.id.clone())
        .filter(|id| !model.by_id.contains_key(id))
        .collect();
    for record in &result.change.put {
        by_id.insert(record.id.clone(), record.clone());
    }
    let mut order: Vec<Id> =
        model.order.iter().filter(|id| by_id.contains_key(*id)).cloned().collect();
    order.extend(added);
    Model::of(result.session.clone(), Rc::new(by_id), Rc::new(order))
}

fn step(model: &Model, msg: &Message) -> (Model, UpdateResult) {
    let result = update(model, msg).expect("an update");
    (apply(model, &result), result)
}

fn run(model: &Model, msgs: &[Message]) -> Model {
    msgs.iter().fold(model.clone(), |m, msg| step(&m, msg).0)
}

fn session() -> Model {
    let m =
        Model { object_numbers: Rc::new((100..110).map(f64::from).collect()), ..initial_model() };
    run(
        &m,
        &[
            message(
                json!({ "type": "setDefaults", "preset": "ink", "patch": { "strokeWidth": 2 } }),
            ),
            message(json!({
                "type": "setDefaults", "preset": "ink-highlight", "patch": { "strokeWidth": 14 }
            })),
        ],
    )
}

/// An ink of `strokes` drawn with `preset` on `page`; its id is the last in the order.
fn draw_ink(model: &Model, preset: &str, page: u32, strokes: &[&[(f64, f64)]]) -> (Model, Id) {
    let intent = (preset == "ink-highlight").then_some(preset);
    let pen = |phase: &str, (x, y): (f64, f64)| {
        message(json!({
            "type": "createPointer", "phase": phase, "subtype": "ink", "preset": preset,
            "intent": intent, "in": input_on(page, x, y), "deferInkCommit": true
        }))
    };
    let mut msgs = Vec::new();
    for stroke in strokes {
        msgs.push(pen("down", stroke[0]));
        for point in &stroke[1..] {
            msgs.push(pen("move", *point));
        }
        msgs.push(pen("up", *stroke.last().unwrap()));
    }
    msgs.push(message(json!({ "type": "finishInkDraft" })));
    let m = run(model, &msgs);
    let id = m.order.last().unwrap().clone();
    (m, id)
}

fn eraser_on(
    page: u32,
    phase: &str,
    x: f64,
    y: f64,
    targets: &[&Id],
    deletable: &[&Id],
) -> Message {
    message(json!({
        "type": "erasePointer", "phase": phase, "preset": "ink-eraser", "width": 16,
        "targets": targets, "deletable": deletable, "in": input_on(page, x, y)
    }))
}

/// The eraser on page 1, every target deletable.
fn eraser(phase: &str, x: f64, y: f64, targets: &[&Id]) -> Message {
    eraser_on(1, phase, x, y, targets, targets)
}

fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn assert_paths(actual: &[Vec<Point>], expected: &[Vec<Point>]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert_eq!(a.len(), e.len(), "{actual:?} vs {expected:?}");
        for (a, e) in a.iter().zip(e) {
            assert!(
                (a.x - e.x).abs() < 1e-9 && (a.y - e.y).abs() < 1e-9,
                "{actual:?} vs {expected:?}"
            );
        }
    }
}

fn erase_draft(model: &Model) -> &EraseDraft {
    match model.draft() {
        Some(Draft::Erase(d)) => d,
        other => panic!("an erase draft, not {other:?}"),
    }
}

fn cut_paths(model: &Model, id: &str) -> Option<Vec<Vec<Point>>> {
    let cut = erase_draft(model).cuts.get(id)?;
    Some(cut.paths.iter().map(|p| (**p).clone()).collect())
}

fn ink_list_of(patch: &Object) -> Vec<Vec<Point>> {
    serde_json::from_value(patch.get("inkList").expect("an inkList").clone()).expect("points")
}

fn line_ink() -> (Model, Id) {
    draw_ink(&session(), "ink", 1, &[&[(0.0, 0.0), (100.0, 0.0)]])
}

/// The eraser down at (50, -20), moved to (50, 20): across `line_ink` at x 50.
fn crossing(targets: &[&Id]) -> Vec<Message> {
    vec![eraser("down", 50.0, -20.0, targets), eraser("move", 50.0, 20.0, targets)]
}

#[test]
fn an_eraser_down_on_an_ink_holds_its_cut_and_writes_nothing() {
    let (m, id) = line_ink();
    let (next, result) = step(&m, &eraser("down", 50.0, 0.0, &[&id]));
    assert!(result.effects.is_empty() && result.change.is_empty());
    let draft = erase_draft(&next);
    assert_eq!(*draft.trail, vec![p(50.0, 0.0)]);
    assert_paths(
        &cut_paths(&next, &id).expect("a cut"),
        &[vec![p(0.0, 0.0), p(41.0, 0.0)], vec![p(59.0, 0.0), p(100.0, 0.0)]],
    );
}

#[test]
fn releasing_the_eraser_writes_the_split_path_as_one_patch() {
    let (m, id) = line_ink();
    let moved = run(&m, &crossing(&[&id]));
    let (after, result) = step(&moved, &eraser("up", 50.0, 20.0, &[&id]));
    assert_eq!(result.effects.len(), 1, "{:?}", result.effects);
    let Effect::Patch(patch) = &result.effects[0] else { panic!("a patch") };
    assert_eq!(patch.id, id);
    assert_paths(
        &ink_list_of(&patch.patch),
        &[vec![p(0.0, 0.0), p(41.0, 0.0)], vec![p(59.0, 0.0), p(100.0, 0.0)]],
    );
    assert!(after.draft.is_none());
}

#[test]
fn erasing_every_path_deletes_the_annotation() {
    let (m, id) = draw_ink(
        &session(),
        "ink",
        1,
        &[&[(45.0, 0.0), (55.0, 0.0)], &[(45.0, 10.0), (55.0, 10.0)]],
    );
    let moved = run(&m, &crossing(&[&id]));
    let (after, result) = step(&moved, &eraser("up", 50.0, 20.0, &[&id]));
    assert_eq!(result.effects.len(), 1, "{:?}", result.effects);
    assert!(matches!(&result.effects[0], Effect::Delete(d) if d.id == id));
    assert!(after.record(&id).is_none());
}

#[test]
fn one_gesture_over_two_inks_returns_both_changes() {
    let (m, split) = line_ink();
    let (m, emptied) = draw_ink(&m, "ink", 1, &[&[(48.0, 10.0), (52.0, 10.0)]]);
    let targets = [&split, &emptied];
    let moved = run(&m, &crossing(&targets));
    let (_, result) = step(&moved, &eraser("up", 50.0, 20.0, &targets));
    let patches = result.effects.iter().filter(|e| matches!(e, Effect::Patch(p) if p.id == split));
    let deletes =
        result.effects.iter().filter(|e| matches!(e, Effect::Delete(d) if d.id == emptied));
    assert_eq!((patches.count(), deletes.count(), result.effects.len()), (1, 1, 2));
}

#[test]
fn a_highlighter_is_cut_at_its_own_half_width() {
    let (m, id) = draw_ink(&session(), "ink-highlight", 1, &[&[(0.0, 0.0), (100.0, 0.0)]]);
    let moved = run(&m, &crossing(&[&id]));
    let (_, result) = step(&moved, &eraser("up", 50.0, 20.0, &[&id]));
    let Some(Effect::Patch(patch)) = result.effects.first() else { panic!("a patch") };
    assert_paths(
        &ink_list_of(&patch.patch),
        &[vec![p(0.0, 0.0), p(35.0, 0.0)], vec![p(65.0, 0.0), p(100.0, 0.0)]],
    );
}

#[test]
fn only_ink_in_the_targets_is_erased() {
    let m = session();
    let shape = |subtype: &str, from: (f64, f64), to: (f64, f64)| {
        [("down", from), ("move", to), ("up", to)].map(|(phase, (x, y))| {
            message(json!({
                "type": "createPointer", "phase": phase, "subtype": subtype,
                "in": input_on(1, x, y)
            }))
        })
    };
    let m = run(&m, &shape("square", (40.0, -10.0), (60.0, 10.0)));
    let square = m.order.last().unwrap().clone();
    let m = run(&m, &shape("line", (0.0, 0.0), (100.0, 0.0)));
    let line = m.order.last().unwrap().clone();
    let (m, ink) = draw_ink(&m, "ink", 1, &[&[(0.0, 5.0), (100.0, 5.0)]]);
    let _ = ink;
    let targets = [&square, &line];
    let moved = run(&m, &crossing(&targets));
    let result = update(&moved, &eraser("up", 50.0, 20.0, &targets)).expect("an update");
    assert!(result.effects.is_empty() && result.change.is_empty(), "{:?}", result.effects);
}

#[test]
fn an_ink_that_may_not_be_deleted_keeps_its_last_path() {
    let (m, id) = draw_ink(&session(), "ink", 1, &[&[(45.0, 0.0), (55.0, 0.0)]]);
    let moved = run(
        &m,
        &[
            eraser_on(1, "down", 50.0, -20.0, &[&id], &[]),
            eraser_on(1, "move", 50.0, 20.0, &[&id], &[]),
        ],
    );
    assert!(cut_paths(&moved, &id).is_none(), "no cut shows for it");
    let result = update(&moved, &eraser_on(1, "up", 50.0, 20.0, &[&id], &[])).expect("an update");
    assert!(result.effects.is_empty(), "{:?}", result.effects);
}

#[test]
fn an_ink_changed_mid_gesture_is_left_out() {
    let (m, id) = line_ink();
    let moved = run(&m, &crossing(&[&id]));
    let record = moved.record(&id).unwrap();
    let Shape::Ink(mut ink) = shape_of(&record.annotation) else { panic!("an ink") };
    for path in &mut ink.ink_list {
        for point in path {
            point.y += 5.0;
        }
    }
    let changed = with_shape(record, &Shape::Ink(ink)).unwrap().expect("a changed record");
    let mut by_id = (*moved.by_id).clone();
    by_id.insert(id.clone(), Rc::new(changed));
    let remote = Model::of(moved.session(), Rc::new(by_id), moved.order.clone());
    let result = update(&remote, &eraser("up", 50.0, 20.0, &[&id])).expect("an update");
    assert!(result.effects.is_empty(), "{:?}", result.effects);
}

#[test]
fn a_forgotten_ink_ends_the_gesture() {
    let (m, id) = line_ink();
    let moved = run(&m, &crossing(&[&id]));
    let (gone, _) = step(&moved, &message(json!({ "type": "forget", "ids": [id] })));
    assert!(gone.draft.is_none());
    let result = update(&gone, &eraser("up", 50.0, 20.0, &[&id])).expect("an update");
    assert!(result.effects.is_empty() && result.change.is_empty());
}

#[test]
fn cancel_drops_the_cut() {
    let (m, id) = line_ink();
    let moved = run(&m, &crossing(&[&id]));
    let (after, result) = step(&moved, &message(json!({ "type": "cancel" })));
    assert!(after.draft.is_none());
    assert!(result.effects.is_empty() && result.change.is_empty());
}

#[test]
fn an_ink_on_another_page_is_untouched() {
    let (m, id) = draw_ink(&session(), "ink", 2, &[&[(0.0, 0.0), (100.0, 0.0)]]);
    let moved = run(&m, &crossing(&[&id]));
    assert!(cut_paths(&moved, &id).is_none());
    let result = update(&moved, &eraser("up", 50.0, 20.0, &[&id])).expect("an update");
    assert!(result.effects.is_empty());
}

// ── what the page draws while the eraser is down ────────────────────────────

fn page_one() -> PageRef {
    PageRef::new(1.0)
}

fn ink_paths(geometry: &Shape) -> Vec<Vec<Point>> {
    match geometry {
        Shape::Ink(ink) => ink.ink_list.clone(),
        other => panic!("an ink geometry, not {other:?}"),
    }
}

#[test]
fn the_erase_draft_draws_the_cut_live() {
    let (m, id) = line_ink();
    let moved = run(&m, &crossing(&[&id]));
    let items = view::page_items(&moved, &page_one(), None);
    let item = items.iter().find(|i| i.id == id).expect("the ink's item");
    assert_eq!(item.source, ItemSource::Vector);
    assert_paths(
        &ink_paths(&item.geometry),
        &[vec![p(0.0, 0.0), p(41.0, 0.0)], vec![p(59.0, 0.0), p(100.0, 0.0)]],
    );
}

#[test]
fn an_emptied_ink_draws_nothing_while_the_eraser_is_down() {
    let (m, id) = draw_ink(&session(), "ink", 1, &[&[(45.0, 0.0), (55.0, 0.0)]]);
    let moved = run(&m, &crossing(&[&id]));
    let items = view::page_items(&moved, &page_one(), None);
    assert!(items.iter().all(|i| i.id != id), "{items:?}");
}

#[test]
fn the_trail_is_a_draft_item_in_the_tool_look() {
    let (m, id) = line_ink();
    let m = run(
        &m,
        &[message(json!({
            "type": "setDefaults", "preset": "ink-eraser",
            "patch": { "strokeWidth": 16, "color": "#9ca3af", "opacity": 0.5 }
        }))],
    );
    let moved = run(&m, &crossing(&[&id]));
    let items = view::page_items(&moved, &page_one(), None);
    let drafts: Vec<&RenderItem> = items.iter().filter(|i| i.id == view::DRAFT_ID).collect();
    assert_eq!(drafts.len(), 1, "{items:?}");
    let trail = drafts[0];
    assert_eq!(trail.source, ItemSource::Draft);
    assert_eq!(trail.style.stroke_width, 16.0);
    assert_eq!(trail.style.color, Some(json!("#9ca3af")));
    let Shape::Ink(ink) = &trail.geometry else { panic!("an ink geometry") };
    assert_eq!(ink.ink_list, vec![vec![p(50.0, -20.0), p(50.0, 20.0)]]);
    assert_eq!(ink.drawing, Some(true));
}

#[test]
fn after_release_nothing_is_vector_or_draft() {
    let (m, id) = line_ink();
    let before = view::page_items(&m, &page_one(), None);
    let source = before.iter().find(|i| i.id == id).expect("the ink's item").source;
    let moved = run(&m, &crossing(&[&id]));
    let after = run(&moved, &[eraser("up", 50.0, 20.0, &[&id])]);
    let items = view::page_items(&after, &page_one(), None);
    assert!(items.iter().all(|i| i.source != ItemSource::Draft), "{items:?}");
    assert_eq!(items.iter().find(|i| i.id == id).expect("the ink's item").source, source);
}
