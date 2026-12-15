//! `write/fields.ts`: building the form. Every design verb is one change on
//! the document's queue (`ctx.changes`): it shows at once (the fields
//! mirror predicts it), it is a step of the history, and it resolves with
//! the engine's answer. A create takes its field's and widgets' object
//! numbers first, so their refs are final from the first frame and the new
//! widget can be selected straight away.

use epdf_kernel::Error;
use epdf_kernel::changes::{PendingChange, StagedChange};
use epdf_kernel::error::{code, to_plugin_error};
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use serde_json::{Map, Value, json};

use crate::controller::CAPABILITY;
use crate::engine::copy::CopyPlacement;
use crate::engine::repeat::{RepeatRows, form_repeat_refusal_of, form_repeat_scope_of};
use crate::engine::{draft_writes_scripts, writes_scripts};
use crate::model::field_key_of;
use crate::model::{Box, field_by_ref, widget_row_of};
use crate::value::{get, items, str_of};
use crate::write::duplicate::{is_merged, next_choice_of, plan_over, widget_duplicate_of};
use crate::write::next_in_line::next_in_line;

/// `LOOK`: a widget's look, as `addWidget()` copies it from the field's
/// last widget onto the new one.
const LOOK: [&str; 13] = [
    "color",
    "interiorColor",
    "strokeWidth",
    "borderStyle",
    "dashArray",
    "fontFamily",
    "fontSize",
    "fontColor",
    "textAlign",
    "caption",
    "checkStyle",
    "layout",
    "rotation",
];

fn look_of(widget: Option<&Value>) -> Map<String, Value> {
    let mut look = Map::new();
    let Some(widget) = widget else { return look };
    for name in LOOK {
        if let Some(value) = get(widget, name).filter(|v| !v.is_null()) {
            look.insert(name.to_string(), value.clone());
        }
    }
    look
}

/// `exportValueFor(field)`: a radio group's next free `Choice<n>`, a
/// checkbox's own value; none for other families.
fn export_value_for(field: &Value) -> Option<Value> {
    match str_of(field, "kind") {
        // `return field.exportValue`: absent stays absent (`undefined`), and
        // the placement then carries no `exportValue`.
        Some("checkbox") => {
            get(field, "exportValue").filter(|v| !epdf_kernel::is_undefined(v)).cloned()
        }
        Some("radio") => {
            let taken: Vec<String> = items(field, "widgets")
                .iter()
                .map(|w| crate::value::string_of(get(w, "exportValue")))
                .collect();
            Some(json!(next_choice_of(&taken)))
        }
        _ => None,
    }
}

const MODIFY: &str = "doc.forms.modify";
const SCRIPT: &str = "doc.forms.script";

/// `get(write, key)`, `None` for a member that is `undefined`.
fn named<'a>(write: &'a Value, key: &str) -> Option<&'a Value> {
    get(write, key).filter(|v| !epdf_kernel::is_undefined(v))
}

impl crate::controller::Core {
    /// `checkFacts(write, kind)`: refuse, before anything shows, a write
    /// whose purpose, placeholder or format the engine would refuse for what
    /// it says (`invalid-input`). `kind` is `None` for a field the form
    /// doesn't show yet, which is the engine's to answer.
    fn check_facts(&self, write: &Value, kind: Option<&str>) -> Result<(), Error> {
        let checked = (|| -> Result<(), Error> {
            crate::engine::format::checked_purpose(named(write, "purpose"))?;
            crate::engine::format::checked_placeholder(named(write, "placeholder"))?;
            if let Some(kind) = kind {
                crate::engine::format::format_write_of(write, kind)?;
            }
            Ok(())
        })();
        checked.map_err(|error| to_plugin_error(CAPABILITY, &error))
    }

    /// `assertTakesAnyone(field, assignment)`: refuse, before anything
    /// shows, a field that would be for anyone and can't be: a signature
    /// field, or the day of signing.
    fn assert_takes_anyone(
        &self,
        kind: &str,
        purpose: Option<&str>,
        assignment: Option<&Value>,
    ) -> Result<(), Error> {
        if assignment.and_then(|a| str_of(a, "kind")) != Some("anyone")
            || crate::model::takes_anyone(kind, purpose)
        {
            return Ok(());
        }
        Err(self.error(code::INVALID_INPUT, crate::model::anyone_refusal_of(kind)))
    }

