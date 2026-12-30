//! `host-contract.ts` and `priorities.ts`: the host lens's extension seams
//! and constants. The host capability itself is
//! [`crate::AnnotationCapability`], the same object as the public one.

use std::rc::Rc;

use epdf_annotation_core::types::{Authority, Effect, Model, Painter, RecordAccent};
use epdf_annotation_core::view::LentPaint;
use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use serde_json::Value;

use crate::js::Object;
use crate::services::lending::LentRecords;

/// The interaction-hub priorities of the annotation plugin's handlers.
pub const ANNOTATION_EDIT_PRIORITY: f64 = 100.0;
pub const ANNOTATION_PLACE_PRIORITY: f64 = 95.0;
pub const ANNOTATION_DRAW_PRIORITY: f64 = 55.0;
/// The ink eraser's: the draw handler's, since no tool enables both.
pub const ANNOTATION_ERASE_PRIORITY: f64 = 55.0;
pub const ANNOTATION_MARQUEE_PRIORITY: f64 = 50.0;

/// `previewBucket(devicePixelWidth, maxWidth)`: powers of two from 128 px
/// up to `max_width`.
pub fn preview_bucket(device_pixel_width: f64, max_width: f64) -> f64 {
    let px = epdf_geometry::js::max(128.0, device_pixel_width.ceil());
    epdf_geometry::js::min(max_width, 2f64.powf(px.log2().ceil()))
}

/// `AnnotationLender`: a sibling plugin that lends this plugin records it
/// owns (the form plugin's widgets), so they are selected, moved, resized,
/// restyled and deleted with the annotation tools. Records, refs, ops and
/// pictures are the engine's JSON.
pub trait AnnotationLender {
    /// Who owns the records (`'form'`).
    fn owner(&self) -> String;
    /// Its records as confirmed and as they show; `None` while it lends none.
    fn records(&self) -> Option<LentRecords>;
    /// The ops that write a message's effects on its records.
    fn ops_of(&self, effects: &[Effect], model: &Model, before: &Model) -> Vec<Value>;
    /// What undoing these ops looks like.
    fn undo_of(&self, ops: &[Value]) -> Vec<Value>;
    /// The ops that move these records of one page to `position`.
    fn reorder_ops(&self, page: &Value, refs: &[Value], position: &Value) -> Vec<Value>;
    /// `copyOps(refs, placement)`: the ops that copy these records, as the
    /// lender copies its own (a form's widgets: a radio button's copy joins
    /// its group, any other widget's is a new field), each moved by `offset`,
    /// on `page` when one is named; and the copies' refs, in the order of the
    /// records given. A record it leaves out has no copy. Resolves once the
    /// object numbers the ops take are there.
    fn copy_ops(
        &self,
        refs: &[Value],
        page: Option<Value>,
        offset: Option<Value>,
    ) -> Promise<(Vec<Value>, Vec<Value>)>;
    /// Whether this session may change and delete the record.
    fn authority(&self, record: &Object) -> Authority;
    /// `getAuthority(record).copy`: whether this session may copy the record.
    fn may_copy(&self, record: &Object) -> bool;
    /// What its records' pictures on a page depend on.
    fn picture_epoch(&self, page: &Value) -> String;
    /// A record's confirmed picture version.
    fn picture_version(&self, reference: &Value) -> f64;
    /// The record's look isn't its confirmed look yet.
    fn pending(&self, reference: &Value) -> bool;
    /// `paintOf(record)`: what the lender paints over a record, all of it at
    /// once ([`LentPaint`]): how it draws the record live (`painter`: the
    /// record upright in a box, its own or where a gesture has it, in page
    /// space), the color it shows in beside its own look (`accent`: a form
    /// field's tint), what it shows while it holds nothing (`placeholder`:
    /// what an empty form field is for), and its edge when it has no border of
    /// its own and no accent (`outline`). Read again whenever
    /// [`records`](Self::records) hands out a new object: the accent, the
    /// placeholder and the outline are compared by what they say, the
    /// `painter` as the function it is, so hand out the same one while it
    /// draws the record the same.
    ///
    /// The TypeScript member is optional; a lender without it says its
    /// drawing and its accent through [`painter`](Self::painter) and
    /// [`accent_of`](Self::accent_of), which is what this default asks.
    fn paint_of(&self, record: &Rc<Object>) -> LentPaint {
        LentPaint {
            painter: self.painter(record),
            accent: self.accent_of(record),
            ..LentPaint::default()
        }
    }
    /// `toolPaintOf(toolId, page)`: the same for the record one of the
    /// lender's tools would place on `page`: its live drawing (from the tool's
    /// live defaults), accent, outline and placeholder. The tool's ghost and
    /// the drag that places one paint it, so a placed record and its tool's
    /// ghost can't look two ways. `None` for a tool the lender doesn't place
    /// (and for a lender without the member). What the lender throws, the
    /// page's items throw.
    fn tool_paint_of(&self, _tool_id: &str, _page: &Value) -> Result<Option<LentPaint>, Error> {
        Ok(None)
    }
    /// How the lender draws the record live, for a lender without
    /// [`paint_of`](Self::paint_of), which says it as its `painter`: one that
    /// has `paint_of` is not asked for this.
    fn painter(&self, _record: &Rc<Object>) -> Painter {
        Painter(None)
    }
    /// `accentOf(record)`: the color a record shows in beside its own look,
    /// and how strong, for a lender without [`paint_of`](Self::paint_of),
    /// which says it as its `accent`. Read again whenever
    /// [`records`](Self::records) hands out new lists.
    fn accent_of(&self, _record: &Object) -> Option<RecordAccent> {
        None
    }
    /// Its records' pictures on a page, at rest, in every state.
    fn render_appearances(
        &self,
        page: &Value,
        scale: f64,
        signal: Option<AbortSignal>,
    ) -> Promise<Vec<Value>>;
}

