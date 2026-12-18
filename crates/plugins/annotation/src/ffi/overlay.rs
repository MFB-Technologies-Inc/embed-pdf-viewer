//! What a native reader draws over the page bitmap while an annotation is
//! being made: the draw lists of the page items whose source is `draft` or
//! `ghost` (`listPageItems` filtered, then `scene(item)`), typed.
//!
//! `baked` and `vector` items are left out: they are in the bitmap already,
//! or will be after the next render, so drawing them here would draw them
//! twice.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::Arc;

use epdf_annotation_core::object::Json;
use epdf_annotation_core::scene::scene;
use epdf_annotation_core::types::{
    Draft, Id, LentScene, Model, ModelAnnotation, Paint, RenderItem, SceneNode, ShapeScene, ViewEnv,
};
use epdf_ffi::{PageRef, Point, Rect, Subscription, ViewerError};
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::store::Unsubscribe;
use serde_json::Value;

use super::{AnnotationDraftsHandle, open, page_json};
use crate::controller::Core;
use crate::model::{ForeignPlacement, GhostPointer};

/// How the page is shown: what `listPageItems` lays its items out for.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct AnnotationViewEnv {
    /// The scale from page points to view points.
    pub zoom: f64,
    /// The page's turn in the view, in degrees clockwise.
    pub rotation: f64,
}

/// Why an overlay item is drawn over the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum AnnotationOverlaySource {
    /// Something being made: a stroke being drawn, a markup preview.
    Draft,
    /// A preview of what a tool would place, drawn see-through.
    Ghost,
}

/// One annotation in progress, as a list of nodes to draw.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AnnotationOverlayItem {
    /// The item's id in the page's items. Stable while the gesture lasts.
    pub id: String,
    /// Whether it's a draft or a ghost.
    pub source: AnnotationOverlaySource,
    /// The box the item draws in, in unrotated page points.
    pub frame: Rect,
    /// The frame's turn, in degrees clockwise. Draw the nodes turned by this much about the
    /// frame's centre.
    pub frame_rotation: f64,
    /// The opacity the whole item draws at, on top of each node's own: the ghost opacity for a
    /// ghost, `1.0` for a draft.
    pub opacity: f64,
    /// What to draw, in order, in unrotated page points.
    pub nodes: Vec<AnnotationSceneNode>,
}

/// How a node paints (`paintAttributes`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AnnotationScenePaint {
    /// The fill colour, such as `#ef4444`. Absent means no fill.
    pub fill: Option<String>,
    /// The stroke colour. Absent means no stroke.
    pub stroke: Option<String>,
    /// The stroke width, in page points (in view points for a hairline).
    pub width: Option<f64>,
    /// The node's opacity, `0` to `1`.
    pub opacity: f64,
    /// The stroke's dash lengths, in page points. Empty means solid.
    pub dash: Vec<f64>,
    /// The blend mode, such as `multiply`, as CSS names it. Absent means normal.
    pub blend: Option<String>,
    /// The stroke's line cap (`butt`, `round`, `square`). Absent means butt.
    pub line_cap: Option<String>,
    /// The stroke's line join (`miter`, `round`, `bevel`). Absent means miter, with a miter
    /// limit of 10.
    pub join: Option<String>,
    /// Fill by the even-odd rule. False means nonzero.
    pub even_odd: bool,
    /// Draw a 1-point stroke in view space, whatever the zoom.
    pub hairline: bool,
}

/// One piece of a path, in page points.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum AnnotationPathSegment {
    /// Start a new subpath at `to`.
    MoveTo { to: Point },
    /// A straight line to `to`.
    LineTo { to: Point },
    /// A quadratic curve to `to`.
    QuadTo { control: Point, to: Point },
    /// A cubic curve to `to`.
    CubicTo { control1: Point, control2: Point, to: Point },
    /// Close the subpath with a line back to its start.
    Close,
}

