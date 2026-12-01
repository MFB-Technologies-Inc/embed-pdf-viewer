//! The parts of `engine-core/src/transfer/formRepeat.ts` a viewer asks
//! before it sends a repeat (#1190): whether a field can be repeated
//! (`formRepeatRefusalOf`), what a page gets when the repeat isn't told
//! (`formRepeatDefaultOf`), and what a repeat would reach, counted without
//! planning it (`formRepeatScopeOf`). The engine plans from the same rule
//! (`epdf-engine`'s `plan_form_repeat.rs`).

use std::collections::HashSet;
use std::rc::Rc;

use epdf_kernel::Error;
use serde_json::{Value, json};

use crate::engine::copy::field_matches;
use crate::engine::{annotation_key, encode_field_ref_key};
use crate::value::{get, items, str_of};

/// A form's fields and widget rows (`Pick<FormSnapshot, 'fields' | 'widgets'>`).
#[derive(Clone, Copy)]
pub struct RepeatRows<'a> {
    pub fields: &'a [Rc<Value>],
    pub widgets: &'a [Rc<Value>],
}

/// The field as its first page shows it: its widgets on the page of its
/// first one, in its order (`templateOf`). A row named twice is its last.
fn template_of<'v>(form: RepeatRows<'v>, field: &Value) -> Vec<&'v Value> {
    let keys: Vec<String> = items(field, "widgets")
        .iter()
        .filter_map(|widget| get(widget, "ref").filter(|r| crate::value::truthy(Some(r))))
        .map(annotation_key)
        .collect();
    let row_of = |key: &str| {
        form.widgets
            .iter()
            .rev()
            .find(|row| get(row, "ref").map(annotation_key).as_deref() == Some(key))
    };
    let rows: Vec<&Value> = keys.iter().filter_map(|key| row_of(key)).map(|row| &**row).collect();
    let Some(first) = rows.first() else { return Vec::new() };
    let home = page_number(first);
    rows.into_iter().filter(|row| page_number(row) == home).collect()
}

/// A row's or a widget's page object number.
fn page_number(value: &Value) -> Option<f64> {
    get(value, "page").and_then(|p| get(p, "objectNumber")).and_then(Value::as_f64)
}

/// `formRepeatDefaultOf(field)`: a field per page for an image field, whose
/// mark is made on each page, and one more widget of the field for every
/// other kind, whose value is one answer.
pub fn form_repeat_default_of(field: &Value) -> &'static str {
    if str_of(field, "kind") == Some("pushbutton") && get(field, "takesImage") == Some(&json!(true))
    {
        "fields"
    } else {
        "boxes"
    }
}

/// `formRepeatRefusalOf(form, field)`: why a field can't be repeated, or
/// `None` when it can.
pub fn form_repeat_refusal_of(form: RepeatRows<'_>, field: &Value) -> Option<&'static str> {
    match str_of(field, "kind") {
        Some("signature") => Some("a signature field shows in one place: a signer signs once"),
        Some("unknown") => Some("a field of a kind the engine does not model"),
        _ if template_of(form, field).is_empty() => Some("the field shows on no page"),
        _ => None,
    }
}

/// What a repeat would reach (`FormRepeatScope`), the members the plugin reads.
pub struct FormRepeatScope {
    /// The field repeated, as the form has it.
    pub field: Value,
    /// How many new widgets and fields the repeat makes.
    pub count: usize,
}

/// `formRepeatScopeOf({ form, field, pages, pageOf, as })`: the refusals,
/// and the pages that get something, counted without building any of it.
/// `pages` are the document's pages (`{ ref, ... }`); `page_of` gives a page
/// by its ref, for the page the field is repeated from. No limits: a viewer
/// leaves those to the engine.
pub fn form_repeat_scope_of(
    form: RepeatRows<'_>,
    reference: &Value,
    pages: &[Value],
    page_of: &dyn Fn(&Value) -> Option<Value>,
    as_: Option<&str>,
) -> Result<FormRepeatScope, Error> {
    let field =
        form.fields.iter().map(|f| &**f).find(|candidate| field_matches(candidate, reference));
    let Some(field) = field else {
        return Err(Error::engine(
            "NotFound",
            format!("repeat: no form field {}", encode_field_ref_key(reference)?),
        ));
    };
    let as_ = as_.unwrap_or_else(|| form_repeat_default_of(field));
    if let Some(refusal) = form_repeat_refusal_of(form, field) {
        return Err(Error::engine("InvalidArg", format!("repeat: {refusal}"))
            .with("details", json!({ "field": "field" })));
    }
    let template = template_of(form, field);
    let home = get(template[0], "page").cloned().unwrap_or(Value::Null);
    if page_of(&home).is_none() {
        return Err(Error::engine(
            "NotFound",
            format!("repeat: no page {}", crate::value::string_of(get(&home, "objectNumber"))),
        ));
    }
    // As boxes a page the field shows on has it already; as fields only its
    // own page does. Object numbers are compared as numbers, as a `Set` does.
    let key = |n: f64| n.to_bits();
    let mut shown: HashSet<u64> = if as_ == "boxes" {
        items(field, "widgets").iter().filter_map(page_number).map(key).collect()
    } else {
        page_number(template[0]).into_iter().map(key).collect()
    };
    let targets = pages
        .iter()
        .filter_map(|page| get(page, "ref").and_then(|r| get(r, "objectNumber")))
        .filter_map(Value::as_f64)
        .filter(|number| shown.insert(key(*number)))
        .count();
    let per_page = if as_ == "boxes" { template.len() } else { 1 + template.len() };
    Ok(FormRepeatScope { field: field.clone(), count: targets * per_page })
}