/// The lender's drawing members, as the view reads them.
pub struct LenderDrawing<'a>(pub &'a dyn AnnotationLender);

impl crate::read::view::LentDrawing for LenderDrawing<'_> {
    fn picture_version(&self, reference: &Value) -> f64 {
        self.0.picture_version(reference)
    }
    fn authority(&self, record: &Object) -> Authority {
        self.0.authority(record)
    }
    fn paint_of(&self, record: &Rc<Object>) -> LentPaint {
        self.0.paint_of(record)
    }
    fn pending(&self, reference: &Value) -> bool {
        self.0.pending(reference)
    }
}

/// `Behavior`: a sibling plugin (forms, links) or an interactive renderer
/// marks some annotations as interactive; while engaged they are not
/// geometry-editable.
pub trait Behavior {
    fn id(&self) -> String;
    /// Whether this behavior is about the annotation at all.
    fn matches(&self, annotation: &Object) -> bool;
    /// Whether it owns the annotation now.
    fn engaged(&self, annotation: &Object) -> bool;
}

/// `FilePickerProvider`: one document's own way to get the file of a
/// click-then-pick tool, in place of the viewer's `pick_file`. Given a
/// click's request, the file to place, or `None` to cancel. The request and
/// the file are JSON (`FilePromptRequest`, `AttachmentFileSource`); bytes the
/// host keeps (`{"$host": n}`) go back to it once the plugin has read or
/// dropped them. The TypeScript deprecates it for `pickFile`, and removes it
/// in 4.0.
pub type FilePickerProvider = Rc<dyn Fn(Value) -> Promise<Option<Value>>>;

/// `StampPreviewProvider`: the stamp at a device pixel width, or none
/// (`ArmedStampPreview` as JSON: `{ bytes, mimeType? }`).
pub type StampPreviewProvider = Rc<dyn Fn(f64) -> Promise<Option<Value>>>;