/// One thing to draw. `clip`, when present, clips the node to that box.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum AnnotationSceneNode {
    // Not `Rect`: the C# bindings nest each variant in the enum's record, so a variant named
    // after a field's type shadows that type and the bindings don't compile.
    /// A box.
    Rectangle { rect: Rect, paint: AnnotationScenePaint, clip: Option<Rect> },
    /// The ellipse inside a box.
    Ellipse { rect: Rect, paint: AnnotationScenePaint, clip: Option<Rect> },
    /// A line from `a` to `b`.
    Line { a: Point, b: Point, paint: AnnotationScenePaint, clip: Option<Rect> },
    /// Points joined by lines, and back to the first when `closed`.
    Poly { points: Vec<Point>, closed: bool, paint: AnnotationScenePaint, clip: Option<Rect> },
    /// A path.
    Path { segments: Vec<AnnotationPathSegment>, paint: AnnotationScenePaint, clip: Option<Rect> },
    /// Text with its baseline start at `at`, turned by `rotation` degrees clockwise about `at`.
    Text {
        at: Point,
        text: String,
        font_size: f64,
        font_family: Option<String>,
        rotation: f64,
        paint: AnnotationScenePaint,
        clip: Option<Rect>,
    },
}

#[uniffi::export]
impl AnnotationDraftsHandle {
    /// What to draw over `page`'s bitmap for the annotations being made on it, laid out for
    /// `view`: a stroke being drawn, a markup or placement preview. Empty when nothing is in
    /// progress. Read it again whenever the annotations change.
    pub async fn overlay_items(
        &self,
        page: PageRef,
        view: AnnotationViewEnv,
    ) -> Result<Vec<AnnotationOverlayItem>, ViewerError> {
        self.cap
            .call(move |c| {
                let view = ViewEnv::new(view.zoom, view.rotation);
                let (items, scenes) =
                    open(c)?.page_items_with_scenes(&page_json(page), Some(view))?;
                let mut out = Vec::new();
                // Perf: each pointer sample changes the draft, and the draft
                // is part of the page's slice (`read/view.rs`, `page_model`),
                // so the slice is new and `page_items_with_scenes` misses its
                // cache. Each call then lays out and serialises every
                // committed record on the drawing page, not only the draft,
                // and this loop reads every draft and ghost item back from
                // JSON and builds its scene again (an ink draft re-fits its
                // finished strokes' curves). A host that reads this on every
                // pointer move pays all of that per sample. It bites on an
                // annotation-heavy page, where the committed records are the
                // dominant cost, and grows with the strokes a grouped pen
                // draft holds. Laying out only the draft and ghost items for
                // this export, or keying the committed items' cache on the
                // records without the draft, would make a sample cost the
                // draft alone.
                for (index, value) in items.as_array().into_iter().flatten().enumerate() {
                    let source = match value.get("source").and_then(Value::as_str) {
                        Some("draft") => AnnotationOverlaySource::Draft,
                        Some("ghost") => AnnotationOverlaySource::Ghost,
                        _ => continue,
                    };
                    out.push(overlay_item(value, scenes.get(index).cloned(), source)?);
                }
                Ok(out)
            })
            .await
    }

    /// Call `listener` after every change that can move what `overlay_items` gives, with the
    /// pages whose drawing just became an annotation, and `on_end` once when the document closes.
    /// Keep the returned subscription as long as you want the calls.
    pub fn subscribe_overlay(
        &self,
        listener: Arc<dyn AnnotationOverlayListener>,
    ) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |c| {
            let ending = listener.clone();
            let core = c.weak();
            let select = move || Ok(core.upgrade().map(|core| OverlayKey::of(&core)));
            let armed = RefCell::new(Armed::of(&c.model()));
            let cx = c.cx.clone();
            slot.fill_until_end(
                c.lifetime(),
                move || {
                    // Perf: this fires on every model change, a committed
                    // annotation on another page included, and the hosts
                    // read `overlay_items` again for every page they show.
                    // Naming the pages whose items moved (their page-model
                    // `Rc`s, compared here) would let them read one.
                    let watched = cx.watch(
                        select,
                        move |next, previous| {
                            let committed = match (next, previous) {
                                (Some(next), Some(previous)) => {
                                    committed(&armed, &next.model, &previous.model)
                                }
                                _ => Vec::new(),
                            };
                            listener.on_changed(committed);
                            Ok(())
                        },
                        |a, b| match (a, b) {
                            (Some(a), Some(b)) => a.same(b),
                            (None, None) => true,
                            _ => false,
                        },
                    );
                    watched.unwrap_or_else(|_| Unsubscribe::noop())
                },
                move || ending.on_end(),
            );
        });
        subscription
    }
}