    /// `allow(operation, scripts)`.
    fn allow(&self, operation: &str, scripts: bool) -> Result<(), Error> {
        self.assert_allowed(MODIFY, operation)?;
        if scripts {
            self.assert_allowed(SCRIPT, operation)?;
        }
        Ok(())
    }

    /// `stage(verb, op)`: one design op as its own change.
    fn stage_design(&self, verb: &str, op: Value) -> Result<PendingChange, Error> {
        let undo = crate::sync::predict::undo_look_of(&self.view(), std::slice::from_ref(&op));
        let mut change = StagedChange::ops(json!({ "key": format!("form.{verb}") }), vec![op]);
        change.undo = undo;
        self.cx.changes()?.stage(change)
    }

    /// `stageAll(verb, ops)`: the ops of one design verb as one change, one
    /// step of the history.
    fn stage_all(&self, verb: &str, ops: Vec<Value>) -> Result<PendingChange, Error> {
        let undo = crate::sync::predict::undo_look_of(&self.view(), &ops);
        let mut change = StagedChange::ops(json!({ "key": format!("form.{verb}") }), ops);
        change.undo = undo;
        self.cx.changes()?.stage(change)
    }

    /// `placementOf(options)`: where a duplicate's copies go, a page index
    /// as that page's ref.
    fn placement_of(&self, options: &Value) -> Result<(Option<Value>, Option<Value>), Error> {
        let page = match get(options, "page").filter(|p| !p.is_null()) {
            None => None,
            Some(page) => Some(get(&self.page_of(page)?, "ref").cloned().unwrap_or(Value::Null)),
        };
        let offset = get(options, "offset").filter(|o| crate::value::truthy(Some(o))).cloned();
        Ok((page, offset))
    }

    /// `copyOps(widgets, placement, values)`: the ops that copy these
    /// widgets by the designer's rule (`write/duplicate.rs`), under the
    /// object numbers they take, with each copy's ref and what was left out
    /// before the engine is asked.
    pub(crate) fn copy_ops(
        &self,
        widgets: Vec<Value>,
        page: Option<Value>,
        offset: Option<Value>,
        values: bool,
    ) -> Promise<(Vec<Value>, Vec<Value>, Vec<Value>)> {
        let plan =
            widget_duplicate_of(&self.view(), &widgets, page, offset, values, self.allows(SCRIPT))
                .map_err(|error| to_plugin_error(CAPABILITY, &error));
        let plan = match plan {
            Ok(plan) => plan,
            Err(e) => return Promise::rejected(e),
        };
        let me = self.rc();
        Promise::spawn(async move {
            let taken = if plan.needs == 0 {
                Vec::new()
            } else {
                match me.take_numbers_now(plan.needs)? {
                    Some(numbers) => numbers,
                    None => me.take_numbers(plan.needs).await?,
                }
            };
            let (ops, copies) = plan.build(&taken);
            Ok((ops, copies, plan.dropped))
        })
    }

