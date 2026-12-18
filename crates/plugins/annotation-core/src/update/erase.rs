//! The ink eraser's gesture. `down` and `move` cut the ink under the
//! eraser's trail and keep the cuts in the draft; nothing is written until
//! `up`, which writes every cut of the gesture from that one message: a
//! patch for an ink with paths left, a delete for one with none.

use std::rc::Rc;

use crate::anchor::{anchor_mode_of, anchored_geom, anchored_stroke_width};
use crate::erase::{erase_path, ink_with_drawn_paths};
use crate::error::CoreResult;
use crate::hit::painted_records;
use crate::js::Record;
use crate::links::link_children_of;
use crate::record::{shape_of, style_of, with_shape};
use crate::shapes::points::drawn_strokes_of;
use crate::types::{
    Draft, Effect, EraseCut, EraseDraft, Id, Model, ModelAnnotation, Phase, Point, PointerInput,
    Shape,
};
use crate::update::changes::{commit_view_gesture, geom_equal, without_records};
use crate::update::page_bound::view_of;

/// An `erasePointer` message's members.
pub struct ErasePointer<'a> {
    pub phase: Phase,
    pub preset: &'a str,
    pub width: f64,
    pub targets: &'a [Id],
    pub deletable: &'a [Id],
    pub input: &'a PointerInput,
}

/// `erasePointer`: start, grow or write an erase gesture.
pub fn erase_pointer(model: &Model, message: ErasePointer<'_>) -> CoreResult<(Model, Vec<Effect>)> {
    let point = message.input.point;
    match message.phase {
        Phase::Down => {
            let page = message.input.page();
            let painted = painted_records(model, &page);
            let targets: Vec<Id> = message
                .targets
                .iter()
                .filter(|id| painted.iter().any(|(p, r, _)| p == id && r.subtype() == "ink"))
                .cloned()
                .collect();
            let draft = EraseDraft {
                preset: message.preset.to_string(),
                page,
                width: message.width,
                trail: Rc::new(vec![point]),
                targets,
                deletable: message.deletable.to_vec(),
                cuts: Record::new(),
                view: view_of(message.input),
                order: Default::default(),
            };
            let draft = cut(model, draft, point, point);
            Ok((Model { draft: Some(Rc::new(Draft::Erase(draft))), ..model.clone() }, Vec::new()))
        }
        Phase::Move => {
            let Some(d) = erasing(model, message.input) else {
                return Ok((model.clone(), Vec::new()));
            };
            let draft = swept_to(model, d, point);
            Ok((Model { draft: Some(Rc::new(Draft::Erase(draft))), ..model.clone() }, Vec::new()))
        }
        Phase::Up => {
            let Some(d) = erasing(model, message.input) else {
                return Ok((model.clone(), Vec::new()));
            };
            let draft = swept_to(model, d, point);
            write_cuts(&Model { draft: None, ..model.clone() }, &draft)
        }
    }
}

/// The erase draft a `move` or `up` on its page continues.
fn erasing<'a>(model: &'a Model, input: &PointerInput) -> Option<&'a EraseDraft> {
    let Some(Draft::Erase(d)) = model.draft() else { return None };
    let elsewhere = input.page.as_ref().is_some_and(|p| p.object_number != d.page.object_number);
    (!elsewhere).then_some(d)
}

/// The draft with its trail grown to `point` and the segment to it cut.
fn swept_to(model: &Model, d: &EraseDraft, point: Point) -> EraseDraft {
    let last = d.trail.last().copied().unwrap_or(point);
    if last == point {
        return d.clone();
    }
    let mut trail = (*d.trail).clone();
    trail.push(point);
    cut(model, EraseDraft { trail: Rc::new(trail), ..d.clone() }, last, point)
}

/// The draft with the segment `from`-`to` cut out of every target.
fn cut(model: &Model, mut d: EraseDraft, from: Point, to: Point) -> EraseDraft {
    // Each new segment is tested against every point of every target, so a
    // page of thousands of ink points pays that per pointer sample; a box
    // per path kept in the draft would skip the paths far from the eraser.
    for id in &d.targets {
        let Some(record) = model.record(id) else { continue };
        let mode = anchor_mode_of(record);
        let stroke = anchored_stroke_width(
            style_of(&record.annotation).stroke_width,
            mode.as_ref(),
            d.view.as_ref(),
        );
        let reach = d.width / 2.0 + stroke / 2.0;
        let (base, paths) = match d.cuts.get(id) {
            Some(cut) => (cut.base.clone(), cut.paths.clone()),
            None => {
                let base = shape_of(&record.annotation);
                let anchored = anchored_geom(&base, mode.as_ref(), d.view.as_ref());
                (base, drawn_strokes_of(&anchored).into_iter().map(Rc::new).collect())
            }
        };
        let mut changed = false;
        let mut left: Vec<Rc<Vec<Point>>> = Vec::with_capacity(paths.len());
        for path in paths {
            match erase_path(&path, from, to, reach) {
                None => left.push(path),
                Some(pieces) => {
                    changed = true;
                    left.extend(pieces.into_iter().map(Rc::new));
                }
            }
        }
        // An ink the session may not delete keeps what it had before the cut that would empty it.
        if !changed || (left.is_empty() && !d.deletable.contains(id)) {
            continue;
        }
        d.cuts.insert(id.clone(), EraseCut { base, paths: left, order: Default::default() });
    }
    d
}

/// The cuts written: each ink cut is patched, or deleted with its link
/// children when no path is left. An ink whose shape changed since its cut
/// began is left out.
fn write_cuts(model: &Model, d: &EraseDraft) -> CoreResult<(Model, Vec<Effect>)> {
    let mut written: Vec<(Id, ModelAnnotation)> = Vec::new();
    let mut gone: Vec<Id> = Vec::new();
    for id in model.order.iter() {
        let Some(cut) = d.cuts.get(id) else { continue };
        let Some(record) = model.record(id) else { continue };
        if !geom_equal(&shape_of(&record.annotation), &cut.base) {
            continue;
        }
        if cut.paths.is_empty() {
            gone.push(id.clone());
            gone.extend(link_children_of(model, id).into_iter().map(|r| r.id.clone()));
            continue;
        }
        let drawn: Vec<Vec<Point>> = cut.paths.iter().map(|p| (**p).clone()).collect();
        let shape = commit_view_gesture(record, d.view.as_ref(), |anchored| match anchored {
            Shape::Ink(ink) => Shape::Ink(ink_with_drawn_paths(ink, drawn)),
            other => other.clone(),
        });
        if let Some(next) = with_shape(record, &shape)? {
            written.push((id.clone(), next));
        }
    }
    let effects: Vec<Effect> =
        gone.iter().filter(|id| model.record(id).is_some()).map(|id| Effect::delete(id)).collect();
    let mut next = model.clone();
    if !written.is_empty() {
        let mut by_id = (*model.by_id).clone();
        for (id, record) in written {
            by_id.insert(id, Rc::new(record));
        }
        next = Model { by_id: Rc::new(by_id), ..next };
    }
    if !gone.is_empty() {
        next = without_records(&next, &gone);
    }
    Ok((next, effects))
}
