//! `write/lending.ts`: design mode, the form's widgets lent to the
//! annotation plugin (`AnnotationLender`, its host contract). While the
//! session may design and the active tool is one of the form's design tools
//! (it carries `form-design`, `services/design.rs`), the annotation
//! plugin shows the widgets among its records and edits them with its
//! tools: select, move, resize, restyle, reorder, delete. Each edit comes
//! back here as the form's ops, in the same change as the rest of it. A
//! widget of no size is never lent: nobody can see it, so nobody should be
//! able to select it by hand.
//!
//! Each lent widget carries its tint as its accent, `fields.tint` strong:
//! its field's group's color, else `fields.anyoneTintColor` for a field
//! anyone fills in, else `fields.tintColor` for a field in no group that
//! takes a value. One with no border of its own and no tint carries an
//! outline in `fields.border`, and an empty one its placeholder. The lender
//! says all of it in one call (`paintOf`); a field tool's ghost is painted
//! the same way (`toolPaintOf`).

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use epdf_annotation_core::json::Object;
use epdf_annotation_core::object::Json;
use epdf_annotation_core::record::ref_of;
use epdf_annotation_core::types::{
    Authority, Effect, Model, RecordAccent, RecordOutline, RecordPlaceholder,
};
use epdf_annotation_core::view::LentPaint;
use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_plugin_annotation::AnnotationLender;
use epdf_plugin_annotation::services::lending::LentRecords;
use indexmap::IndexMap;
use serde_json::{Value, json};

use crate::controller::Core;
use crate::model::{FieldIndex, field_for_widget, field_key_of, has_area};
use crate::value::{get, items, str_of};

/// `objectNumberOf(ref)`.
fn object_number_of(reference: &Value) -> f64 {
    if str_of(reference, "kind") == Some("objectNumber") {
        get(reference, "objectNumber").and_then(Value::as_f64).unwrap_or(f64::NAN)
    } else {
        -1.0
    }
}

/// What the lent lists are made from: the lending, the confirmed and the
/// shown form, the groups and the tint. The groups and the tint are there for
/// the accents (`accentOf`), which the annotation plugin reads again only
/// when the lists are new.
struct LentKey {
    lending: bool,
    confirmed: Rc<FieldIndex>,
    shown: Rc<FieldIndex>,
    groups: Rc<Vec<Value>>,
    /// `fields.tint`, `tintColor`, `anyoneTintColor`, `border` and
    /// `placeholder`: the records' accents, outlines and placeholders are
    /// read again when they change.
    looks: Value,
    purposes: Rc<Vec<Value>>,
}

impl LentKey {
    fn same(&self, other: &LentKey) -> bool {
        self.lending == other.lending
            && Rc::ptr_eq(&self.confirmed, &other.confirmed)
            && Rc::ptr_eq(&self.shown, &other.shown)
            && Rc::ptr_eq(&self.groups, &other.groups)
            && self.looks == other.looks
            && Rc::ptr_eq(&self.purposes, &other.purposes)
    }
}

/// `TOOL_FIELD`, `TOOL_WIDGET`: the object numbers of the field a tool's
/// ghost draws, and its box: never a real object's.
const TOOL_FIELD: f64 = -1.0;
const TOOL_WIDGET: f64 = -2.0;

/// The form plugin's lender. The lent lists keep their identity while the
/// form, the lending, the groups and the tint don't change, as the
/// TypeScript's `memo` does.
pub struct FormLender {
    core: Weak<Core>,
    memo: RefCell<Option<(LentKey, Option<LentRecords>)>>,
}

impl FormLender {
    pub fn new(core: &Core) -> Rc<FormLender> {
        Rc::new(FormLender { core: core.weak(), memo: RefCell::new(None) })
    }

    fn core(&self) -> Option<Rc<Core>> {
        self.core.upgrade()
    }
}

