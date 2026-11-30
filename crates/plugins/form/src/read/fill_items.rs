//! `read/fill-items.ts`: the widget projection, what a framework draws for
//! one page's fields. Pure data in page space. Where a widget is and how it
//! looks come from the form's widget rows (`/Rect` and `/MK`), identity,
//! value and behavior from its field. A widget's place is its frame, its
//! quarter turn and the rect it stands in (`WidgetPlace`). Items are JSON in
//! the TypeScript's member order.
//!
//! A widget's `label` is its accessible name. A radio button's names its
//! option too (`Plan: monthly`), and each says where it comes in its group
//! (`inGroup`). A field of a group the app gave a label says whose it is
//! last: `Signature, Dana Smith`; a field anyone fills in says so the same
//! way: `Return by, Anyone`.
//!
//! A field is `yours` while the user fills it in: the session may, the box
//! takes input, and the field still takes a value. The viewer paints only
//! such a box: its tint (`accent`), an edge where it has no border of its
//! own, and its placeholder (`placeholderOf`: the field's own, else its
//! purpose's label). None of it is ever written into the PDF.

use serde_json::{Map, Value, json};

use crate::model::{FieldIndex, PageWidget, PageWidgets, field_key_of};
use crate::read::fields::is_empty;
use crate::services::groups::GroupLook;
use crate::value::{get, items, number, str_of, truthy};

fn widget_of(field: &Value, annot_object_number: f64) -> Option<&Value> {
    items(field, "widgets")
        .iter()
        .find(|w| get(w, "objectNumber").and_then(Value::as_f64) == Some(annot_object_number))
}

/// `radioLabel(group, option)`: a radio button's accessible name, its
/// group's, then the option it stands for.
fn radio_label(group: &str, option: &str) -> String {
    if option.is_empty() { group.to_string() } else { format!("{group}: {option}") }
}

/// `ownedLabel(name, owner)`: a box's accessible name, then whose field it
/// is, when the app says who the group is.
fn owned_label(name: &str, owner: Option<&str>) -> String {
    match owner {
        Some(owner) => format!("{name}, {owner}"),
        None => name.to_string(),
    }
}

/// `showsPlaceholder(field)`: whether a field's box has room for a few
/// words, so it shows a placeholder while it is empty: a text field, a
/// dropdown, a signature field and an image field.
pub fn shows_placeholder(field: &Value) -> bool {
    matches!(str_of(field, "kind"), Some("text" | "combobox" | "signature"))
        || crate::model::is_image_field(field)
}

/// `placeholderOf(field, purposeLabel, marked)`: what a box shows while its
/// field is empty: the field's own placeholder, as written; else the label
/// of its purpose; else nothing. `None` too for a field that holds
/// something, and a kind of field that shows none.
pub fn placeholder_of(field: &Value, purpose_label: Option<&str>, marked: bool) -> Option<String> {
    let text = match get(field, "placeholder") {
        Some(Value::String(own)) => Some(own.clone()),
        Some(Value::Null) | None => purpose_label.map(str::to_string),
        Some(other) if epdf_kernel::is_undefined(other) => purpose_label.map(str::to_string),
        Some(other) => Some(crate::value::string_of(Some(other))),
    }?;
    if !is_empty(field, marked) {
        return None;
    }
    shows_placeholder(field).then_some(text)
}

/// `placeholderAlignOf(field, textAlign)`: where a box's placeholder sits
/// across it: a signature field and an image field centre it, any other
/// keeps its own alignment (`None`: design mode's, which passes none).
pub fn placeholder_align_of(field: &Value, text_align: Option<Value>) -> Option<Value> {
    if str_of(field, "kind") == Some("signature") || crate::model::is_image_field(field) {
        Some(json!("center"))
    } else {
        text_align
    }
}

/// `takesValue(field)`: it holds a value (a push button doesn't, but an
/// image field holds its image), it isn't read-only, nor a signed signature.
pub fn takes_value(field: &Value) -> bool {
    let kind = str_of(field, "kind");
    let signed = kind == Some("signature")
        && get(field, "valueEntry").and_then(|e| str_of(e, "kind")) != Some("none");
    (kind != Some("pushbutton") || crate::model::is_image_field(field))
        && !truthy(get(field, "readOnly"))
        && !signed
}

/// `WidgetDress`: what a box says beside its field and its place, each
/// from the form's services.
#[derive(Clone, Debug, Default)]
pub struct WidgetDress {
    /// A mark is drawn in one of the field's boxes. `None`: the box's own
    /// mark counts.
    pub marked: Option<bool>,
    /// Where a radio button comes among its group's buttons.
    pub in_group: Option<Value>,
    /// Who fills the field in, for people: its group's label, or Anyone's.
    pub owner: Option<String>,
    /// The field's tint, shown while the field is `yours` (`null` for none).
    pub tint: Option<Value>,
    /// The label of the field's purpose.
    pub purpose_label: Option<String>,
    /// What the day of signing tells the person whose date it is.
    pub signing_date_hint: Option<String>,
    /// An armed stamp's preview sits in this box: no placeholder under it.
    pub previewed: bool,
}