/// Told when the overlay may have changed. Called on the kernel thread: hand the work to your
/// own queue and return.
#[uniffi::export(with_foreign)]
pub trait AnnotationOverlayListener: Send + Sync {
    /// Something `overlay_items` keys on moved: read the pages you show again. `committed` lists
    /// the pages where a drawing became an annotation, or an erase changed the ink it crossed, in
    /// this change. Keep showing the drawing, or the eraser's trail, there until the page's bitmap
    /// shows the change. A cancelled drawing or erase commits nothing.
    fn on_changed(&self, committed: Vec<PageRef>);
    /// The document closed. No more calls follow.
    fn on_end(&self);
}

/// What `page_items_with_scenes` keys a page's items on (`ItemsKey`), for
/// every page at once: the whole model, the tool's ghost and a sibling's
/// placement preview.
#[derive(Clone)]
struct OverlayKey {
    model: Rc<Model>,
    ghost_at: Option<Rc<GhostPointer>>,
    placing: Option<Rc<ForeignPlacement>>,
}

impl OverlayKey {
    fn of(core: &Core) -> Self {
        let state = core.state();
        OverlayKey {
            model: core.model(),
            ghost_at: state.ghost_at.clone(),
            placing: state.placing.clone(),
        }
    }

    fn same(&self, other: &Self) -> bool {
        fn opt<T>(a: &Option<Rc<T>>, b: &Option<Rc<T>>) -> bool {
            match (a, b) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
        }
        Rc::ptr_eq(&self.model, &other.model)
            && opt(&self.ghost_at, &other.ghost_at)
            && opt(&self.placing, &other.placing)
    }
}

/// The create or erase draft in progress: its page, and the records that
/// page held when the gesture started. The record a create adds is the one
/// not among their ids; an erase writes a record that is gone, or is no
/// longer the same record, by the time it ends.
struct Armed {
    page: f64,
    before: HashSet<Id>,
    erasing: Option<Vec<Rc<ModelAnnotation>>>,
}

impl Armed {
    fn of(model: &Model) -> Option<Self> {
        let (page, erase) = armed_page(model)?;
        Some(Armed::on(model, page, erase))
    }

    fn on(model: &Model, page: f64, erase: bool) -> Self {
        if erase {
            let held = records_on(model, page).cloned().collect();
            return Armed { page, before: HashSet::new(), erasing: Some(held) };
        }
        Armed { page, before: ids_on(model, page), erasing: None }
    }

    /// Whether the gesture changed the page's records by `next`.
    fn wrote(&self, next: &Model) -> bool {
        match &self.erasing {
            Some(held) => {
                held.iter().any(|r| next.by_id.get(&r.id).is_none_or(|now| !Rc::ptr_eq(now, r)))
            }
            None => ids_on(next, self.page).iter().any(|id| !self.before.contains(id)),
        }
    }
}

/// The page of the model's create draft (`Draft::is_create`) or erase
/// draft, if it has one, and whether it is an erase.
fn armed_page(model: &Model) -> Option<(f64, bool)> {
    let draft = model.draft().filter(|d| d.is_create() || matches!(d, Draft::Erase(_)))?;
    Some((draft.page()?.object_number, matches!(draft, Draft::Erase(_))))
}