/// The rows lent: every widget with an area.
fn rows(index: &FieldIndex) -> Rc<Vec<Rc<Value>>> {
    Rc::new(index.widgets().iter().filter(|row| has_area(row)).cloned().collect())
}

impl Core {
    /// `tintIn(field)`: a field's tint while it is designed: its group's
    /// color, else `fields.anyoneTintColor` for a field anyone fills in,
    /// else `fields.tintColor` for a field that takes a value; `null` for
    /// none.
    fn tint_in(&self, field: &Value) -> Option<RecordAccent> {
        let assignment = get(field, "assignment").unwrap_or(&Value::Null);
        let unassigned = str_of(assignment, "kind") == Some("unassigned");
        if !unassigned || crate::read::fill_items::takes_value(field) {
            let tint = self.tint_of(assignment);
            if tint.is_null() { None } else { RecordAccent::from_json(Some(&tint)).ok() }
        } else {
            None
        }
    }

    /// `outlineIn(row, tint)`: the `fields.border` edge of a box with no
    /// border of its own and no tint, so it shows.
    fn outline_in(&self, row: &Value, tint: Option<&RecordAccent>) -> Option<RecordOutline> {
        if tint.is_some() || get(row, "color").is_some_and(|c| !c.is_null()) {
            return None;
        }
        let border = self
            .settings_now()
            .get("fields")
            .and_then(|f| f.get("border"))
            .cloned()
            .unwrap_or(Value::Null);
        RecordOutline::from_json(Some(&json!({ "color": border }))).ok()
    }

    /// `placeholderIn(field, row)`: what an empty box shows, in the
    /// placeholder color, centred in a signature field and an image field.
    /// A mark in any box of the field fills it in: `row`'s own, for a
    /// tool's ghost, whose field the form doesn't have.
    fn placeholder_in(&self, field: &Value, row: &Value) -> Option<RecordPlaceholder> {
        let marked = crate::value::truthy(get(row, "hasMark"))
            || crate::model::holds_mark(&self.view(), field);
        let label = self.purpose_label_of(get(field, "purpose").and_then(Value::as_str));
        let text = crate::read::fill_items::placeholder_of(field, label.as_deref(), marked)?;
        let color = self
            .settings_now()
            .get("fields")
            .and_then(|f| f.get("placeholder"))
            .cloned()
            .unwrap_or(Value::Null);
        let mut placeholder = serde_json::Map::new();
        placeholder.insert("text".into(), json!(text));
        placeholder.insert("color".into(), color);
        if let Some(align) = crate::read::fill_items::placeholder_align_of(field, None) {
            placeholder.insert("align".into(), align);
        }
        RecordPlaceholder::from_json(Some(&Value::Object(placeholder))).ok()
    }

    /// `paintOver(field, row)`: everything the lender paints over a box: a
    /// placed field's, and a tool's ghost's.
    fn paint_over(&self, field: &Rc<Value>, row: &Rc<Value>) -> LentPaint {
        let tint = self.tint_in(field);
        let painter = self.painter_in(row, field);
        let outline = self.outline_in(row, tint.as_ref());
        let placeholder = self.placeholder_in(field, row);
        LentPaint { painter, accent: tint, outline, placeholder }
    }

