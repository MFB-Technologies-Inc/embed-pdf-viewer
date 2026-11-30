//! `tools/definitions.ts`: the form-tool table, the one source of truth for
//! the palette. The tools live in the annotation registry when that plugin
//! is present, but the commit always goes through `form.create()`: they
//! enable `form-place`, never `annotation-draw`. Every tool places upright:
//! on a page shown turned, its field reads as the author sees the page.
//!
//! A tool can give its fields more than a kind: `field` is what every field
//! it places starts with, such as a purpose or a date format. An app changes
//! a tool or adds its own with the `tools` setting ([`resolve_form_tools`]).
//!
//! The built-in tools are two families, each with one rule, told apart by
//! their ids:
//!
//! - form tools, `form-…`, make a form. The field is part of the document:
//!   a box of its own (`FIELD_CHROME`), and not required.
//! - signing tools, `signer-…`, prepare a document for signing. The
//!   document has its own lines, so the field has no border and no
//!   background of its own (`SIGNING_CHROME`): the viewer's paint shows it,
//!   and the PDF draws nothing for an empty one. It has a purpose and is
//!   required, but for the day of signing, which is written for the signer.

use std::sync::LazyLock;

use epdf_kernel::Error;
use indexmap::IndexMap;
use serde_json::{Map, Value, json};

/// `FormToolDefinition`.
#[derive(Clone, Debug, PartialEq)]
pub struct FormToolDefinition {
    pub id: String,
    /// The field kind the tool places.
    pub field_kind: String,
    /// The client kind the annotation registry routes on.
    pub visual_kind: String,
    /// What a bare click places.
    pub click_create: (f64, f64),
    /// Place the field as the author sees the page: on a page shown turned,
    /// its contents are turned to read upright there (a quarter turn,
    /// `/MK /R`). With the annotation plugin, the tool registered there
    /// decides; this is its value without it.
    pub upright: bool,
    /// Seed drawing defaults: the widget's appearance fields.
    pub defaults: Value,
    pub cursor: String,
    /// What every field the tool places starts with, over what its kind
    /// starts with: a purpose, a placeholder, a format, a flag. `None`, the
    /// field has its kind's own start.
    pub field: Option<Value>,
}

impl FormToolDefinition {
    /// The tool as the TypeScript object prints.
    pub fn to_json(&self) -> Value {
        let mut out = Map::new();
        out.insert("id".into(), json!(self.id));
        out.insert("fieldKind".into(), json!(self.field_kind));
        out.insert("visualKind".into(), json!(self.visual_kind));
        out.insert("clickCreate".into(), self.click_create_json());
        out.insert("upright".into(), json!(self.upright));
        out.insert("defaults".into(), self.defaults.clone());
        out.insert("cursor".into(), json!(self.cursor));
        if let Some(field) = &self.field {
            out.insert("field".into(), field.clone());
        }
        Value::Object(out)
    }

    /// `clickCreate`: `{ width, height }`.
    pub fn click_create_json(&self) -> Value {
        json!({
            "width": crate::value::number(self.click_create.0),
            "height": crate::value::number(self.click_create.1),
        })
    }

    /// `tool.field?.purpose`.
    pub fn purpose(&self) -> Option<&str> {
        self.field.as_ref().and_then(|f| f.get("purpose")).and_then(Value::as_str)
    }
}

/// `FORM_DESIGN_TAG`: the tag of the form's design tools (`form-edit` and
/// every field tool): while the active tool carries it, the form lends its
/// widgets to the annotation plugin (`services/design.rs`).
pub const FORM_DESIGN_TAG: &str = "form-design";

/// `PLACE_TAGS`: a field tool places fields (`form-place`), keeps widgets
/// editable right after placement (`annotation-edit`), and is design mode
/// ([`FORM_DESIGN_TAG`]).
pub const PLACE_TAGS: [&str; 3] = ["form-place", "annotation-edit", FORM_DESIGN_TAG];

/// `FIELD_CHROME`: a form tool's field, a box of its own.
fn chrome(interior: &str, font_size: bool) -> Value {
    let mut chrome = json!({ "interiorColor": interior, "color": "#6b7280", "strokeWidth": 1 });
    if font_size {
        chrome["fontSize"] = json!(12);
    }
    chrome
}