// Perf: scans every record in the document (`model.by_id`), not only the
// page's, at each create or erase draft's start and again at its end. It bites on a
// document with many thousands of annotations, where starting or lifting a
// stroke pays a full scan on the change path. Reading the page's records
// from a per-page index, or from the page's slice, would make it cost the
// page's records only.
fn ids_on(model: &Model, page: f64) -> HashSet<Id> {
    records_on(model, page).map(|r| r.id.clone()).collect()
}

fn records_on(model: &Model, page: f64) -> impl Iterator<Item = &Rc<ModelAnnotation>> {
    model.by_id.values().filter(move |r| r.page_number() == Some(page))
}

/// The pages whose create or erase draft ended in the change from
/// `previous` to `next` while the page holds a record it didn't when the
/// drawing started, or the erase changed one of its records. A commit
/// stages its records before it clears the draft, so by the change that
/// ends the draft they are there, whether they arrived in that change or an
/// earlier one. A cancel ends the draft with no record changed.
fn committed(armed: &RefCell<Option<Armed>>, next: &Model, previous: &Model) -> Vec<PageRef> {
    let (was, now) = (armed_page(previous), armed_page(next));
    let mut out = Vec::new();
    if let Some(gesture) = was
        && now != Some(gesture)
    {
        let ended = armed.borrow_mut().take().filter(|a| a.page == gesture.0);
        if ended.is_some_and(|a| a.wrote(next)) {
            out.push(PageRef { page_object_number: gesture.0 as u32 });
        }
    }
    if let Some((page, erase)) = now
        && was != now
    {
        *armed.borrow_mut() = Some(Armed::on(next, page, erase));
    }
    out
}

fn overlay_item(
    value: &Value,
    lent: Option<LentScene>,
    source: AnnotationOverlaySource,
) -> Result<AnnotationOverlayItem, epdf_kernel::Error> {
    let mut item = RenderItem::read(value).map_err(|e| {
        plugin_error(
            code::OPERATION_FAILED,
            "annotation",
            format!("a page item does not read back: {}", e.0),
            None,
            None,
        )
    })?;
    // The JSON prints a lent scene as `{"$function": true}` and reads it back
    // as none: the painter itself is the one at the same index.
    if let Some(lent) = lent.filter(|l| l.0.is_some()) {
        item.lent_scene = lent;
    }
    let (frame, frame_rotation) = match &item.frame {
        Some(f) => (f.box_.into(), f.rotation),
        None => (item.box_.into(), 0.0),
    };
    let opacity = match source {
        AnnotationOverlaySource::Ghost => item.ghost_opacity.unwrap_or(0.5),
        AnnotationOverlaySource::Draft => 1.0,
    };
    Ok(AnnotationOverlayItem {
        id: item.id.clone(),
        source,
        frame,
        frame_rotation,
        opacity,
        nodes: scene(&item).iter().filter_map(node_out).collect(),
    })
}

fn paint_out(paint: &Paint) -> AnnotationScenePaint {
    let colour = |v: &Option<Value>| v.as_ref().and_then(Value::as_str).map(str::to_owned);
    AnnotationScenePaint {
        fill: colour(&paint.fill),
        stroke: colour(&paint.stroke),
        width: paint.width,
        opacity: paint.opacity.as_ref().and_then(Value::as_f64).unwrap_or(1.0),
        dash: paint.dash.clone().unwrap_or_default(),
        blend: paint.blend.clone(),
        line_cap: paint.line_cap.clone(),
        join: paint.join.clone(),
        even_odd: paint.fill_rule.as_deref() == Some("evenodd"),
        hairline: paint.hairline.unwrap_or(false),
    }
}