impl WidgetDress {
    /// A dress as a scripted caller passes it (`{ marked, inGroup, owner,
    /// tint, purposeLabel, signingDateHint, previewed }`).
    pub fn read(value: Option<&Value>) -> WidgetDress {
        let Some(value) = value.filter(|v| v.is_object()) else { return WidgetDress::default() };
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        WidgetDress {
            marked: value.get("marked").and_then(Value::as_bool),
            in_group: value.get("inGroup").filter(|v| !v.is_null()).cloned(),
            owner: text("owner"),
            tint: value.get("tint").filter(|v| !v.is_null()).cloned(),
            purpose_label: text("purposeLabel"),
            signing_date_hint: text("signingDateHint"),
            previewed: value.get("previewed") == Some(&Value::Bool(true)),
        }
    }
}

/// A field's name as people read it: its tooltip, else its full name.
fn shown_name(field: &Value) -> String {
    match get(field, "alternateName").filter(|n| !n.is_null()).or_else(|| get(field, "name")) {
        Some(Value::String(name)) => name.clone(),
        Some(other) => crate::value::string_of(Some(other)),
        None => "undefined".into(),
    }
}

/// `projectWidget(field, annotObjectNumber, widget, fillable, canFill,
/// dress)`: `fillable`, people fill the field in by hand, which the box is
/// `disabled` and not `yours` without; `canFill`, the session's permission
/// and no lock on the field; `dress`, what the box shows beside its field.
pub fn project_widget(
    field: &Value,
    annot_object_number: f64,
    widget: &PageWidget,
    fillable: bool,
    can_fill: bool,
    dress: &WidgetDress,
) -> Option<Value> {
    let owner = dress.owner.as_deref();
    let in_group = dress.in_group.clone();
    let marked = dress.marked.unwrap_or_else(|| widget.marked());
    // `fillable` holds `canFill`: the session may fill it in, and people do by hand.
    let yours = fillable && takes_value(field);
    let or_undefined = |key: &str| get(field, key).cloned().unwrap_or_else(epdf_kernel::undefined);
    let mut item = Map::new();
    let mut put = |key: &str, value: Value| {
        item.insert(key.to_string(), value);
    };
    put("key", json!(field_key_of(field)));
    put("fieldRef", get(field, "ref").cloned().unwrap_or(Value::Null));
    put("annotObjectNumber", number(annot_object_number));
    put(
        "annotationRef",
        widget_of(field, annot_object_number)
            .and_then(|w| get(w, "ref").filter(|r| !r.is_null()).cloned())
            .unwrap_or(Value::Null),
    );
    put("ref", widget.reference.clone());
    put("groupId", get(field, "groupId").cloned().unwrap_or(Value::Null));
    put("assignment", or_undefined("assignment"));
    put("canFill", json!(can_fill));
    put("yours", json!(yours));
    put("required", get(field, "required").cloned().unwrap_or(Value::Null));
    put("empty", json!(is_empty(field, marked)));
    put("purpose", or_undefined("purpose"));
    put(
        "format",
        if matches!(str_of(field, "kind"), Some("text" | "combobox")) {
            or_undefined("format")
        } else {
            Value::Null
        },
    );
    put(
        "placeholder",
        if yours && !dress.previewed {
            placeholder_of(field, dress.purpose_label.as_deref(), marked)
                .map_or(Value::Null, Value::String)
        } else {
            Value::Null
        },
    );
    put(
        "placeholderAlign",
        placeholder_align_of(field, widget.look.get("textAlign").cloned())
            .unwrap_or_else(epdf_kernel::undefined),
    );
    put(
        "hint",
        if can_fill && str_of(field, "purpose") == Some("date-signed") {
            dress.signing_date_hint.clone().map_or(Value::Null, Value::String)
        } else {
            Value::Null
        },
    );
    put("accent", if yours { dress.tint.clone().unwrap_or(Value::Null) } else { Value::Null });
    put("box", widget.place.bx.clone());
    put("rotation", widget.place.rotation.clone());
    put("rect", widget.place.rect.clone());
    put("look", widget.look.clone());
    put("disabled", json!(truthy(get(field, "readOnly")) || !fillable));
    put("label", json!(owned_label(&shown_name(field), owner)));
    let member = |key: &str| get(field, key).cloned().unwrap_or(Value::Null);
    match str_of(field, "kind") {
        Some("text") => {
            put("control", json!("text"));
            put("value", member("value"));
            put("multiline", member("multiline"));
            put("password", member("password"));
            put("maxLength", member("maxLength"));
            put("comb", member("comb"));
        }
        Some("checkbox") => {
            let toggle = widget_of(field, annot_object_number);
            put("control", json!("toggle"));
            put("kind", json!("checkbox"));
            put("checked", member("checked"));
            put(
                "exportValue",
                match toggle {
                    Some(t) if t.get("exportValue").is_some() => member_of(t, "exportValue"),
                    _ => member("exportValue"),
                },
            );
        }
        Some("radio") => {
            let toggle = widget_of(field, annot_object_number);
            let export_value = match toggle {
                Some(t) if t.get("exportValue").is_some() => member_of(t, "exportValue"),
                _ => json!(""),
            };
            let option = crate::value::string_of(Some(&export_value));
            put("label", json!(owned_label(&radio_label(&shown_name(field), &option), owner)));
            put("control", json!("toggle"));
            put("kind", json!("radio"));
            put(
                "checked",
                match toggle {
                    Some(t) if t.get("checked").is_some() => member_of(t, "checked"),
                    _ => json!(false),
                },
            );
            put("exportValue", export_value);
            put("inGroup", in_group.unwrap_or(Value::Null));
        }
        Some("combobox") => {
            let value = member("value");
            put("control", json!("choice"));
            put("kind", json!("combo"));
            put("edit", member("edit"));
            put("multi", json!(false));
            put("options", member("options"));
            put("selected", if value == json!("") { json!([]) } else { json!([value]) });
        }
        Some("listbox") => {
            put("control", json!("choice"));
            put("kind", json!("list"));
            put("edit", json!(false));
            put("multi", member("multiSelect"));
            put("options", member("options"));
            put("selected", member("selectedValues"));
        }
        Some("pushbutton") if crate::model::is_image_field(field) => {
            put("control", json!("image"));
            put("hasImage", member("hasImage"));
        }
        Some("pushbutton") => put("control", json!("button")),
        Some("signature") => {
            put("control", json!("signature"));
            let kind = get(field, "valueEntry").and_then(|e| str_of(e, "kind"));
            put("signed", json!(kind != Some("none")));
        }
        _ => return None,
    }
    Some(Value::Object(item))
}