/// `SIGNING_CHROME`: a signing tool's field: no border and no background of
/// its own, each said as `null`.
fn signing_chrome() -> Value {
    json!({ "color": null, "interiorColor": null })
}

fn tool(
    id: &str,
    field_kind: &str,
    visual_kind: &str,
    click_create: (f64, f64),
    defaults: Value,
    field: Option<Value>,
) -> FormToolDefinition {
    FormToolDefinition {
        id: id.into(),
        field_kind: field_kind.into(),
        visual_kind: visual_kind.into(),
        click_create,
        upright: true,
        defaults,
        cursor: "crosshair".into(),
        field,
    }
}

/// `{ ...defaults, member: value }`.
fn with(defaults: Value, key: &str, value: Value) -> Value {
    let mut out = defaults.as_object().cloned().unwrap_or_default();
    out.insert(key.into(), value);
    Value::Object(out)
}

/// `signerValueTool(purpose)`: the text field `form-text` places, with the
/// purpose, required, and a signing field's look.
fn signer_value_tool(purpose: &str) -> FormToolDefinition {
    tool(
        &format!("signer-{purpose}"),
        "text",
        "widget-text",
        (160.0, 24.0),
        with(signing_chrome(), "fontSize", json!(12)),
        Some(json!({ "purpose": purpose, "required": true })),
    )
}

/// `FORM_TOOLS`.
pub static FORM_TOOLS: LazyLock<Vec<FormToolDefinition>> = LazyLock::new(|| {
    let mut date_signed = signer_value_tool("date-signed");
    date_signed.click_create = (100.0, 24.0);
    date_signed.field = Some(json!({
        "purpose": "date-signed",
        "format": { "kind": "date", "pattern": "yyyy-mm-dd" },
        "readOnly": true,
    }));
    vec![
        tool("form-text", "text", "widget-text", (160.0, 24.0), chrome("#ffffff", true), None),
        tool(
            "form-checkbox",
            "checkbox",
            "widget-toggle",
            (18.0, 18.0),
            chrome("#ffffff", false),
            None,
        ),
        // Round, as the engine draws a radio button: its ghost and its placement too.
        tool("form-radio", "radio", "widget-radio", (18.0, 18.0), chrome("#ffffff", false), None),
        tool(
            "form-combobox",
            "combobox",
            "widget-choice",
            (140.0, 24.0),
            chrome("#ffffff", true),
            None,
        ),
        tool(
            "form-listbox",
            "listbox",
            "widget-choice",
            (140.0, 72.0),
            chrome("#ffffff", true),
            None,
        ),
        // A push button: its caption is its text; what it does is its actions.
        tool(
            "form-button",
            "pushbutton",
            "widget-button",
            (100.0, 28.0),
            chrome("#e5e7eb", true),
            None,
        ),
        // A signature field: the bare widget box; the signing act (the
        // signature plugin) draws the mark into it later. It says what it's
        // for, so an empty one shows "Signature".
        tool(
            "form-signature",
            "signature",
            "widget-box",
            (160.0, 48.0),
            chrome("#ffffff", false),
            Some(json!({ "purpose": "signature" })),
        ),
        // An image field, as Acrobat's Image field tool makes one: a push
        // button that takes an image and shows it alone.
        tool(
            "form-image",
            "pushbutton",
            "widget-button",
            (120.0, 90.0),
            with(chrome("#ffffff", false), "layout", json!("image")),
            Some(json!({ "takesImage": true })),
        ),
        // ── Signing tools: the tool's id is `signer-` and its field's purpose ──
        tool(
            "signer-signature",
            "signature",
            "widget-box",
            (160.0, 48.0),
            signing_chrome(),
            Some(json!({ "purpose": "signature", "required": true })),
        ),
        // The person's initials: an image field, as `form-image` places one.
        tool(
            "signer-initials",
            "pushbutton",
            "widget-button",
            (72.0, 36.0),
            with(signing_chrome(), "layout", json!("image")),
            Some(json!({ "takesImage": true, "purpose": "initials", "required": true })),
        ),
        // The day of signing is written for the signer, not typed: a
        // read-only date field. It is the one signing field that isn't
        // required.
        date_signed,
        // The values a person fills in, which `prefill()` writes from the
        // session's identity.
        signer_value_tool("name"),
        signer_value_tool("email"),
        signer_value_tool("organization"),
        signer_value_tool("organization-title"),
    ]
});

