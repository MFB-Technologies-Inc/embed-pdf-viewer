//! `tools/armed-mark.ts`: the armed mark over a field.
//!
//! The annotation plugin places an armed stamp on click (`annotation-place`,
//! priority 95) and selects an existing annotation under the pointer before
//! that (`annotation-edit`, 100; a widget is an annotation). This handler
//! sits above both, enabled for the armed stamp's tool only, and captures
//! exactly when the armed asset is a person's mark (a library of kind
//! `signatures`) and the pointer is over a signature field or an image
//! field's box (`imageBox`): then the destination decides, and the mark goes
//! into the field (`placeMark`: by mode in a signature field, as its picture
//! in an image field) instead of onto the page, and the tool goes back to
//! the one from before the arm (`disarm`). A field that takes no mark from
//! this user consumes the click, nothing happens and the mark stays armed: a
//! signed signature field, and a signature field or an image field whose box
//! is `disabled`. Everywhere else it declines and the click stays a stamp
//! placement, as in Preview.
//!
//! Its hover shows what that click does. Over a field the mark goes into,
//! the armed mark's preview sits in the field's box as the fill will draw it
//! (`markPlaceIn`), through the annotation plugin's `hoverGhostIn`, and names
//! the box it sits in (`into`); over a field that takes no mark, there is
//! none, and the cursor says no (`not-allowed`, a claim above the annotation
//! layer's); anywhere else the preview follows the pointer.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::js::to_value;
use epdf_plugin_annotation::{ANNOTATION_EDIT_PRIORITY, ARMED_STAMP_TOOL_ID, AnnotationCapability};
use epdf_plugin_form::FormCapability;
use epdf_plugin_form::model::WidgetHit;
use epdf_plugin_interaction::{InteractionCapability, InteractionHandler, PointerSample, Tool};
use epdf_plugin_stamp::StampCapability;
use serde_json::{Value, json};

use crate::contract::{Mark, OperationOptions, PlaceTarget, SIGNATURES_LIBRARY_KIND};
use crate::controller::SignatureCapability;
use crate::js::truthy;
use crate::tools::mark_place::mark_place_in;

/// `CURSOR_TOKEN`, `CURSOR_PRIORITY`: the cursor claim over a field that
/// takes no mark, above the annotation layer's (20).
const CURSOR_TOKEN: &str = "signature:armed-mark";
const CURSOR_PRIORITY: f64 = 30.0;

/// `createArmedMarkHandler(documentId, signature, form, stamp, annotation,
/// interaction)`.
pub struct ArmedMarkHandler {
    document_id: String,
    signature: SignatureCapability,
    form: FormCapability,
    stamp: StampCapability,
    annotation: Option<AnnotationCapability>,
    interaction: Option<InteractionCapability>,
    /// The place the preview is shown in now: the same object while it stays
    /// the same box.
    shown: RefCell<Option<Rc<Value>>>,
}

/// The person's armed mark and the field box under the pointer it goes into.
struct Over {
    page: Value,
    hit: WidgetHit,
    asset_id: String,
}

/// `annotationKey(ref)` of a ghost place's `into`, or `None`.
fn into_key(place: &Value) -> Option<String> {
    place.get("into").filter(|i| truthy(i)).map(|into| {
        let page = into.get("page").and_then(|p| p.get("objectNumber")).cloned();
        format!("{:?}:{:?}:{:?}", into.get("kind"), page, into.get("objectNumber"))
    })
}

/// `samePlace(left, right)`: the same box on the same page, turned the same,
/// in the same field box.
fn same_place(left: &Value, right: &Value) -> bool {
    let page = |p: &Value| p.get("page").and_then(|page| page.get("objectNumber")).cloned();
    let member = |p: &Value, key: &str| p.get("box").and_then(|b| b.get(key)).cloned();
    page(left) == page(right)
        && left.get("rot") == right.get("rot")
        && into_key(left) == into_key(right)
        && ["x", "y", "width", "height"].iter().all(|key| member(left, key) == member(right, key))
}

impl ArmedMarkHandler {
    pub fn new(
        document_id: String,
        signature: SignatureCapability,
        form: FormCapability,
        stamp: StampCapability,
        annotation: Option<AnnotationCapability>,
        interaction: Option<InteractionCapability>,
    ) -> Self {
        ArmedMarkHandler {
            document_id,
            signature,
            form,
            stamp,
            annotation,
            interaction,
            shown: RefCell::new(None),
        }
    }

    /// `itemOf(page, hit)`: the box under the pointer, as the form lists it
    /// for this user.
    fn item_of(&self, page: &Value, hit: &WidgetHit) -> Option<Value> {
        self.form
            .list_widgets(page)
            .iter()
            .find(|item| {
                item.get("annotObjectNumber").and_then(Value::as_f64)
                    == Some(hit.annot_object_number)
            })
            .cloned()
    }