/// A core node as the exported one. `None` for glyphs (only lent painters
/// make them, and a draft or ghost has none), for a node missing the
/// geometry its kind needs, and for a path that won't parse.
fn node_out(node: &SceneNode) -> Option<AnnotationSceneNode> {
    let shape = |s: &ShapeScene| (paint_out(&s.paint), s.clip.map(Rect::from));
    Some(match node {
        SceneNode::Rect(s) => {
            let (paint, clip) = shape(s);
            AnnotationSceneNode::Rectangle { rect: s.rect?.into(), paint, clip }
        }
        SceneNode::Ellipse(s) => {
            let (paint, clip) = shape(s);
            AnnotationSceneNode::Ellipse { rect: s.rect?.into(), paint, clip }
        }
        SceneNode::Line(s) => {
            let (paint, clip) = shape(s);
            AnnotationSceneNode::Line { a: s.a?.into(), b: s.b?.into(), paint, clip }
        }
        SceneNode::Poly(s) => {
            let (paint, clip) = shape(s);
            AnnotationSceneNode::Poly {
                points: s.points.as_ref()?.iter().map(|p| Point::from(*p)).collect(),
                closed: s.closed.unwrap_or(false),
                paint,
                clip,
            }
        }
        SceneNode::Path(s) => {
            let (paint, clip) = shape(s);
            AnnotationSceneNode::Path { segments: path_segments(s.d.as_deref()?)?, paint, clip }
        }
        SceneNode::Text(t) => AnnotationSceneNode::Text {
            at: t.at.into(),
            text: t.text.clone(),
            font_size: t.font_size,
            font_family: t.font_family.clone(),
            rotation: t.rotation.unwrap_or(0.0),
            paint: paint_out(&t.paint),
            clip: t.clip.map(Rect::from),
        },
        SceneNode::TextRun(t) => AnnotationSceneNode::Text {
            at: t.at.into(),
            text: t.text.clone(),
            font_size: t.font_size,
            font_family: Some(t.font_family.clone()),
            rotation: t.rotation.unwrap_or(0.0),
            paint: paint_out(&t.paint),
            clip: t.clip.map(Rect::from),
        },
        SceneNode::Glyphs(_) => return None,
    })
}

enum Token {
    Command(char),
    Number(f64),
}

/// SVG path data as tokens: command letters and numbers, split by spaces,
/// commas, a sign that starts a new number, or a letter.
fn tokens(d: &str) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut number = String::new();
    let flush = |number: &mut String, out: &mut Vec<Token>| -> Option<()> {
        if !number.is_empty() {
            out.push(Token::Number(number.parse().ok()?));
            number.clear();
        }
        Some(())
    };
    for ch in d.chars() {
        match ch {
            '0'..='9' | '.' => number.push(ch),
            'e' | 'E' if !number.is_empty() => number.push(ch),
            '+' | '-' => {
                if !number.ends_with(['e', 'E']) {
                    flush(&mut number, &mut out)?;
                }
                number.push(ch);
            }
            c if c.is_whitespace() || c == ',' => flush(&mut number, &mut out)?,
            c if c.is_ascii_alphabetic() => {
                flush(&mut number, &mut out)?;
                out.push(Token::Command(c));
            }
            _ => return None,
        }
    }
    flush(&mut number, &mut out)?;
    Some(out)
}