    /// `duplicate(fields, options)`: copy whole fields, each a new field
    /// named after its original. Resolves `{ fields, widgets, dropped }`.
    pub fn duplicate(
        &self,
        refs: Vec<Value>,
        options: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow("form.duplicate", false)?;
            if refs.is_empty() {
                return Ok(json!({ "fields": [], "widgets": [], "dropped": [] }));
            }
            let (page, offset) = me.placement_of(&options)?;
            let values = get(&options, "values").and_then(Value::as_bool).unwrap_or(false);
            let view = me.view();
            if view.snapshot.is_none() {
                return Err(epdf_kernel::error::plugin_error(
                    code::NOT_READY,
                    CAPABILITY,
                    "the form is still loading",
                    None,
                    None,
                ));
            }
            // The engine's own plan says how many objects the copies are.
            let placement = CopyPlacement::of(&json!({ "page": page, "offset": offset }));
            let count: usize = plan_over(&view, &refs, None, &placement, values, true)
                .map_err(|error| to_plugin_error(CAPABILITY, &error))?
                .creates
                .iter()
                .map(|c| 1 + c.widgets.len())
                .sum();
            let numbers = if count == 0 {
                Vec::new()
            } else {
                match me.take_numbers_now(count)? {
                    Some(numbers) => numbers,
                    None => me.take_numbers(count).await?,
                }
            };
            let mut op = Map::new();
            op.insert("type".into(), json!("forms.copy"));
            op.insert("fields".into(), Value::Array(refs));
            if let Some(page) = page {
                op.insert("page".into(), page);
            }
            if let Some(offset) = offset {
                op.insert("offset".into(), offset);
            }
            op.insert("values".into(), json!(values));
            op.insert("objectNumbers".into(), json!(numbers));
            let change = me.stage_all("duplicate", vec![Value::Object(op)])?;
            let item = me.answer(change, signal).await?;
            let member = |k: &str| get(&item, k).cloned().unwrap_or(Value::Null);
            Ok(
                json!({ "fields": member("fields"), "widgets": member("widgets"), "dropped": member("dropped") }),
            )
        })
    }

    /// `duplicateWidgets(widgets, options)`: copy widgets as Duplicate does
    /// in a form designer.
    pub fn duplicate_widgets(
        &self,
        refs: Vec<Value>,
        options: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow("form.duplicate", false)?;
            let (page, offset) = me.placement_of(&options)?;
            let values = get(&options, "values").and_then(Value::as_bool).unwrap_or(false);
            let (ops, copies, dropped) = me.copy_ops(refs, page, offset, values).await?;
            if ops.is_empty() {
                return Ok(json!({ "fields": [], "widgets": [], "dropped": dropped }));
            }
            let change = me.stage_all("duplicate", ops)?;
            let result = me
                .cancellable(signal, change.result())
                .await
                .map_err(|error| to_plugin_error(CAPABILITY, &error))?;
            Ok(duplicate_result_of(items(&result, "items"), &copies, dropped))
        })
    }

    /// `pagesOf(pages)`: the pages a repeat is asked for, each as the
    /// document has it: every page, or the ones named, in the order given.
    /// `not-found` for one the document doesn't have, and `invalid-input`
    /// for what names no pages.
    fn repeat_pages_of(&self, pages: Option<&Value>) -> Result<Vec<Value>, Error> {
        match pages {
            Some(Value::String(all)) if all == "all" => {
                Ok(self.pages().as_array().cloned().unwrap_or_default())
            }
            Some(Value::Array(list)) => list.iter().map(|page| self.page_of(page)).collect(),
            _ => {
                Err(self.error(code::INVALID_INPUT, "repeat: `pages` is 'all' or a list of pages"))
            }
        }
    }

    /// `repeat(ref, options)`: show a field at the same place on more pages,
    /// as one more widget of the field on each (`'boxes'`) or a new field on
    /// each (`'fields'`); by default what the field holds says which. One op
    /// whatever the number of pages, and one step to undo; the copies show
    /// when the engine answers. Resolves `{ fields, widgets, dropped }`.
    pub fn repeat(
        &self,
        reference: Value,
        options: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow("form.repeat", false)?;
            // `const { as } = options`: there is nothing to read `as` from.
            if options.is_null() || epdf_kernel::is_undefined(&options) {
                let what = if options.is_null() { "null" } else { "undefined" };
                return Err(Error::named(
                    "TypeError",
                    format!("Cannot destructure property 'as' of 'options' as it is {what}."),
                ));
            }
            let as_ = match named(&options, "as") {
                None => None,
                Some(Value::String(a)) if a == "boxes" || a == "fields" => Some(a.clone()),
                Some(_) => {
                    return Err(
                        me.error(code::INVALID_INPUT, "repeat: `as` is 'boxes' or 'fields'")
                    );
                }
            };
            let view = me.view();
            let Some(snapshot) = view.snapshot.clone() else {
                return Err(me.error(code::NOT_READY, "the form is still loading"));
            };
            let wanted = get(&options, "pages");
            let pages = me.repeat_pages_of(wanted)?;
            // The engine's own rule says, before anything is sent, whether
            // the field can be repeated and whether any page gets anything:
            // counted, not planned.
            let page_of = |page: &Value| me.get_page(page);
            let scope = form_repeat_scope_of(
                RepeatRows { fields: snapshot.fields(), widgets: snapshot.widgets() },
                &reference,
                &pages,
                &page_of,
                as_.as_deref(),
            )
            .map_err(|error| to_plugin_error(CAPABILITY, &error))?;
            // No page to go on: nothing to stage, and no step of the history.
            if scope.count == 0 {
                return Ok(json!({ "fields": [], "widgets": [], "dropped": [] }));
            }
            // One op, whatever the number of pages: the engine makes the
            // copies in one pass.
            let mut op = Map::new();
            op.insert("type".into(), json!("forms.repeat"));
            op.insert("field".into(), get(&scope.field, "ref").cloned().unwrap_or(Value::Null));
            let all = matches!(wanted, Some(Value::String(a)) if a == "all");
            op.insert(
                "pages".into(),
                if all {
                    json!("all")
                } else {
                    Value::Array(
                        pages
                            .iter()
                            .map(|p| get(p, "ref").cloned().unwrap_or(Value::Null))
                            .collect(),
                    )
                },
            );
            if let Some(as_) = as_ {
                op.insert("as".into(), json!(as_));
            }
            let change = me.stage_design("repeat", Value::Object(op))?;
            let item = me.answer(change, signal).await?;
            let member = |k: &str| get(&item, k).cloned().unwrap_or(Value::Null);
            Ok(json!({
                "fields": member("fields"),
                "widgets": member("widgets"),
                "dropped": member("dropped"),
            }))
        })
    }

    /// `canRepeat(ref)`: `doc.forms.modify`, and the field shows on a page
    /// and is no signature field. `false` for a field the form doesn't have.
    pub fn can_repeat(&self, reference: &Value) -> bool {
        if !self.allows(MODIFY) {
            return false;
        }
        let index = self.view();
        let Some(field) = field_by_ref(&index, reference) else { return false };
        let Some(snapshot) = &index.snapshot else { return false };
        let rows = RepeatRows { fields: snapshot.fields(), widgets: snapshot.widgets() };
        form_repeat_refusal_of(rows, field).is_none()
    }

    /// `answer(change, options)`: the engine's answer to a staged design
    /// change, its one item.
    fn answer(&self, change: PendingChange, signal: Option<AbortSignal>) -> Promise<Value> {
        let answer = self.cancellable(signal, change.result());
        Promise::spawn(async move {
            match answer.await {
                Ok(result) => Ok(items(&result, "items").first().cloned().unwrap_or(Value::Null)),
                Err(error) => Err(to_plugin_error(CAPABILITY, &error)),
            }
        })
    }

    /// `create(draft, options)`: a field with a widget for each place it
    /// shows. Resolves `{ field }`.
    pub fn create(&self, draft: Value, signal: Option<AbortSignal>) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow("form.create", draft_writes_scripts(&draft))?;
            // No group (`null`, or none named) takes form design alone, checked above.
            if let Some(group) = get(&draft, "groupId").and_then(Value::as_str) {
                me.assert_may_set_group(group, "form.create")?;
            }
            let assignment = named(&draft, "assignment");
            if let Some(assignment) = assignment {
                me.assert_may_assign(assignment, "form.create")?;
            }
            let kind = str_of(&draft, "kind").unwrap_or("").to_string();
            me.check_facts(&draft, Some(&kind))?;
            me.assert_takes_anyone(&kind, str_of(&draft, "purpose"), assignment)?;
            // The field, then each widget, in the draft's order.
            let count = 1 + items(&draft, "widgets").len();
            let numbers = match me.take_numbers_now(count)? {
                Some(numbers) => numbers,
                None => me.take_numbers(count).await?,
            };
            let op = json!({
                "type": "forms.create",
                "draft": draft,
                "objectNumber": numbers[0],
                "widgetObjectNumbers": &numbers[1..],
            });
            let change = me.stage_design("create", op)?;
            let item = me.answer(change, signal).await?;
            Ok(json!({ "field": get(&item, "field").cloned().unwrap_or(Value::Null) }))
        })
    }

    /// `addWidget(ref, placement, options)`: the field in one more place.
    /// Resolves `{ field, widget }`.
    pub fn add_widget(
        &self,
        reference: Value,
        placement: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow("form.addWidget", writes_scripts(get(&placement, "actions")))?;
            let index = me.view();
            let Some(field) = field_by_ref(&index, &reference).cloned() else {
                return Err(me.error(code::NOT_FOUND, "no form field has this ref"));
            };
            let rows: Vec<Value> = items(&field, "widgets")
                .iter()
                .filter_map(|w| {
                    let n = get(w, "objectNumber").and_then(Value::as_f64).unwrap_or(f64::NAN);
                    widget_row_of(&index, n).cloned()
                })
                .collect();
            let last = rows.last();
            let page = get(&placement, "page")
                .filter(|p| !p.is_null())
                .or_else(|| last.and_then(|l| get(l, "page")))
                .cloned();
            let Some(page) = page.filter(|p| crate::value::truthy(Some(p))) else {
                return Err(me.error(
                    code::INVALID_INPUT,
                    "the field shows on no page: give `page` and `rect`",
                ));
            };
            let size = me.get_page(&page).and_then(|info| get(&info, "size").cloned());
            let on_page: Vec<&Value> = rows
                .iter()
                .filter(|row| {
                    crate::value::strict_eq(
                        get(row, "page").and_then(|p| get(p, "objectNumber")),
                        get(&page, "objectNumber"),
                    )
                })
                .collect();
            let given = get(&placement, "rect")
                .filter(|r| !r.is_null())
                .or_else(|| get(&placement, "box").filter(|b| !b.is_null()))
                .cloned();
            let rect = match given {
                Some(rect) => Some(rect),
                None => match &size {
                    Some(size) if !on_page.is_empty() => {
                        // Where each stands: the next one takes its place
                        // in line, and the last one's turn.
                        let boxes: Vec<Box> = on_page
                            .iter()
                            .map(|row| Box::read(get(row, "rect").unwrap_or(&Value::Null)))
                            .collect();
                        let n = |k: &str| get(size, k).and_then(Value::as_f64).unwrap_or(f64::NAN);
                        Some(next_in_line(&boxes, n("width"), n("height")).to_json())
                    }
                    _ => None,
                },
            };
            let Some(rect) = rect else {
                return Err(me.error(
                    code::INVALID_INPUT,
                    "no widget of the field on that page: give `rect`",
                ));
            };
            let export_value = get(&placement, "exportValue")
                .filter(|v| !v.is_null())
                .cloned()
                .or_else(|| export_value_for(&field));
            let split = is_merged(&field);
            let count = if split { 2 } else { 1 };
            let numbers = match me.take_numbers_now(count)? {
                Some(numbers) => numbers,
                None => me.take_numbers(count).await?,
            };
            let object_number = numbers[0];
            // `{ ...lookOf(last), ...placement, page, rect?, exportValue? }`.
            let mut full = look_of(last);
            for (key, value) in placement.as_object().into_iter().flatten() {
                full.insert(key.clone(), value.clone());
            }
            full.insert("page".into(), page);
            if !crate::value::truthy(get(&placement, "box")) {
                full.insert("rect".into(), rect);
            }
            if let Some(export_value) = export_value {
                full.insert("exportValue".into(), export_value);
            }
            let mut op = Map::new();
            op.insert("type".into(), json!("forms.addWidget"));
            op.insert("field".into(), get(&field, "ref").cloned().unwrap_or(Value::Null));
            op.insert("placement".into(), Value::Object(full));
            op.insert("objectNumber".into(), json!(object_number));
            if split {
                op.insert("splitObjectNumber".into(), json!(numbers[1]));
            }
            let change = me.stage_design("addWidget", Value::Object(op))?;
            let item = me.answer(change, signal).await?;
            let widgets = items(&item, "widgets");
            let widget = widgets
                .iter()
                .find(|row| {
                    let r = get(row, "ref").unwrap_or(&Value::Null);
                    str_of(r, "kind") == Some("objectNumber")
                        && get(r, "objectNumber").and_then(Value::as_f64)
                            == Some(f64::from(object_number))
                })
                .or_else(|| widgets.last())
                .cloned()
                .unwrap_or(Value::Null);
            Ok(
                json!({ "field": get(&item, "field").cloned().unwrap_or(Value::Null), "widget": widget }),
            )
        })
    }

    /// One design verb: allowed, staged, answered, its item read.
    fn design(
        &self,
        operation: &'static str,
        verb: &'static str,
        scripts: bool,
        op: Value,
        signal: Option<AbortSignal>,
        read: fn(&Value) -> Value,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow(operation, scripts)?;
            let change = me.stage_design(verb, op)?;
            let item = me.answer(change, signal).await?;
            Ok(read(&item))
        })
    }

    /// `update(ref, patch, options)`: resolves `{ field }`.
    pub fn update(
        &self,
        reference: Value,
        patch: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow("form.update", writes_scripts(get(&patch, "actions")))?;
            let index = me.view();
            let field = field_by_ref(&index, &reference).cloned();
            // A field's own group or assignment, given back unchanged, is no
            // change, and nobody's takes form design alone, checked above.
            if let Some(group) = get(&patch, "groupId").and_then(Value::as_str) {
                let own = field.as_ref().and_then(|f| get(f, "groupId"));
                if own.and_then(Value::as_str) != Some(group) {
                    me.assert_may_set_group(group, "form.update")?;
                }
            }
            if let Some(assignment) = named(&patch, "assignment") {
                let named_assignment = crate::services::groups::checked_assignment(assignment)?;
                let own = field.as_ref().and_then(|f| get(f, "assignment"));
                if !own.is_some_and(|own| crate::model::assignments_equal(own, &named_assignment)) {
                    me.assert_may_assign(&named_assignment, "form.update")?;
                }
            }
            let kind = field.as_ref().and_then(|f| str_of(f, "kind")).map(str::to_string);
            me.check_facts(&patch, kind.as_deref())?;
            // Who it is for and what it is for, as the patch leaves them: one
            // that names neither changes neither, so a file that has such a
            // field can still be put right.
            if let Some(field) = &field
                && (named(&patch, "assignment").is_some() || named(&patch, "purpose").is_some())
            {
                let purpose = match named(&patch, "purpose") {
                    Some(purpose) => purpose.as_str(),
                    None => str_of(field, "purpose"),
                };
                let assignment = match named(&patch, "assignment") {
                    Some(assignment) => Some(assignment),
                    None if named(&patch, "groupId").is_none() => get(field, "assignment"),
                    None => None,
                };
                me.assert_takes_anyone(str_of(field, "kind").unwrap_or(""), purpose, assignment)?;
            }
            let op = json!({ "type": "forms.update", "field": reference, "patch": patch });
            let change = me.stage_design("update", op)?;
            let item = me.answer(change, signal).await?;
            Ok(json!({ "field": get(&item, "field").cloned().unwrap_or(Value::Null) }))
        })
    }

    /// `reassign(moved, moves, patch)`: change who fills fields in, as one
    /// change and one step to undo: each field `moves` says has something
    /// to change gets `patch`, once however often it is named. Resolves the
    /// fields as they are now, in the order given.
    async fn reassign(
        &self,
        moved: Vec<Value>,
        moves: impl Fn(&Value) -> bool,
        patch: Value,
        signal: Option<AbortSignal>,
    ) -> Result<Value, Error> {
        let mut moving: Vec<(String, Value)> = Vec::new();
        for field in &moved {
            let key = crate::model::field_key_of(field);
            if moves(field) && !moving.iter().any(|(k, _)| *k == key) {
                moving.push((key, field.clone()));
            }
        }
        if moving.is_empty() {
            return Ok(json!({ "fields": moved }));
        }
        let ops: Vec<Value> = moving
            .iter()
            .map(|(_, field)| json!({ "type": "forms.update", "field": field["ref"], "patch": patch }))
            .collect();
        let change = self.stage_all("update", ops)?;
        let result = match self.cancellable(signal, change.result()).await {
            Ok(result) => result,
            Err(error) => return Err(to_plugin_error(CAPABILITY, &error)),
        };
        let mut answered: Vec<(String, Value)> = Vec::new();
        for item in items(&result, "items") {
            if get(item, "type").and_then(Value::as_str) == Some("forms.update") {
                let field = get(item, "field").cloned().unwrap_or(Value::Null);
                answered.push((crate::model::field_key_of(&field), field));
            }
        }
        let fields: Vec<Value> = moved
            .into_iter()
            .map(|field| {
                let key = crate::model::field_key_of(&field);
                answered.iter().rev().find(|(k, _)| *k == key).map_or(field, |(_, f)| f.clone())
            })
            .collect();
        Ok(json!({ "fields": fields }))
    }

    /// `assignAs(operation, refs, assignment, patch)`: give fields an
    /// assignment, as one change and one step to undo: `assign()`, and
    /// `moveToGroup()` with its group's. Nobody's takes form design alone,
    /// checked first; a field that has it already has nothing to change.
    /// Each op carries `patch`, what the caller named, as it was named.
    fn assign_as(
        &self,
        operation: &'static str,
        refs: Vec<Value>,
        assignment: Value,
        patch: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow(operation, false)?;
            me.assert_may_assign(&assignment, operation)?;
            let index = me.view();
            let mut moved: Vec<Value> = Vec::new();
            for reference in &refs {
                let Some(field) = field_by_ref(&index, reference) else {
                    return Err(me.error(code::NOT_FOUND, "no form field has this ref"));
                };
                moved.push(field.clone());
            }
            for field in &moved {
                me.assert_takes_anyone(
                    str_of(field, "kind").unwrap_or(""),
                    str_of(field, "purpose"),
                    Some(&assignment),
                )?;
            }
            let moves = |field: &Value| {
                !get(field, "assignment")
                    .is_some_and(|own| crate::model::assignments_equal(own, &assignment))
            };
            me.reassign(moved, moves, patch, signal).await
        })
    }

    /// `moveToGroup(refs, groupId, options)`: put fields in a group, or with
    /// `None` take them out of theirs, in one step to undo: the same as
    /// `assign()` with the group's assignment, or nobody's for `None`.
    /// Resolves `{ fields }`, the fields as they are now, in the order given.
    pub fn move_to_group(
        &self,
        refs: Vec<Value>,
        group_id: Option<String>,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let named = match crate::services::groups::checked_assignment(
            &crate::model::assignment_of_group(group_id.as_deref()),
        ) {
            Ok(named) => named,
            Err(error) => return Promise::rejected(error),
        };
        let patch = json!({ "groupId": group_id });
        self.assign_as("form.moveToGroup", refs, named, patch, signal)
    }

    /// `assign(refs, assignment, options)`: say who fields are for, in one
    /// step to undo. Rejects `permission-denied` for an assignment the user
    /// may not give (`canAssign`), `invalid-input` for anyone on a field
    /// that can't be anyone's, `not-found` for a field the form doesn't
    /// have. Nothing changes when it rejects.
    pub fn assign(
        &self,
        refs: Vec<Value>,
        assignment: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let named = match crate::services::groups::checked_assignment(&assignment) {
            Ok(named) => named,
            Err(error) => return Promise::rejected(error),
        };
        let patch = json!({ "assignment": named });
        self.assign_as("form.assign", refs, named, patch, signal)
    }

    /// `reorderCalculations(fields, position, options)`.
    pub fn reorder_calculations(
        &self,
        fields: Value,
        position: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let op =
            json!({ "type": "forms.reorderCalculations", "fields": fields, "position": position });
        self.design("form.reorderCalculations", "reorderCalculations", false, op, signal, |item| {
            json!({ "calculationOrder": get(item, "calculationOrder").cloned().unwrap_or(Value::Null) })
        })
    }

    /// `delete(ref, options)`.
    pub fn delete(&self, reference: Value, signal: Option<AbortSignal>) -> Promise<Value> {
        let op = json!({ "type": "forms.delete", "field": reference });
        self.design("form.delete", "delete", false, op, signal, |_| epdf_kernel::undefined())
    }

    /// `removeWidget(ref, widget, options)`: resolves `{ field }`.
    pub fn remove_widget(
        &self,
        reference: Value,
        widget: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let op = json!({ "type": "forms.removeWidget", "field": reference, "widget": widget });
        self.design(
            "form.removeWidget",
            "removeWidget",
            false,
            op,
            signal,
            |item| json!({ "field": get(item, "field").cloned().unwrap_or(Value::Null) }),
        )
    }

    /// `updateWidget(widget, patch, options)`: resolves `{ widget }`.
    pub fn update_widget(
        &self,
        widget: Value,
        patch: Value,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let op = json!({ "type": "forms.updateWidget", "widget": widget, "patch": patch });
        self.design(
            "form.updateWidget",
            "updateWidget",
            false,
            op,
            signal,
            |item| json!({ "widget": get(item, "widget").cloned().unwrap_or(Value::Null) }),
        )
    }

    /// `deleteWidget(widget, options)`: resolves `{ field }`.
    pub fn delete_widget(&self, widget: Value, signal: Option<AbortSignal>) -> Promise<Value> {
        let op = json!({ "type": "forms.deleteWidget", "widget": widget });
        self.design(
            "form.deleteWidget",
            "deleteWidget",
            false,
            op,
            signal,
            |item| json!({ "field": get(item, "field").cloned().unwrap_or(Value::Null) }),
        )
    }

    /// `repair(options)`: a repair reads the whole form and fixes it where it
    /// stands, not a change of ops. `options` is the repair's own options
    /// (`None` when the caller gave none). Waits for the form read. On
    /// success `onResynced` fires and `list()` shows the repaired fields. A
    /// failed read leaves `getStatus()` at `'error'`; retry with `refresh()`.
    /// A failed read, close or cancellation after the repair keeps the
    /// counts.
    pub fn repair(&self, options: Option<Value>, signal: Option<AbortSignal>) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            me.allow("form.repair", false)?;
            let run = {
                let me = me.clone();
                let signal = signal.clone();
                move || -> Result<Promise<Value>, Error> {
                    let doc = me.doc_or_throw()?;
                    let args = match options {
                        Some(options) => vec![options],
                        None => Vec::new(),
                    };
                    Ok(me.cancellable(signal, doc.call("forms.repair", None, args)))
                }
            };
            let queued = me.enqueue.run_with(run, signal.clone());
            let repaired = crate::promise::adopt(queued).await?;
            // The engine answers with counts: the fields as they are now come
            // with the read its `forms.repaired` started. Only a successful
            // read shows the new fields. The repair is done by now, so the
            // caller's cancel and the document's close only end the wait.
            let _ = me.cancellable(signal, me.cx.while_open(me.fields.settled())).await;
            Ok(repaired)
        })
    }
}