/// `FORM_TOOL_BY_ID.get(id)`.
pub fn form_tool_by_id(id: &str) -> Option<&'static FormToolDefinition> {
    FORM_TOOLS.iter().find(|t| t.id == id)
}

/// The field tools a document has, by id, in order.
pub type FormTools = IndexMap<String, FormToolDefinition>;

/// `checkField(tool)`: refuse a tool whose `field` names a purpose, a
/// placeholder, a format or `takesImage` no field of its kind can have,
/// with the engine's own reason.
fn check_field(tool: &FormToolDefinition) -> Result<(), Error> {
    let Some(field) = &tool.field else { return Ok(()) };
    let checked = (|| -> Result<(), Error> {
        if let Some(purpose) = field.get("purpose") {
            crate::engine::format::checked_purpose(Some(purpose))?;
        }
        if let Some(placeholder) = field.get("placeholder") {
            crate::engine::format::checked_placeholder(Some(placeholder))?;
        }
        let format = json!({ "format": field.get("format").cloned().unwrap_or_else(epdf_kernel::undefined) });
        crate::engine::format::format_write_of(&format, &tool.field_kind)?;
        crate::engine::takes_image_write_of(field, &tool.field_kind)?;
        Ok(())
    })();
    checked.map_err(|error| {
        let reason = error.message.clone();
        Error::new(format!("[form] tool '{}': {reason}", tool.id))
    })
}

/// `{ ...base, ...entry }`, member by member.
fn merged(base: Option<&Value>, entry: Option<&Value>) -> Value {
    let mut out = base.and_then(Value::as_object).cloned().unwrap_or_default();
    for (key, value) in entry.and_then(Value::as_object).into_iter().flatten() {
        if epdf_kernel::is_undefined(value) {
            continue;
        }
        out.insert(key.clone(), value.clone());
    }
    Value::Object(out)
}

/// `resolveFormTools(entries)`: [`FORM_TOOLS`], then the app's `entries`,
/// each applied in order. An entry with `extends` is a new tool that starts
/// from a copy of the tool it names, listed before it; an entry without it
/// changes the tool that has its id. `field` and `defaults` go over the
/// tool's member by member, `clickCreate` whole. Throws for an entry that
/// names no tool, for one that `extends` under the id of a tool there is,
/// and for a `field` a field of the tool's kind can't have.
pub fn resolve_form_tools(entries: &[Value]) -> Result<FormTools, Error> {
    let mut tools: FormTools = FORM_TOOLS.iter().map(|t| (t.id.clone(), t.clone())).collect();
    for entry in entries {
        let id = crate::value::string_of(entry.get("id"));
        let extends = entry.get("extends").and_then(Value::as_str);
        let Some(base) = tools.get(extends.unwrap_or(&id)).cloned() else {
            return Err(Error::new(match extends {
                None => {
                    format!("[form] tool '{id}' is not a field tool: give it `extends` to add one")
                }
                Some(extends) => format!(
                    "[form] tool '{id}' extends '{extends}', which isn't a field tool listed before it"
                ),
            }));
        };
        if let Some(extends) = extends
            && tools.contains_key(&id)
        {
            return Err(Error::new(format!(
                "[form] tool '{id}' extends '{extends}', but '{id}' is a field tool already: leave `extends` out to change it, or give the new tool another id"
            )));
        }
        let entry_field = entry.get("field").filter(|f| !epdf_kernel::is_undefined(f));
        let field = (base.field.is_some() || entry_field.is_some())
            .then(|| merged(base.field.as_ref(), entry_field));
        let click_create = match entry.get("clickCreate").filter(|c| c.is_object()) {
            Some(click) => (
                click.get("width").and_then(Value::as_f64).unwrap_or(f64::NAN),
                click.get("height").and_then(Value::as_f64).unwrap_or(f64::NAN),
            ),
            None => base.click_create,
        };
        let tool = FormToolDefinition {
            id: id.clone(),
            defaults: merged(Some(&base.defaults), entry.get("defaults")),
            click_create,
            field,
            ..base
        };
        check_field(&tool)?;
        tools.insert(id, tool);
    }
    Ok(tools)
}