fn member_of(v: &Value, key: &str) -> Value {
    v.get(key).cloned().unwrap_or(Value::Null)
}

/// `WidgetDressSources`: where each box's dress comes from, each asked per
/// field or widget.
#[derive(Default)]
pub struct WidgetDressSources<'a> {
    /// Where a radio button comes among its group's buttons, by its widget's
    /// object number.
    pub group_position_of: Option<&'a dyn Fn(f64) -> Option<Value>>,
    /// How a group shows: its label.
    pub group_look_of: Option<&'a dyn Fn(&str) -> Option<GroupLook>>,
    /// A field's tint, by who fills it in.
    pub tint_of: Option<&'a dyn Fn(&Value) -> Value>,
    /// What a field anyone fills in reads as after its name.
    pub anyone_label: Option<String>,
    /// The label of a purpose.
    pub purpose_label_of: Option<&'a dyn Fn(Option<&str>) -> Option<String>>,
    /// What the day of signing tells the person whose date it is.
    pub signing_date_hint: Option<String>,
    /// The widget an armed stamp's preview sits in on this page.
    pub previewed_widget: Option<f64>,
}

/// `ownerOf(field, sources)`: who fills a field in, for people: its group's
/// label, or Anyone's.
fn owner_of(field: &Value, sources: &WidgetDressSources) -> Option<String> {
    let assignment = get(field, "assignment");
    match assignment.and_then(|a| str_of(a, "kind")) {
        Some("group") => {
            let group = assignment.and_then(|a| str_of(a, "groupId")).unwrap_or("");
            sources.group_look_of.and_then(|look_of| look_of(group)).and_then(|look| look.label)
        }
        Some("anyone") => sources.anyone_label.clone(),
        _ => None,
    }
}

/// `fillItems(index, pageObjectNumber, widgets, mayFillByHand, mayFill,
/// sources)`: each widget disabled when people don't fill its field in by
/// hand, each saying whether the session may fill it in (its permissions,
/// and no lock on the field), and each dressed from `sources`.
pub fn fill_items(
    index: &FieldIndex,
    page: f64,
    widgets: Option<&PageWidgets>,
    may_fill_by_hand: &dyn Fn(&Value) -> bool,
    may_fill: &dyn Fn(&Value) -> bool,
    sources: &WidgetDressSources,
) -> Vec<Value> {
    let (Some(_), Some(widgets)) = (&index.snapshot, widgets) else { return Vec::new() };
    let mut out = Vec::new();
    for field in index.fields() {
        for widget in items(field, "widgets") {
            let on_page =
                get(widget, "page").and_then(|p| get(p, "objectNumber")).and_then(Value::as_f64)
                    == Some(page);
            if !on_page {
                continue;
            }
            let n = get(widget, "objectNumber").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let Some(placed) = widgets.get(&crate::value::number_key(n)) else { continue };
            let dress = WidgetDress {
                // The field's boxes on every page: a mark on another page fills the field in too.
                marked: Some(crate::model::holds_mark(index, field)),
                in_group: sources.group_position_of.and_then(|of| of(n)),
                owner: owner_of(field, sources),
                tint: sources.tint_of.map(|of| of(field)),
                purpose_label: sources
                    .purpose_label_of
                    .and_then(|of| of(get(field, "purpose").and_then(Value::as_str))),
                signing_date_hint: sources.signing_date_hint.clone(),
                previewed: sources.previewed_widget == Some(n),
            };
            if let Some(item) =
                project_widget(field, n, placed, may_fill_by_hand(field), may_fill(field), &dress)
            {
                out.push(item);
            }
        }
    }
    out
}