/// `d` as segments: the absolute `M`, `L`, `Q`, `C` and `Z` the core's
/// emitters write, and `T` (the squiggly underline) as the quadratic it
/// stands for. `None` for any other command, so the node is dropped rather
/// than drawn wrong.
pub(crate) fn path_segments(d: &str) -> Option<Vec<AnnotationPathSegment>> {
    let tokens = tokens(d)?;
    let mut segments = Vec::new();
    let mut i = 0;
    let mut current = Point { x: 0.0, y: 0.0 };
    let mut start = current;
    // The last quadratic's control point, while the segment before is one.
    let mut last_control: Option<Point> = None;
    let point = |i: &mut usize| -> Option<Point> {
        match (tokens.get(*i), tokens.get(*i + 1)) {
            (Some(Token::Number(x)), Some(Token::Number(y))) => {
                *i += 2;
                Some(Point { x: *x, y: *y })
            }
            _ => None,
        }
    };
    let mut command = None;
    while i < tokens.len() {
        // A number where a command letter goes repeats the last command
        // (`M` repeats as `L`).
        let letter = match tokens[i] {
            Token::Command(c) => {
                i += 1;
                c
            }
            Token::Number(_) => match command? {
                'M' => 'L',
                'Z' => return None,
                c => c,
            },
        };
        command = Some(letter);
        let segment = match letter {
            'M' => {
                let to = point(&mut i)?;
                start = to;
                AnnotationPathSegment::MoveTo { to }
            }
            'L' => AnnotationPathSegment::LineTo { to: point(&mut i)? },
            'Q' => {
                let control = point(&mut i)?;
                AnnotationPathSegment::QuadTo { control, to: point(&mut i)? }
            }
            'T' => {
                let control = match last_control {
                    Some(c) => Point { x: 2.0 * current.x - c.x, y: 2.0 * current.y - c.y },
                    None => current,
                };
                AnnotationPathSegment::QuadTo { control, to: point(&mut i)? }
            }
            'C' => {
                let control1 = point(&mut i)?;
                let control2 = point(&mut i)?;
                AnnotationPathSegment::CubicTo { control1, control2, to: point(&mut i)? }
            }
            'Z' => AnnotationPathSegment::Close,
            _ => return None,
        };
        (current, last_control) = match segment {
            AnnotationPathSegment::MoveTo { to }
            | AnnotationPathSegment::LineTo { to }
            | AnnotationPathSegment::CubicTo { to, .. } => (to, None),
            AnnotationPathSegment::QuadTo { control, to } => (to, Some(control)),
            AnnotationPathSegment::Close => (start, None),
        };
        segments.push(segment);
    }
    Some(segments)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn path_segments_reads_each_command_and_refuses_others() {
        assert_eq!(
            path_segments("M 1 2 L 3 4 Q 5 6 7 8 C 1 2 3 4 5 6 Z"),
            Some(vec![
                AnnotationPathSegment::MoveTo { to: p(1.0, 2.0) },
                AnnotationPathSegment::LineTo { to: p(3.0, 4.0) },
                AnnotationPathSegment::QuadTo { control: p(5.0, 6.0), to: p(7.0, 8.0) },
                AnnotationPathSegment::CubicTo {
                    control1: p(1.0, 2.0),
                    control2: p(3.0, 4.0),
                    to: p(5.0, 6.0)
                },
                AnnotationPathSegment::Close,
            ])
        );
        assert_eq!(path_segments("M 1 2 A 1 1 0 0 1 3 4"), None);
        assert_eq!(
            path_segments("M 1,2 L3 4"),
            Some(vec![
                AnnotationPathSegment::MoveTo { to: p(1.0, 2.0) },
                AnnotationPathSegment::LineTo { to: p(3.0, 4.0) },
            ])
        );
    }

    /// The squiggly underline's `T` is the quadratic it stands for: its
    /// control is the last one reflected through the current point.
    #[test]
    fn path_segments_reads_a_smooth_quadratic_as_a_quadratic() {
        assert_eq!(
            path_segments("M 0 0 Q 1 -1 2 0 T 4 0 T 6 0"),
            Some(vec![
                AnnotationPathSegment::MoveTo { to: p(0.0, 0.0) },
                AnnotationPathSegment::QuadTo { control: p(1.0, -1.0), to: p(2.0, 0.0) },
                AnnotationPathSegment::QuadTo { control: p(3.0, 1.0), to: p(4.0, 0.0) },
                AnnotationPathSegment::QuadTo { control: p(5.0, -1.0), to: p(6.0, 0.0) },
            ])
        );
        assert_eq!(path_segments("m 1 2"), None);
        assert_eq!(path_segments("M 1"), None);
    }
}