    /// `takesNoMark(page, hit)`: its field is a signed signature field, or
    /// its fill control is `disabled`.
    fn takes_no_mark(&self, page: &Value, hit: &WidgetHit) -> bool {
        let field = &hit.field;
        let signature_taken = field.get("kind").and_then(Value::as_str) == Some("signature") && {
            let field_ref = field.get("ref").cloned().unwrap_or_else(epdf_kernel::undefined);
            let signed = self
                .signature
                .get_signature(&field_ref)
                .is_some_and(|s| s.get("signed").is_some_and(truthy));
            let value_kind =
                field.get("valueEntry").and_then(|v| v.get("kind")).and_then(Value::as_str);
            signed || value_kind != Some("none")
        };
        signature_taken
            || self.item_of(page, hit).map_or(true, |item| item.get("disabled").is_some_and(truthy))
    }

    /// `markFieldAt(sample)`: the person's armed mark and the field box under
    /// the pointer it goes into: a signature field's or an image field's.
    fn mark_field_at(&self, sample: &PointerSample) -> Option<Over> {
        let page = sample.page.as_ref()?;
        let armed = self.stamp.get_armed_asset(Some(&self.document_id))?;
        if self.stamp.get_library(&armed.library_id).map(|library| library.kind).as_deref()
            != Some(SIGNATURES_LIBRARY_KIND)
        {
            return None;
        }
        let page_ref = to_value(&page.page);
        let hit = self.form.get_widget_at(&page_ref, page.point.x, page.point.y)?;
        let signature = hit.field.get("kind").and_then(Value::as_str) == Some("signature");
        (signature || hit.image_box).then_some(Over { page: page_ref, hit, asset_id: armed.id })
    }

    /// `preview(place, refuse)`: show the preview in `place`, or give it back
    /// to the pointer (`None`); refuse with the cursor.
    fn preview(&self, place: Option<Value>, refuse: bool) {
        let shown = {
            let mut shown = self.shown.borrow_mut();
            let same = match (&place, shown.as_ref()) {
                (Some(place), Some(held)) => same_place(place, held),
                _ => false,
            };
            if !same {
                *shown = place.map(Rc::new);
            }
            shown.clone()
        };
        if let Some(annotation) = &self.annotation {
            annotation.hover_ghost_in(shown);
        }
        if let Some(interaction) = &self.interaction {
            interaction.claim_cursor(
                CURSOR_TOKEN,
                if refuse { Some("not-allowed") } else { None },
                CURSOR_PRIORITY,
            );
        }
    }
}

impl InteractionHandler for ArmedMarkHandler {
    fn id(&self) -> &str {
        "signature:armed-mark-on-field"
    }

    fn priority(&self) -> f64 {
        ANNOTATION_EDIT_PRIORITY + 1.0
    }

    fn enabled_for(&self, tool: &Tool) -> bool {
        tool.id == ARMED_STAMP_TOOL_ID
    }

    fn on_hover(&self, sample: &PointerSample) {
        let Some(Over { page, hit, .. }) = self.mark_field_at(sample) else {
            return self.preview(None, false);
        };
        if self.takes_no_mark(&page, &hit) {
            return self.preview(None, true);
        }
        let item = self.item_of(&page, &hit);
        let size = self.annotation.as_ref().map(|annotation| annotation.get_armed_stamp());
        let size = size.filter(|s| s.is_object()).map(|s| {
            let n = |k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
            (n("width"), n("height"))
        });
        let place = match (&item, size) {
            (Some(item), Some(size)) => mark_place_in(item, size).map(|place| {
                json!({
                    "page": page,
                    "box": place.bx,
                    "rot": place.rot,
                    "into": item.get("ref").cloned().unwrap_or(Value::Null),
                })
            }),
            _ => None,
        };
        self.preview(place, false);
    }

    fn on_pointer_down(&self, sample: &PointerSample) -> bool {
        let Some(Over { page, hit, asset_id }) = self.mark_field_at(sample) else { return false };
        // No stamp lands on it either, no write is refused, and the mark stays armed.
        if self.takes_no_mark(&page, &hit) {
            return true;
        }
        self.stamp.disarm(Some(&self.document_id));
        let field_ref = hit.field.get("ref").cloned().unwrap_or_else(epdf_kernel::undefined);
        crate::promise::catch(
            self.signature.place_mark(
                Mark::Asset { asset_id },
                PlaceTarget::Field(field_ref),
                OperationOptions::default(),
            ),
            |error| crate::console::error("[signature] placing the mark failed:", &error),
        );
        true
    }
}