/// `duplicateResultOf(items, copies, dropped)`: what a duplicate of widgets
/// resolves, read off the engine's answer: the fields it made and each field
/// that got a new button, as the last op that named them left them; the
/// copies' rows, in the order their originals were given; and what was left
/// out, here and by the engine.
fn duplicate_result_of(answer: &[Value], copies: &[Value], dropped: Vec<Value>) -> Value {
    let mut fields: indexmap::IndexMap<String, Value> = indexmap::IndexMap::new();
    let mut rows: std::collections::HashMap<String, Value> = std::collections::HashMap::new();
    let mut left = dropped;
    let mut hold = |row: &Value| {
        if let Some(reference) =
            get(row, "ref").filter(|r| str_of(r, "kind") == Some("objectNumber"))
        {
            rows.insert(
                crate::value::number_key(
                    get(reference, "objectNumber").and_then(Value::as_f64).unwrap_or(f64::NAN),
                ),
                row.clone(),
            );
        }
    };
    for item in answer {
        match str_of(item, "type") {
            Some("forms.copy") => {
                for field in items(item, "fields") {
                    fields.insert(field_key_of(field), field.clone());
                }
                items(item, "widgets").iter().for_each(&mut hold);
                left.extend(items(item, "dropped").iter().cloned());
            }
            Some("forms.addWidget") => {
                let field = get(item, "field").cloned().unwrap_or(Value::Null);
                fields.insert(field_key_of(&field), field);
                items(item, "widgets").iter().for_each(&mut hold);
            }
            Some("forms.updateWidget") => {
                if let Some(widget) = get(item, "widget") {
                    hold(widget);
                }
            }
            _ => {}
        }
    }
    let widgets: Vec<Value> = copies
        .iter()
        .filter(|copy| str_of(copy, "kind") == Some("objectNumber"))
        .filter_map(|copy| {
            rows.get(&crate::value::number_key(
                get(copy, "objectNumber").and_then(Value::as_f64).unwrap_or(f64::NAN),
            ))
            .cloned()
        })
        .collect();
    json!({ "fields": fields.into_values().collect::<Vec<_>>(), "widgets": widgets, "dropped": left })
}