    /// `deleteOps(deleted)`: deleted widgets as the form's ops: a widget
    /// leaves its field, and a field whose every widget goes is deleted whole.
    fn delete_ops(&self, deleted: &[Value]) -> Vec<Value> {
        let index = self.view();
        let mut ops: Vec<Value> = Vec::new();
        let mut by_field: IndexMap<String, (Value, Vec<Value>)> = IndexMap::new();
        for row in deleted {
            let reference = get(row, "ref").cloned().unwrap_or(Value::Null);
            match field_for_widget(&index, object_number_of(&reference)) {
                None => ops.push(json!({ "type": "forms.deleteWidget", "widget": reference })),
                Some(field) => {
                    by_field
                        .entry(field_key_of(field))
                        .or_insert_with(|| (field.clone(), Vec::new()))
                        .1
                        .push(row.clone());
                }
            }
        }
        for (field, widgets) in by_field.into_values() {
            let going: Vec<f64> = widgets
                .iter()
                .map(|row| object_number_of(get(row, "ref").unwrap_or(&Value::Null)))
                .collect();
            let all = items(&field, "widgets").iter().all(|w| {
                get(w, "objectNumber").and_then(Value::as_f64).is_some_and(|n| going.contains(&n))
            });
            if all {
                ops.push(json!({ "type": "forms.delete", "field": get(&field, "ref").cloned().unwrap_or(Value::Null) }));
            } else {
                ops.extend(widgets.iter().map(|row| {
                    json!({ "type": "forms.deleteWidget", "widget": get(row, "ref").cloned().unwrap_or(Value::Null) })
                }));
            }
        }
        ops
    }
}

impl AnnotationLender for FormLender {
    fn owner(&self) -> String {
        "form".into()
    }

    fn records(&self) -> Option<LentRecords> {
        let core = self.core()?;
        let fields = core.settings_now().get("fields").cloned().unwrap_or(Value::Null);
        let field = |key: &str| fields.get(key).cloned().unwrap_or(Value::Null);
        let key = LentKey {
            lending: core.lending(),
            confirmed: core.truth(),
            shown: core.view(),
            groups: core.list_groups(),
            looks: json!([
                field("tint"),
                field("tintColor"),
                field("anyoneTintColor"),
                field("border"),
                field("placeholder"),
            ]),
            purposes: core.list_purposes(),
        };
        if let Some((seen, records)) = &*self.memo.borrow()
            && seen.same(&key)
        {
            return records.clone();
        }
        let (confirmed, shown) = (&key.confirmed, &key.shown);
        let records = (key.lending && confirmed.snapshot.is_some() && shown.snapshot.is_some())
            .then(|| LentRecords { confirmed: rows(confirmed), shown: rows(shown) });
        *self.memo.borrow_mut() = Some((key, records.clone()));
        records
    }

    fn ops_of(&self, effects: &[Effect], model: &Model, before: &Model) -> Vec<Value> {
        let Some(core) = self.core() else { return Vec::new() };
        let mut ops: Vec<Value> = Vec::new();
        let mut deleted: Vec<Value> = Vec::new();
        for effect in effects {
            match effect {
                Effect::Patch(patch) => {
                    let Some(reference) = ref_of(model.by_id.get(&patch.id).map(|r| &**r)) else {
                        continue;
                    };
                    let mut widget_patch = patch.patch.clone();
                    widget_patch.shift_remove("subtype");
                    ops.push(json!({ "type": "forms.updateWidget", "widget": reference, "patch": widget_patch }));
                }
                Effect::Delete(delete) => {
                    if let Some(record) = before.by_id.get(&delete.id) {
                        deleted.push(Value::Object((*record.annotation).clone()));
                    }
                }
                _ => {}
            }
        }
        ops.extend(core.delete_ops(&deleted));
        ops
    }

    fn undo_of(&self, ops: &[Value]) -> Vec<Value> {
        match self.core() {
            Some(core) => crate::sync::predict::undo_look_of(&core.view(), ops),
            None => Vec::new(),
        }
    }

    fn reorder_ops(&self, page: &Value, refs: &[Value], position: &Value) -> Vec<Value> {
        vec![
            json!({ "type": "forms.reorderWidgets", "page": page, "widgets": refs, "position": position }),
        ]
    }

    fn authority(&self, _record: &Object) -> Authority {
        let may = self.core().is_some_and(|core| core.allows("doc.forms.modify"));
        Authority { update: may, delete: may, order: Default::default() }
    }

    fn may_copy(&self, _record: &Object) -> bool {
        self.core().is_some_and(|core| core.allows("doc.forms.modify"))
    }

    /// `copyOps(refs, placement)`: by hand, a copy is the question, not
    /// what someone filled in.
    fn copy_ops(
        &self,
        refs: &[Value],
        page: Option<Value>,
        offset: Option<Value>,
    ) -> Promise<(Vec<Value>, Vec<Value>)> {
        let Some(core) = self.core() else {
            return Promise::rejected(Error::new("[form] closed"));
        };
        core.copy_ops(refs.to_vec(), page, offset, false).map(|(ops, copies, _)| Ok((ops, copies)))
    }

    fn picture_epoch(&self, page: &Value) -> String {
        self.core().map(|core| core.get_appearance_epoch(page).to_string()).unwrap_or_default()
    }

    fn picture_version(&self, reference: &Value) -> f64 {
        self.core().map_or(0.0, |core| core.picture_version_of_ref(reference))
    }

    fn pending(&self, reference: &Value) -> bool {
        self.core().is_some_and(|core| core.widget_is_pending(reference))
    }

    /// `paintOf(record)`: everything the lender paints over a lent box.
    fn paint_of(&self, record: &Rc<Object>) -> LentPaint {
        let Some(core) = self.core() else { return LentPaint::default() };
        let view = core.view();
        let number = object_number_of(record.get("ref").unwrap_or(&Value::Null));
        let field = crate::model::shared_field_for_widget(&view, number);
        match (field, crate::model::shared_widget_row_of(&view, number)) {
            (Some(field), Some(row)) => core.paint_over(field, row),
            _ => LentPaint::default(),
        }
    }

    /// `toolPaintOf(toolId, page)`: the field the tool's click places, as the
    /// place handler drafts it and `forms.create` makes it, painted as the
    /// field once placed.
    /// What `formFieldOfDraft` refuses, this throws, as the TypeScript does: an
    /// app tool's `field` can name an assignment the tool's checks let by.
    fn tool_paint_of(&self, tool_id: &str, page: &Value) -> Result<Option<LentPaint>, Error> {
        let Some(core) = self.core() else { return Ok(None) };
        let Some(tool) = core.tools.get(tool_id) else { return Ok(None) };
        let bx = json!({
            "x": 0,
            "y": 0,
            "width": crate::value::number(tool.click_create.0),
            "height": crate::value::number(tool.click_create.1),
        });
        let mut widget = serde_json::Map::new();
        widget.insert("page".into(), page.clone());
        widget.insert("rect".into(), bx);
        widget.extend(crate::tools::handlers::tool_look_of(tool, core.annotation().as_ref()));
        // The name never shows.
        let draft = crate::tools::handlers::tool_draft(
            tool,
            &tool.field_kind,
            Value::Object(widget),
            &core.get_design_assignment(),
        );
        let made = crate::engine::form_field_of_draft(
            &draft,
            &crate::engine::FieldDraftContext {
                object_number: TOOL_FIELD,
                widgets: vec![
                    json!({ "kind": "objectNumber", "page": page, "objectNumber": TOOL_WIDGET }),
                ],
            },
        )?;
        // A ghost's field and row are made afresh on every call, as the
        // TypeScript's are, so its painter is too.
        let Some(row) = made.widgets.first() else { return Ok(None) };
        Ok(Some(core.paint_over(&Rc::new(made.field), &Rc::new(row.clone()))))
    }

    fn render_appearances(
        &self,
        page: &Value,
        scale: f64,
        signal: Option<AbortSignal>,
    ) -> Promise<Vec<Value>> {
        let Some(core) = self.core() else { return Promise::resolved(Vec::new()) };
        let pictures = core.render_appearances(page, scale, signal);
        pictures.convert(|list| {
            // A picture that does not serialise rejects the read, rather
            // than lending a `null` picture.
            list.iter()
                .map(|p| {
                    serde_json::to_value(p).map_err(|e| {
                        Error::new(format!("[form] a widget picture did not serialise: {e}"))
                    })
                })
                .collect()
        })
    }
}
