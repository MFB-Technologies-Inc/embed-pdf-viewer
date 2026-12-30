//! The form plugin through uniffi: typed records read from the plugin's
//! JSON, one handle, one event enum. Every method hops to the kernel thread
//! through `KernelBound`.
//!
//! Migrated by hand in Task 13.18 to the current plugin; compiled and
//! tested since Task 13.33. Refs are written in the engine's current
//! spelling (`objectNumber`).
//!
//! Not exported: the actions plugin's seams (`resetFormAction`,
//! `resolveSubmitDataset`, `commitScriptFormEffects`, `focusForScript`),
//! which the plugin wires itself, and the painter reads (`getWidgetPainting`,
//! `getTextEditorLayout`, `listShownWidgets`), which a native layer reaches
//! once a host types the scene. Removed with the TypeScript: `setText`,
//! `setChecked`, `setChoice`, `resetAll`, `attachWidget` (now `add_widget`),
//! `detachWidget` (now `remove_widget`), `exportData` and `importData` (now
//! `export` and `import`, with bundles), `getFillItem`, and `flags.raw`.

use std::sync::Arc;

use epdf_ffi::{
    AnnotationRef, CancelToken, FormFieldFamily, FormFieldRef, KernelBound, KernelPost, PageRef,
    PluginErrorInfo, Point, RecordAccent, Rect, RegistrationHandle, ResourceStatus, Subscription,
    ViewerError,
};
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::{Error, Unsubscribe};
use epdf_plugin_actions::ffi::ports::{FormSubmissionEntry, submission_entries};
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use serde_json::{Map, Value, json};

use crate::FormCapability;

fn decode<T: DeserializeOwned>(value: Value) -> Result<T, Error> {
    serde_json::from_value(value).map_err(decode_error)
}

/// [`decode`] of a value read in place, not copied first.
fn decode_ref<T: DeserializeOwned>(value: &Value) -> Result<T, Error> {
    T::deserialize(value).map_err(decode_error)
}

fn decode_error(e: serde_json::Error) -> Error {
    Error::named("InvalidState", format!("[form] a value does not decode: {e}"))
        .with("code", "invalid-state")
}

fn invalid_state(message: String) -> Error {
    Error::named("InvalidState", message).with("code", "invalid-state")
}

fn open(cap: &FormCapability) -> Result<&FormCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(plugin_error(
            code::INSTANCE_CLOSED,
            "form",
            "the document this capability belongs to is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}

// ── refs, in the engine's current spelling ─────────────────────────────────

fn page_json(page: PageRef) -> Value {
    json!({ "kind": "objectNumber", "objectNumber": page.page_object_number })
}

/// A whole number the plugin wrote, as JavaScript numbers are (`101` or
/// `101.0`), that fits a `u32`.
fn whole(value: Option<&Value>) -> Option<u32> {
    value
        .and_then(Value::as_f64)
        .filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= f64::from(u32::MAX))
        .map(|n| n as u32)
}

fn page_of(value: &Value) -> Result<PageRef, Error> {
    let n = whole(value.get("objectNumber"))
        .ok_or_else(|| invalid_state(format!("[form] not a page ref: {value}")))?;
    Ok(PageRef { page_object_number: n })
}

fn field_ref_json(reference: &FormFieldRef) -> Value {
    match reference {
        FormFieldRef::ObjectNumber { field_object_number } => {
            json!({ "kind": "objectNumber", "objectNumber": field_object_number })
        }
        FormFieldRef::Fqn { name } => json!({ "kind": "fqn", "name": name }),
    }
}

fn field_ref_of(value: &Value) -> Result<FormFieldRef, Error> {
    match value.get("kind").and_then(Value::as_str) {
        Some("objectNumber") => Ok(FormFieldRef::ObjectNumber {
            field_object_number: whole(value.get("objectNumber")).unwrap_or(0),
        }),
        Some("fqn") => Ok(FormFieldRef::Fqn {
            name: value.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
        }),
        _ => Err(invalid_state(format!("[form] not a field ref: {value}"))),
    }
}

fn annotation_ref_json(reference: &AnnotationRef) -> Value {
    reference.to_json()
}

fn annotation_ref_of(value: &Value) -> Result<Option<AnnotationRef>, Error> {
    if value.is_null() {
        return Ok(None);
    }
    AnnotationRef::from_json(value).map(Some)
}

fn rect_of(value: &Value) -> Rect {
    let n = |k: &str| value.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    Rect { x: n("x"), y: n("y"), width: n("width"), height: n("height") }
}

fn rect_json(rect: Rect) -> Value {
    json!({ "x": rect.x, "y": rect.y, "width": rect.width, "height": rect.height })
}

// ── config ───────────────────────────────────────────────────────────────────

/// How the form checks the values people enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormValidation {
    /// Run the document's keystroke, validate, calculate and format scripts
    /// (needs the actions plugin with scripting on).
    Scripts,
    /// Accept every value.
    None,
}

/// What the app registers over the defaults (`FormConfig`).
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormConfig {
    /// `None` is `Scripts`.
    #[uniffi(default = None)]
    pub validation: Option<FormValidation>,
}

impl From<FormConfig> for Option<Value> {
    fn from(c: FormConfig) -> Self {
        let validation = c.validation?;
        Some(json!({ "validation": match validation {
            FormValidation::Scripts => "scripts",
            FormValidation::None => "none",
        } }))
    }
}

// ── fields ───────────────────────────────────────────────────────────────────

/// What kind of form the document has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FormKind {
    /// No form.
    None,
    /// An AcroForm, the standard PDF form.
    Acroform,
    /// An XFA form.
    Xfa,
}

/// A checkbox or radio widget's state.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormToggleWidget {
    /// The widget's on-state name: the appearance it shows while checked.
    pub on_state: String,
    /// What the form data holds while it's checked: what `set_value` takes.
    pub export_value: String,
    /// Whether this widget is checked.
    pub checked: bool,
}

/// One widget of a field: a box where the field shows on a page.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormWidget {
    /// `None` for a widget on no page, or stored as a direct object.
    pub annotation_ref: Option<AnnotationRef>,
    /// The widget annotation's object number.
    pub object_number: u32,
    /// The page it's on. Absent when no page lists it.
    pub page: Option<PageRef>,
    /// The checkbox or radio state. Absent for every other family.
    pub toggle: Option<FormToggleWidget>,
}

/// One option of a dropdown or a list.
#[derive(Clone, Debug, PartialEq, Deserialize, uniffi::Record)]
pub struct FormChoiceOption {
    /// What the option shows.
    pub label: String,
    /// The value the form data holds when it's chosen.
    pub value: String,
    /// Whether it's chosen now.
    #[serde(default)]
    pub selected: bool,
}

/// The family-specific half of a field.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormFieldDetail {
    /// A text field.
    Text {
        /// The text.
        value: String,
        /// The text a reset puts back.
        default_value: String,
        /// The most characters it takes. Absent for no limit.
        max_length: Option<u32>,
        /// Whether it takes several lines.
        multiline: bool,
        /// Whether it hides what's typed.
        password: bool,
        /// Whether it spreads its characters over `maxLength` equal cells.
        comb: bool,
    },
    /// `has_values_list` when the field names its values in a list (`/Opt`)
    /// rather than by its buttons' on-states.
    Checkbox {
        /// Whether it's checked.
        checked: bool,
        /// The value the form data holds while it's checked.
        export_value: String,
        /// `true` when the field names its values in a list.
        has_values_list: bool,
    },
    /// `has_values_list` as for a checkbox.
    Radio {
        /// The chosen button's export value.
        value: String,
        /// Whether buttons that share an export value turn on and off together.
        radios_in_unison: bool,
        /// Whether one button must stay chosen: a click on the chosen one doesn't clear it.
        no_toggle_to_off: bool,
        /// `true` when the field names its values in a list.
        has_values_list: bool,
    },
    /// A dropdown.
    Combobox {
        /// The chosen value.
        value: String,
        /// The value a reset puts back.
        default_value: String,
        /// Whether people may type a value of their own.
        edit: bool,
        /// The options.
        options: Vec<FormChoiceOption>,
    },
    /// A list box.
    Listbox {
        /// The chosen values.
        selected_values: Vec<String>,
        /// Whether several may be chosen.
        multi_select: bool,
        /// The options.
        options: Vec<FormChoiceOption>,
    },
    /// A push button; `has_image` when it holds a picture
    /// (`set_button_image` puts one in or takes it out); `takes_image` when
    /// it is an image field, whose press asks for a picture (Acrobat's
    /// import-icon script, #1177).
    Pushbutton {
        /// Whether it holds a picture.
        has_image: bool,
        /// Whether it's an image field, whose press asks for a picture.
        takes_image: bool,
    },
    /// A signature field.
    Signature {
        /// Whether it holds a signature.
        signed: bool,
    },
    /// A field of a type EmbedPDF doesn't read.
    Unknown {
        /// The raw value as the document stores it.
        raw_value: String,
    },
}

/// How a push button's widget lays out its caption and its picture
/// (`WidgetLayout`, `/MK /TP`): the seven layouts of ISO 32000-2 Table 192.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormWidgetLayout {
    /// The caption alone.
    Caption,
    /// The picture alone.
    Image,
    /// The caption below the picture.
    CaptionBelow,
    /// The caption above the picture.
    CaptionAbove,
    /// The caption to the right of the picture.
    CaptionRight,
    /// The caption to the left of the picture.
    CaptionLeft,
    /// The caption over the picture.
    CaptionOver,
}

impl FormWidgetLayout {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            FormWidgetLayout::Caption => "caption",
            FormWidgetLayout::Image => "image",
            FormWidgetLayout::CaptionBelow => "caption-below",
            FormWidgetLayout::CaptionAbove => "caption-above",
            FormWidgetLayout::CaptionRight => "caption-right",
            FormWidgetLayout::CaptionLeft => "caption-left",
            FormWidgetLayout::CaptionOver => "caption-over",
        }
    }

    /// A row's layout; `None` for none (every widget but a push button's)
    /// and for a name outside the seven.
    pub(crate) fn from_json(value: Option<&Value>) -> Option<Self> {
        Some(match value?.as_str()? {
            "caption" => FormWidgetLayout::Caption,
            "image" => FormWidgetLayout::Image,
            "caption-below" => FormWidgetLayout::CaptionBelow,
            "caption-above" => FormWidgetLayout::CaptionAbove,
            "caption-right" => FormWidgetLayout::CaptionRight,
            "caption-left" => FormWidgetLayout::CaptionLeft,
            "caption-over" => FormWidgetLayout::CaptionOver,
            _ => return None,
        })
    }
}

/// A text field's or a dropdown's format (`FormFieldFormat`): a date or a
/// time with its pattern, or `Other` for any other format script. A write
/// takes a date or a time; `Other` is read, never written, and a write of it
/// is refused with `invalid-input`.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormFieldFormat {
    /// A date pattern such as `yyyy-mm-dd`.
    Date { pattern: String },
    /// A time pattern such as `HH:MM`.
    Time { pattern: String },
    /// A format script that is neither.
    Other,
}

impl FormFieldFormat {
    fn to_json(&self) -> Value {
        match self {
            FormFieldFormat::Date { pattern } => json!({ "kind": "date", "pattern": pattern }),
            FormFieldFormat::Time { pattern } => json!({ "kind": "time", "pattern": pattern }),
            FormFieldFormat::Other => json!({ "kind": "other" }),
        }
    }

    /// A read's format; a kind this side doesn't know reads as `Other`, as
    /// the engine reads it.
    fn from_json(value: &Value) -> Option<Self> {
        if value.is_null() {
            return None;
        }
        let pattern = || value.get("pattern").and_then(Value::as_str).unwrap_or_default().into();
        Some(match value.get("kind").and_then(Value::as_str) {
            Some("date") => FormFieldFormat::Date { pattern: pattern() },
            Some("time") => FormFieldFormat::Time { pattern: pattern() },
            _ => FormFieldFormat::Other,
        })
    }
}

/// Who fills a field in (`FieldAssignment`, #1166): one group's signers,
/// every signer (initials and a date beside each signature), or no one in
/// particular. Stored as `/GroupID` and `/ForAnyone`; `group_id` reads the
/// same for the last two.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormFieldAssignment {
    /// The signers of one group.
    Group { group_id: String },
    /// Everyone who may fill in some field: each signer, and the sender.
    Anyone,
    /// Only those who may fill in every field: the sender.
    Unassigned,
}

impl FormFieldAssignment {
    pub(crate) fn to_json(&self) -> Value {
        match self {
            FormFieldAssignment::Group { group_id } => {
                json!({ "kind": "group", "groupId": group_id })
            }
            FormFieldAssignment::Anyone => json!({ "kind": "anyone" }),
            FormFieldAssignment::Unassigned => json!({ "kind": "unassigned" }),
        }
    }

    /// A read's assignment; what is none of the three (absent, `null`, a
    /// group without its id) reads as `Unassigned`, as a field in no group.
    pub(crate) fn from_json(value: Option<&Value>) -> Self {
        let value = value.unwrap_or(&Value::Null);
        match value.get("kind").and_then(Value::as_str) {
            Some("anyone") => FormFieldAssignment::Anyone,
            Some("group") => match value.get("groupId").and_then(Value::as_str) {
                Some(group_id) => FormFieldAssignment::Group { group_id: group_id.into() },
                None => FormFieldAssignment::Unassigned,
            },
            _ => FormFieldAssignment::Unassigned,
        }
    }
}

/// Which lock of a signature covers a field (`FieldSignatureLock.source`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormFieldLockSource {
    /// The signature's FieldMDP lock.
    FieldMdp,
    /// The `/Lock` of the field it signed.
    Lock,
}

/// The signed signature that locked a field (`FieldSignatureLock`, #1168):
/// a fill is refused under the `protect` policy, a sign always.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FormFieldSignatureLock {
    /// The signature's `index` in the signature plugin's list.
    pub signature_index: u32,
    /// Which lock covers it.
    pub source: FormFieldLockSource,
}

impl FormFieldSignatureLock {
    fn from_json(value: &Value) -> Option<Self> {
        let source = match value.get("source")?.as_str()? {
            "fieldmdp" => FormFieldLockSource::FieldMdp,
            "lock" => FormFieldLockSource::Lock,
            _ => return None,
        };
        Some(FormFieldSignatureLock {
            signature_index: whole(value.get("signatureIndex"))?,
            source,
        })
    }
}

/// One form field.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormField {
    /// The field's ref.
    pub field_ref: FormFieldRef,
    /// The fully qualified name, such as `billing.name`.
    pub name: String,
    /// What kind of field it is.
    pub family: FormFieldFamily,
    /// `true` when the field was found only through a page's `/Annots`.
    pub recovered: bool,
    /// Whether people may not change its value.
    pub read_only: bool,
    /// Whether it needs a value before the form is submitted.
    pub required: bool,
    /// Whether a submit leaves it out.
    pub no_export: bool,
    /// `/TU`, the tooltip and accessible name.
    pub alternate_name: Option<String>,
    /// `/TM`, the export name.
    pub mapping_name: Option<String>,
    /// Its group, the shorthand of `assignment`: `None` for anyone and for
    /// no one in particular.
    pub group_id: Option<String>,
    /// Who fills it in: a group, anyone, or no one in particular (#1166).
    pub assignment: FormFieldAssignment,
    /// What the field shows while it is empty, as its author wrote it
    /// (`/Placeholder`, #1173); `None` for none.
    pub placeholder: Option<String>,
    /// The signed signature that locked the field (#1168); `None` while
    /// none did.
    pub locked_by: Option<FormFieldSignatureLock>,
    /// What the value means (`purpose`): `email`, `date-signed`, a name the
    /// app chose; `None` for none.
    pub purpose: Option<String>,
    /// A text field's or a dropdown's format; `None` for none, and for every
    /// other family.
    pub format: Option<FormFieldFormat>,
    /// What the field's family adds: its value, its options and its flags.
    pub detail: FormFieldDetail,
    /// The field's widgets.
    pub widgets: Vec<FormWidget>,
    /// The engine's field record, whole, as JSON: attribution, the value
    /// entries and the actions this record doesn't type.
    pub fields_json: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WidgetDto {
    #[serde(rename = "ref", default)]
    annotation_ref: Value,
    object_number: f64,
    #[serde(default)]
    page: Value,
    #[serde(default)]
    on_state: Option<String>,
    #[serde(default)]
    export_value: Option<String>,
    #[serde(default)]
    checked: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FieldDto {
    #[serde(rename = "ref")]
    field_ref: Value,
    name: String,
    #[serde(rename = "kind")]
    family: String,
    origin: String,
    read_only: bool,
    required: bool,
    no_export: bool,
    #[serde(default)]
    alternate_name: Option<String>,
    #[serde(default)]
    mapping_name: Option<String>,
    #[serde(default)]
    group_id: Option<String>,
    #[serde(default)]
    assignment: Value,
    #[serde(default)]
    placeholder: Option<String>,
    #[serde(default)]
    locked_by: Value,
    #[serde(default)]
    has_image: bool,
    #[serde(default)]
    takes_image: bool,
    #[serde(default)]
    purpose: Option<String>,
    #[serde(default)]
    format: Value,
    #[serde(default)]
    value_entry: Value,
    #[serde(default)]
    widgets: Vec<WidgetDto>,
    #[serde(default)]
    value: Value,
    #[serde(default)]
    default_value: Value,
    #[serde(default)]
    max_length: Option<i64>,
    #[serde(default)]
    multiline: bool,
    #[serde(default)]
    password: bool,
    #[serde(default)]
    comb: bool,
    #[serde(default)]
    checked: bool,
    #[serde(default)]
    export_value: Option<String>,
    #[serde(default)]
    radios_in_unison: bool,
    #[serde(default)]
    no_toggle_to_off: bool,
    #[serde(default)]
    has_values_list: bool,
    #[serde(default)]
    edit: bool,
    #[serde(default)]
    options: Vec<FormChoiceOption>,
    #[serde(default)]
    selected_values: Vec<String>,
    #[serde(default)]
    multi_select: bool,
    #[serde(default)]
    raw_value: Option<String>,
}

impl FormField {
    /// A field row as the plugin answers it. Public for the plugins whose
    /// answers carry the form's fields (the signature plugin's `finish`).
    pub fn from_json(value: &Value) -> Result<Self, Error> {
        let dto: FieldDto = decode_ref(value)?;
        let family = FormFieldFamily::parse(&dto.family);
        let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
        let detail = match family {
            FormFieldFamily::Text => FormFieldDetail::Text {
                value: text(&dto.value),
                default_value: text(&dto.default_value),
                max_length: dto.max_length.and_then(|n| u32::try_from(n).ok()),
                multiline: dto.multiline,
                password: dto.password,
                comb: dto.comb,
            },
            FormFieldFamily::Checkbox => FormFieldDetail::Checkbox {
                checked: dto.checked,
                export_value: dto.export_value.clone().unwrap_or_default(),
                has_values_list: dto.has_values_list,
            },
            FormFieldFamily::Radio => FormFieldDetail::Radio {
                value: text(&dto.value),
                radios_in_unison: dto.radios_in_unison,
                no_toggle_to_off: dto.no_toggle_to_off,
                has_values_list: dto.has_values_list,
            },
            FormFieldFamily::Combobox => FormFieldDetail::Combobox {
                value: text(&dto.value),
                default_value: text(&dto.default_value),
                edit: dto.edit,
                options: dto.options.clone(),
            },
            FormFieldFamily::Listbox => FormFieldDetail::Listbox {
                selected_values: dto.selected_values.clone(),
                multi_select: dto.multi_select,
                options: dto.options.clone(),
            },
            FormFieldFamily::Pushbutton => FormFieldDetail::Pushbutton {
                has_image: dto.has_image,
                takes_image: dto.takes_image,
            },
            FormFieldFamily::Signature => FormFieldDetail::Signature {
                signed: dto.value_entry.get("kind").and_then(Value::as_str) != Some("none"),
            },
            FormFieldFamily::Unknown => {
                FormFieldDetail::Unknown { raw_value: dto.raw_value.clone().unwrap_or_default() }
            }
        };
        let widgets = dto
            .widgets
            .into_iter()
            .map(|w| {
                let toggle = w.on_state.map(|on_state| FormToggleWidget {
                    on_state,
                    export_value: w.export_value.unwrap_or_default(),
                    checked: w.checked.unwrap_or(false),
                });
                Ok(FormWidget {
                    annotation_ref: annotation_ref_of(&w.annotation_ref)?,
                    object_number: w.object_number as u32,
                    page: if w.page.is_null() { None } else { Some(page_of(&w.page)?) },
                    toggle,
                })
            })
            .collect::<Result<_, Error>>()?;
        Ok(FormField {
            field_ref: field_ref_of(&dto.field_ref)?,
            name: dto.name,
            family,
            recovered: dto.origin == "recovered",
            read_only: dto.read_only,
            required: dto.required,
            no_export: dto.no_export,
            alternate_name: dto.alternate_name,
            mapping_name: dto.mapping_name,
            group_id: dto.group_id,
            assignment: FormFieldAssignment::from_json(Some(&dto.assignment)),
            placeholder: dto.placeholder,
            locked_by: FormFieldSignatureLock::from_json(&dto.locked_by),
            purpose: dto.purpose,
            format: FormFieldFormat::from_json(&dto.format),
            detail,
            widgets,
            fields_json: value.to_string(),
        })
    }
}

fn fields_out(list: &[Value]) -> Result<Vec<FormField>, Error> {
    list.iter().map(FormField::from_json).collect()
}

fn optional_field(value: Option<&Value>) -> Result<Option<FormField>, Error> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(v) => FormField::from_json(v).map(Some),
    }
}

/// The whole form, as one read.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormSnapshot {
    /// What kind of form the document has.
    pub form_kind: FormKind,
    /// Whether the document asks the viewer to draw the widgets' appearances. EmbedPDF draws them
    /// on every write either way.
    pub needs_appearances: bool,
    /// Every field.
    pub fields: Vec<FormField>,
    /// `/CO`. `None` keeps a slot naming a field the model lacks.
    pub calculation_order: Vec<Option<FormFieldRef>>,
    /// Every widget's row, as JSON (`WidgetAnnotation[]`).
    pub widgets_json: String,
}

impl FormSnapshot {
    fn from_json(value: &Value) -> Result<Self, Error> {
        // The head is decoded; the lists are only checked to be lists, and
        // are read in place from `value`.
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Dto {
            form_kind: FormKind,
            needs_appearances: bool,
            #[allow(dead_code)]
            fields: Vec<IgnoredAny>,
            #[allow(dead_code)]
            #[serde(default)]
            widgets: Vec<IgnoredAny>,
            #[allow(dead_code)]
            #[serde(default)]
            calculation_order: Vec<IgnoredAny>,
        }
        let dto: Dto = decode_ref(value)?;
        let list =
            |key: &str| value.get(key).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        Ok(FormSnapshot {
            form_kind: dto.form_kind,
            needs_appearances: dto.needs_appearances,
            fields: fields_out(list("fields"))?,
            calculation_order: list("calculationOrder")
                .iter()
                .map(|r| if r.is_null() { Ok(None) } else { field_ref_of(r).map(Some) })
                .collect::<Result<_, Error>>()?,
            widgets_json: serde_json::to_string(list("widgets")).expect("JSON values serialise"),
        })
    }
}

// ── values ───────────────────────────────────────────────────────────────────

/// A value to write (`FormFieldValue`): a text field's text, a radio
/// group's, checkbox's or dropdown's choice by export value (`None` clears
/// it); a checkbox by `Checked`; a list's option values.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormValueInput {
    /// A text value, or a choice by export value. Absent clears the field.
    Value { value: Option<String> },
    /// A checkbox's state.
    Checked { checked: bool },
    /// A list's chosen option values.
    SelectedValues { values: Vec<String> },
}

impl FormValueInput {
    fn to_json(&self) -> Value {
        match self {
            FormValueInput::Value { value } => json!({ "value": value }),
            FormValueInput::Checked { checked } => json!({ "checked": checked }),
            FormValueInput::SelectedValues { values } => json!({ "selectedValues": values }),
        }
    }

    fn from_json(value: &Value) -> Result<Self, Error> {
        if let Some(checked) = value.get("checked") {
            return Ok(FormValueInput::Checked { checked: checked.as_bool().unwrap_or(false) });
        }
        if let Some(values) = value.get("selectedValues") {
            return Ok(FormValueInput::SelectedValues { values: decode(values.clone())? });
        }
        Ok(FormValueInput::Value {
            value: value.get("value").and_then(Value::as_str).map(str::to_string),
        })
    }
}

/// What a value write did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormSetValueStatus {
    /// The value was written.
    Applied,
    /// The field already held the value.
    Unchanged,
    /// The form's own validation refused the value.
    Rejected,
}

/// What `set_value` resolves: the field as it is now, and what the write did.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormSetValueResult {
    /// The field as it is now.
    pub field: FormField,
    /// What the write did.
    pub status: FormSetValueStatus,
}

fn set_value_result(value: &Value) -> Result<FormSetValueResult, ViewerError> {
    let status = match value.get("status").and_then(Value::as_str) {
        Some("applied") => FormSetValueStatus::Applied,
        Some("rejected") => FormSetValueStatus::Rejected,
        _ => FormSetValueStatus::Unchanged,
    };
    Ok(FormSetValueResult {
        field: FormField::from_json(value.get("field").unwrap_or(&Value::Null))?,
        status,
    })
}

/// What a write through the form's scripts did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormCommitStatus {
    /// The value was written.
    Applied,
    /// The field already held the value.
    Unchanged,
    /// The form's own checks refused the value.
    Rejected,
    /// A script failed.
    Failed,
}

impl From<crate::FormCommitStatus> for FormCommitStatus {
    fn from(s: crate::FormCommitStatus) -> Self {
        match s {
            crate::FormCommitStatus::Applied => FormCommitStatus::Applied,
            crate::FormCommitStatus::Unchanged => FormCommitStatus::Unchanged,
            crate::FormCommitStatus::Rejected => FormCommitStatus::Rejected,
            crate::FormCommitStatus::Failed => FormCommitStatus::Failed,
        }
    }
}

/// A write through the document's scripts.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormCommitResult {
    /// What the write did.
    pub status: FormCommitStatus,
    /// Whether the form's scripts ran.
    pub scripted: bool,
    /// What the scripts reported, as messages.
    pub diagnostics: Vec<String>,
    /// The script error, when one failed. Absent otherwise.
    pub error: Option<String>,
}

impl From<crate::FormCommitResult> for FormCommitResult {
    fn from(r: crate::FormCommitResult) -> Self {
        FormCommitResult {
            status: r.status.into(),
            scripted: r.scripted,
            diagnostics: r.diagnostics.into_iter().map(|d| d.message).collect(),
            error: r.error.map(|e| e.message),
        }
    }
}

/// One field a batch couldn't change.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormBatchFailure {
    /// The field. Absent when the entry named no field the form has.
    pub field_ref: Option<FormFieldRef>,
    /// The entry's name when it was addressed by name (`import_values`).
    pub name: Option<String>,
    /// Why it failed.
    pub error: PluginErrorInfo,
}

/// One entry a batch left alone.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormBatchSkip {
    /// The entry's name.
    pub name: String,
    /// Why it was left.
    pub reason: String,
}

/// What a batch did, entry by entry.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormBatchResult {
    /// The fields it changed.
    pub applied: Vec<FormFieldRef>,
    /// The entries it left alone.
    pub skipped: Vec<FormBatchSkip>,
    /// The entries it couldn't apply, and why.
    pub failed: Vec<FormBatchFailure>,
}

fn batch_result(value: &Value) -> Result<FormBatchResult, ViewerError> {
    let list = |key: &str| value.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    let text =
        |v: &Value, key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    Ok(FormBatchResult {
        applied: list("applied").iter().map(field_ref_of).collect::<Result<_, Error>>()?,
        skipped: list("skipped")
            .iter()
            .map(|s| FormBatchSkip { name: text(s, "ref"), reason: text(s, "reason") })
            .collect(),
        failed: list("failed")
            .iter()
            .map(|f| {
                let entry = f.get("ref").unwrap_or(&Value::Null);
                let error = f.get("error").unwrap_or(&Value::Null);
                FormBatchFailure {
                    field_ref: field_ref_of(entry).ok(),
                    name: entry.as_str().map(str::to_string),
                    error: PluginErrorInfo {
                        code: text(error, "code"),
                        message: text(error, "message"),
                        capability: text(error, "capability"),
                        permission: error
                            .get("permission")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                    },
                }
            })
            .collect(),
    })
}

// ── the fill projection ──────────────────────────────────────────────────────

/// What control a widget draws as.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormFillControl {
    /// A text box.
    Text {
        /// The text.
        value: String,
        /// Whether it takes several lines.
        multiline: bool,
        /// Whether it hides what's typed.
        password: bool,
        /// The most characters it takes. Absent for no limit.
        max_length: Option<u32>,
        /// Whether it spreads its characters over `maxLength` equal cells.
        comb: bool,
    },
    /// A checkbox or a radio button.
    Toggle {
        /// `true` for a radio button.
        radio: bool,
        /// Whether it's checked.
        checked: bool,
        /// The value the form data holds while it's checked.
        export_value: String,
        /// A radio button's place among its group's buttons in Tab's order,
        /// for a screen reader's "2 of 3"; `None` for a checkbox, and while
        /// that order isn't known.
        in_group: Option<FormGroupPosition>,
    },
    /// A dropdown or a list.
    Choice {
        /// `true` for a list, `false` for a dropdown.
        list: bool,
        /// Whether people may type a value of their own.
        edit: bool,
        /// Whether several may be chosen.
        multi: bool,
        /// The options.
        options: Vec<FormChoiceOption>,
        /// The chosen values.
        selected: Vec<String>,
    },
    /// A push button.
    Button,
    /// A signature box.
    Signature {
        /// Whether it holds a signature.
        signed: bool,
    },
    /// A box of an image field (`takes_image`, #1178): a press makes it the
    /// target of a picture; `has_image` when the field holds one.
    Image {
        /// Whether the field holds a picture.
        has_image: bool,
    },
}

/// Where a placeholder sits across its box (`placeholderAlign`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormPlaceholderAlign {
    /// At the left.
    Left,
    /// In the middle.
    Center,
    /// At the right.
    Right,
}

impl FormPlaceholderAlign {
    fn from_json(value: Option<&Value>) -> Self {
        match value.and_then(Value::as_str) {
            Some("center") => FormPlaceholderAlign::Center,
            Some("right") => FormPlaceholderAlign::Right,
            _ => FormPlaceholderAlign::Left,
        }
    }
}

/// Where a radio button comes among its group's buttons (`GroupPosition`):
/// `position` of `size`, from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FormGroupPosition {
    /// The button's place, from 1.
    pub position: u32,
    /// How many buttons the group has.
    pub size: u32,
}

/// One widget as a fill control draws it (`FormWidgetItem`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormFillItem {
    /// The field.
    pub field_ref: FormFieldRef,
    /// The widget annotation's object number.
    pub annot_object_number: u32,
    /// The widget annotation. Absent when it can't be addressed as one.
    pub annotation_ref: Option<AnnotationRef>,
    /// The rect the widget stands in on its page (`rect`), page space. For
    /// a turned widget it holds the turned frame.
    pub bounds: Rect,
    /// The frame the widget's contents are laid out in (`box`), page space,
    /// before its turn; the same as `bounds` for an unturned widget.
    pub frame: Rect,
    /// The widget's quarter turn (`rotation`): 0, 90, 180 or 270 degrees
    /// clockwise about the middle of `frame`.
    pub rotation: f64,
    /// The field's group (`groupId`); `None` for no group.
    pub group_id: Option<String>,
    /// Who fills the field in, as its field says (`assignment`).
    pub assignment: FormFieldAssignment,
    /// The session may fill the field in, whatever the `fillable` setting
    /// says, and no signature locked it (`canFill`).
    pub can_fill: bool,
    /// The field is the user's to fill in now (`yours`): `can_fill`, the
    /// box takes input, and the field still takes a value. Only such a box
    /// shows its tint, its edge and its placeholder.
    pub yours: bool,
    /// Whether the field needs a value.
    pub required: bool,
    /// The field holds no value (`empty`).
    pub empty: bool,
    /// What the value means (`purpose`); `None` for none.
    pub purpose: Option<String>,
    /// A text field's or a dropdown's format; `None` for none and for every
    /// other family.
    pub format: Option<FormFieldFormat>,
    /// What the box shows while it is empty and `yours` (#1172): the field's
    /// own placeholder, else its purpose's label in the viewer's language;
    /// `None` otherwise.
    pub placeholder: Option<String>,
    /// Where the placeholder sits across the box (`placeholderAlign`).
    pub placeholder_align: FormPlaceholderAlign,
    /// A sentence about the field for people, in the viewer's language
    /// (`hint`); `None` for none.
    pub hint: Option<String>,
    /// The box's tint while it is `yours`: its group's color, else
    /// `fields.anyone_tint_color`, else `fields.tint_color`; `None`
    /// otherwise and while `fields.tint` is 0.
    pub accent: Option<RecordAccent>,
    /// The widget's own look (`FormWidgetLook`), as JSON.
    pub look_json: String,
    /// Read-only, no permission to fill, or filling turned off: draw it,
    /// don't take input.
    pub disabled: bool,
    /// The widget's accessible name: the field's tooltip, else its full name, then whose field it
    /// is when its group has a label. A radio button's name is its group's name, a colon, then its
    /// export value, as in `Size: Large`.
    pub label: String,
    /// The control to draw.
    pub control: FormFillControl,
}

/// A place's `rotation`: a number, else 0.
fn rotation_of(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(0.0)
}

fn group_position_of(value: Option<&Value>) -> Option<FormGroupPosition> {
    let value = value?;
    Some(FormGroupPosition {
        position: whole(value.get("position"))?,
        size: whole(value.get("size"))?,
    })
}

fn fill_item(item: &Value) -> Result<FormFillItem, Error> {
    let flag = |k: &str| item.get(k).and_then(Value::as_bool).unwrap_or(false);
    let text = |k: &str| item.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let rect = rect_of(item.get("rect").unwrap_or(&Value::Null));
    let control = match item.get("control").and_then(Value::as_str) {
        Some("text") => FormFillControl::Text {
            value: text("value"),
            multiline: flag("multiline"),
            password: flag("password"),
            max_length: whole(item.get("maxLength")),
            comb: flag("comb"),
        },
        Some("toggle") => FormFillControl::Toggle {
            radio: item.get("kind").and_then(Value::as_str) == Some("radio"),
            checked: flag("checked"),
            export_value: text("exportValue"),
            in_group: group_position_of(item.get("inGroup")),
        },
        Some("choice") => FormFillControl::Choice {
            list: item.get("kind").and_then(Value::as_str) == Some("list"),
            edit: flag("edit"),
            multi: flag("multi"),
            options: decode(item.get("options").cloned().unwrap_or(json!([])))?,
            selected: decode(item.get("selected").cloned().unwrap_or(json!([])))?,
        },
        Some("button") => FormFillControl::Button,
        Some("signature") => FormFillControl::Signature { signed: flag("signed") },
        Some("image") => FormFillControl::Image { has_image: flag("hasImage") },
        other => return Err(invalid_state(format!("[form] a fill control {other:?}"))),
    };
    let optional_text = |k: &str| item.get(k).and_then(Value::as_str).map(str::to_string);
    Ok(FormFillItem {
        field_ref: field_ref_of(item.get("fieldRef").unwrap_or(&Value::Null))?,
        annot_object_number: whole(item.get("annotObjectNumber")).unwrap_or(0),
        annotation_ref: annotation_ref_of(item.get("annotationRef").unwrap_or(&Value::Null))?,
        bounds: rect,
        frame: item.get("box").filter(|b| !b.is_null()).map_or(rect, rect_of),
        rotation: rotation_of(item.get("rotation")),
        group_id: optional_text("groupId"),
        assignment: FormFieldAssignment::from_json(item.get("assignment")),
        can_fill: flag("canFill"),
        yours: flag("yours"),
        required: flag("required"),
        empty: flag("empty"),
        purpose: optional_text("purpose"),
        format: item.get("format").and_then(FormFieldFormat::from_json),
        placeholder: optional_text("placeholder"),
        placeholder_align: FormPlaceholderAlign::from_json(item.get("placeholderAlign")),
        hint: optional_text("hint"),
        accent: RecordAccent::from_json(item.get("accent")),
        look_json: item.get("look").cloned().unwrap_or(Value::Null).to_string(),
        disabled: flag("disabled"),
        label: text("label"),
        control,
    })
}

/// The widget under a point, and its field.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormWidgetHit {
    /// The widget annotation's object number.
    pub annot_object_number: u32,
    /// Its field.
    pub field: FormField,
    /// The rect the widget stands in (`rect`).
    pub bounds: Rect,
    /// Its frame before its turn (`box`), in the same space as the fill item's frame.
    pub frame: Rect,
    /// Its quarter turn, degrees clockwise.
    pub rotation: f64,
    /// The box is an image field's (`imageBox`, #1178): its button takes a
    /// picture. Every box of such a button is one, and no box of another.
    pub image_box: bool,
}

// ── groups ───────────────────────────────────────────────────────────────────

/// One of the document's groups as people see them (`FormGroup`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormGroup {
    /// The id its fields carry as `group_id`.
    pub id: String,
    /// Who the group is, for people; `None` when the app gave it no label.
    pub label: Option<String>,
    /// The CSS color its fields show in: the app's, else one of eight by
    /// the group's place in the list.
    pub color: String,
}

impl FormGroup {
    fn from_json(value: &Value) -> FormGroup {
        let text = |k: &str| value.get(k).and_then(Value::as_str).map(str::to_string);
        FormGroup {
            id: text("id").unwrap_or_default(),
            label: text("label"),
            color: text("color").unwrap_or_default(),
        }
    }
}

fn groups_out(list: &[Value]) -> Vec<FormGroup> {
    list.iter().map(FormGroup::from_json).collect()
}

/// One of the document's groups as the app names it with `set_groups`
/// (`FormGroupInput`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormGroupInput {
    /// The id its fields carry, and the one the permissions name.
    pub id: String,
    /// Who the group is, for people.
    #[uniffi(default = None)]
    pub label: Option<String>,
    /// A CSS color; `None` gives the group one of eight by its place.
    #[uniffi(default = None)]
    pub color: Option<String>,
}

impl FormGroupInput {
    fn to_json(&self) -> Value {
        let mut group = Map::new();
        group.insert("id".into(), json!(self.id));
        if let Some(label) = &self.label {
            group.insert("label".into(), json!(label));
        }
        if let Some(color) = &self.color {
            group.insert("color".into(), json!(color));
        }
        Value::Object(group)
    }
}

/// Where UI attaches to one box of a field (`getWidgetAnchor`): its page and
/// where the box stands, following the box as it is moved in design mode.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct FormWidgetAnchor {
    /// The page it's on.
    pub page: PageRef,
    /// The box in page space.
    pub bounds: Rect,
}

/// What `validate` resolves.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormValidationResult {
    /// `true` when no required field of yours is empty.
    pub valid: bool,
    /// The required fields you may fill in that are empty, in page order.
    pub missing: Vec<FormField>,
    /// Every required field of yours, empty or not, in page order: "2 of 5"
    /// is `required.len() - missing.len()` of `required.len()`.
    pub required: Vec<FormField>,
}

/// A field whose value one of its own rules refuses (`FormInvalidValue`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormInvalidValue {
    /// The field.
    pub field: FormField,
    /// What the rule says: its script's alert, or the plugin's own check of
    /// a date or a time; `None` for a rule that refuses without a word.
    pub message: Option<String>,
}

/// What `validate_values` resolves (`FormValuesValidation`): what `validate`
/// returns, and the values a rule of the field's own refuses. `valid` when
/// nothing is missing and nothing is refused.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormValuesValidation {
    /// `true` when nothing is missing and nothing is refused.
    pub valid: bool,
    /// The required fields you may fill in that are empty, in page order.
    pub missing: Vec<FormField>,
    /// Every required field of yours, empty or not, in page order.
    pub required: Vec<FormField>,
    /// The fields of yours whose value a rule refuses, in page order.
    pub invalid: Vec<FormInvalidValue>,
}

fn values_validation(value: &Value) -> Result<FormValuesValidation, Error> {
    let list = |key: &str| value.get(key).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    Ok(FormValuesValidation {
        valid: value.get("valid").and_then(Value::as_bool).unwrap_or(false),
        missing: fields_out(list("missing"))?,
        required: fields_out(list("required"))?,
        invalid: list("invalid")
            .iter()
            .map(|entry| {
                Ok(FormInvalidValue {
                    field: FormField::from_json(entry.get("field").unwrap_or(&Value::Null))?,
                    message: entry.get("message").and_then(Value::as_str).map(str::to_string),
                })
            })
            .collect::<Result<_, Error>>()?,
    })
}

/// Why `prefill` left a field (`FormPrefillSkipReason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormPrefillSkipReason {
    /// It holds a value.
    Filled,
    /// The app has nothing for its purpose.
    NoValue,
    /// Anyone fills it in: a name or an address is one signer's.
    ForAnyone,
}

/// One field `prefill` left alone.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormPrefillSkip {
    /// The field.
    pub field_ref: FormFieldRef,
    /// Why it was left.
    pub reason: FormPrefillSkipReason,
}

/// What `prefill` did (`FormPrefillResult`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormPrefillResult {
    /// The fields it filled in.
    pub applied: Vec<FormFieldRef>,
    /// The fields it left alone, and why.
    pub skipped: Vec<FormPrefillSkip>,
    /// The fields it couldn't fill in, and why.
    pub failed: Vec<FormBatchFailure>,
}

fn prefill_result(value: &Value) -> Result<FormPrefillResult, ViewerError> {
    let batch = batch_result(&json!({ "applied": value["applied"], "failed": value["failed"] }))?;
    let skipped = value
        .get("skipped")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|entry| {
            let reason = match entry.get("reason").and_then(Value::as_str) {
                Some("filled") => FormPrefillSkipReason::Filled,
                Some("for-anyone") => FormPrefillSkipReason::ForAnyone,
                _ => FormPrefillSkipReason::NoValue,
            };
            Ok(FormPrefillSkip {
                field_ref: field_ref_of(entry.get("ref").unwrap_or(&Value::Null))?,
                reason,
            })
        })
        .collect::<Result<_, Error>>()?;
    Ok(FormPrefillResult { applied: batch.applied, skipped, failed: batch.failed })
}

/// A purpose the plugin knows (`FormPurpose`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormPurpose {
    /// The word a field carries as its `purpose`.
    pub id: String,
    /// What it is called, in the viewer's language.
    pub label: String,
}

/// What the form layer does now (`getLayerMode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormLayerMode {
    /// Fields take input.
    Fill,
    /// Design mode: the widgets are lent to the annotation plugin.
    Design,
    /// The active tool fills nothing in: fields show, take no input.
    Show,
}

// ── design ───────────────────────────────────────────────────────────────────

/// An option to give a dropdown or a list.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormChoiceOptionInput {
    /// What the option shows.
    pub label: String,
    /// The value the form data holds when it's chosen.
    pub value: String,
}

/// A new field with one widget. Use `create_draft` for the whole engine draft.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormCreateFieldInput {
    /// What kind of field.
    pub family: FormFieldFamily,
    /// A fully qualified name, such as `billing.name`.
    pub name: String,
    /// The page its widget goes on.
    pub page: PageRef,
    /// The widget's page-space box.
    pub bounds: Rect,
    /// A dropdown's or a list's options. Absent when there's none.
    #[uniffi(default = None)]
    pub options: Option<Vec<FormChoiceOptionInput>>,
    /// A radio button's or checkbox's export value.
    #[uniffi(default = None)]
    pub export_value: Option<String>,
    /// What the value means; `None` for none.
    #[uniffi(default = None)]
    pub purpose: Option<String>,
    /// A text field's or a dropdown's date or time format; `None` for none.
    #[uniffi(default = None)]
    pub format: Option<FormFieldFormat>,
    /// The group that fills it in, the shorthand of `assignment`; `None`
    /// for no group. Refused with `permission-denied` for a group the
    /// session may not put a field in.
    #[uniffi(default = None)]
    pub group_id: Option<String>,
    /// Who fills it in; `None` is `group_id`'s, else no one in particular.
    /// Refused with `invalid-input` beside `group_id`, and for `Anyone` on a
    /// signature field.
    #[uniffi(default = None)]
    pub assignment: Option<FormFieldAssignment>,
    /// What the field shows while it is empty: 1 to 256 characters, refused
    /// with `invalid-input` when blank; `None` for none.
    #[uniffi(default = None)]
    pub placeholder: Option<String>,
    /// `true` makes a push button an image field: its press asks for a
    /// picture. Refused for any other family; `None` is `false`.
    #[uniffi(default = None)]
    pub takes_image: Option<bool>,
    /// A push button's widget layout; `None` is `Caption`. Refused for any
    /// other family.
    #[uniffi(default = None)]
    pub layout: Option<FormWidgetLayout>,
}

impl FormCreateFieldInput {
    fn to_json(&self) -> Value {
        let mut widget = Map::new();
        widget.insert("page".into(), page_json(self.page));
        widget.insert("rect".into(), rect_json(self.bounds));
        if let Some(export_value) = &self.export_value {
            widget.insert("exportValue".into(), json!(export_value));
        }
        if let Some(layout) = self.layout {
            widget.insert("layout".into(), json!(layout.as_str()));
        }
        let mut draft = Map::new();
        draft.insert("kind".into(), json!(self.family.as_str()));
        draft.insert("name".into(), json!(self.name));
        draft.insert("widgets".into(), json!([widget]));
        if let Some(options) = &self.options {
            let options: Vec<Value> =
                options.iter().map(|o| json!({ "label": o.label, "value": o.value })).collect();
            draft.insert("options".into(), Value::Array(options));
        }
        if let Some(purpose) = &self.purpose {
            draft.insert("purpose".into(), json!(purpose));
        }
        if let Some(format) = &self.format {
            draft.insert("format".into(), format.to_json());
        }
        if let Some(group_id) = &self.group_id {
            draft.insert("groupId".into(), json!(group_id));
        }
        if let Some(assignment) = &self.assignment {
            draft.insert("assignment".into(), assignment.to_json());
        }
        if let Some(placeholder) = &self.placeholder {
            draft.insert("placeholder".into(), json!(placeholder));
        }
        if let Some(takes_image) = self.takes_image {
            draft.insert("takesImage".into(), json!(takes_image));
        }
        Value::Object(draft)
    }
}

/// Where a field's new widget goes (`Partial<WidgetPlacement>`): without a
/// box, next in line after the field's widgets.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormWidgetPlacement {
    /// The page. Absent means the page after the field's last widget.
    #[uniffi(default = None)]
    pub page: Option<PageRef>,
    /// The box in page space. When absent, it places it next in line after the field's widgets.
    #[uniffi(default = None)]
    pub bounds: Option<Rect>,
    /// A radio button's or checkbox's export value. Absent when there's none.
    #[uniffi(default = None)]
    pub export_value: Option<String>,
    /// A push button's widget layout; `None` is `Caption`. Refused for any
    /// other family.
    #[uniffi(default = None)]
    pub layout: Option<FormWidgetLayout>,
}

impl FormWidgetPlacement {
    fn to_json(&self) -> Value {
        let mut placement = Map::new();
        if let Some(page) = self.page {
            placement.insert("page".into(), page_json(page));
        }
        if let Some(bounds) = self.bounds {
            placement.insert("rect".into(), rect_json(bounds));
        }
        if let Some(export_value) = &self.export_value {
            placement.insert("exportValue".into(), json!(export_value));
        }
        if let Some(layout) = self.layout {
            placement.insert("layout".into(), json!(layout.as_str()));
        }
        Value::Object(placement)
    }
}

/// What `add_widget` resolves: the field, and its new widget's row as JSON.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormWidgetAdded {
    /// The field as it is now.
    pub field: FormField,
    /// The new widget's row, as JSON.
    pub widget_json: String,
}

/// A field edit (`FormFieldPatch`). `None` leaves a member alone; a key in
/// `clear` removes it.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormFieldPatch {
    /// The field's own segment of its dotted name.
    #[uniffi(default = None)]
    pub name: Option<String>,
    /// Whether people may not change the value. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub read_only: Option<bool>,
    /// Whether it needs a value. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub required: Option<bool>,
    /// Whether a submit leaves it out. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub no_export: Option<bool>,
    /// The tooltip and accessible name. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub alternate_name: Option<String>,
    /// The export name. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub mapping_name: Option<String>,
    /// The value a reset puts back. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub default_value: Option<String>,
    /// The most characters it takes. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub max_length: Option<u32>,
    /// A dropdown's or a list's options. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub options: Option<Vec<FormChoiceOptionInput>>,
    /// What the value means.
    #[uniffi(default = None)]
    pub purpose: Option<String>,
    /// A text field's or a dropdown's date or time format, with the two
    /// scripts it is made of.
    #[uniffi(default = None)]
    pub format: Option<FormFieldFormat>,
    /// The group that fills it in, the shorthand of `assignment`. Refused
    /// with `permission-denied` for a group the session may not put a field
    /// in.
    #[uniffi(default = None)]
    pub group_id: Option<String>,
    /// Who fills it in. Refused with `invalid-input` beside `group_id` or a
    /// `GroupId` clear, and for `Anyone` on a signature field.
    #[uniffi(default = None)]
    pub assignment: Option<FormFieldAssignment>,
    /// What the field shows while it is empty: 1 to 256 characters, refused
    /// with `invalid-input` when blank.
    #[uniffi(default = None)]
    pub placeholder: Option<String>,
    /// Whether a push button is an image field. Refused for any other
    /// family, and while a press runs another action.
    #[uniffi(default = None)]
    pub takes_image: Option<bool>,
    /// The members to remove.
    #[uniffi(default = [])]
    pub clear: Vec<FormFieldPatchKey>,
}

/// A field member `FormFieldPatch.clear` can remove.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormFieldPatchKey {
    /// The tooltip and accessible name.
    AlternateName,
    /// The export name.
    MappingName,
    /// The value a reset puts back.
    DefaultValue,
    /// The character limit.
    MaxLength,
    /// The field has no purpose.
    Purpose,
    /// The field has no format, and loses its format's two scripts.
    Format,
    /// The field is in no group.
    GroupId,
    /// The field has no placeholder.
    Placeholder,
}

impl FormFieldPatch {
    fn to_json(&self) -> Result<Value, Error> {
        let mut patch = Map::new();
        let set: [(&str, Option<Value>); 15] = [
            ("name", self.name.clone().map(Value::from)),
            ("readOnly", self.read_only.map(Value::from)),
            ("required", self.required.map(Value::from)),
            ("noExport", self.no_export.map(Value::from)),
            ("alternateName", self.alternate_name.clone().map(Value::from)),
            ("mappingName", self.mapping_name.clone().map(Value::from)),
            ("defaultValue", self.default_value.clone().map(Value::from)),
            ("maxLength", self.max_length.map(Value::from)),
            (
                "options",
                self.options.as_ref().map(|o| {
                    Value::Array(
                        o.iter().map(|o| json!({ "label": o.label, "value": o.value })).collect(),
                    )
                }),
            ),
            ("purpose", self.purpose.clone().map(Value::from)),
            ("format", self.format.as_ref().map(FormFieldFormat::to_json)),
            ("groupId", self.group_id.clone().map(Value::from)),
            ("assignment", self.assignment.as_ref().map(FormFieldAssignment::to_json)),
            ("placeholder", self.placeholder.clone().map(Value::from)),
            ("takesImage", self.takes_image.map(Value::from)),
        ];
        for (key, value) in set {
            if let Some(value) = value {
                patch.insert(key.into(), value);
            }
        }
        for key in &self.clear {
            let name = match key {
                FormFieldPatchKey::AlternateName => "alternateName",
                FormFieldPatchKey::MappingName => "mappingName",
                FormFieldPatchKey::DefaultValue => "defaultValue",
                FormFieldPatchKey::MaxLength => "maxLength",
                FormFieldPatchKey::Purpose => "purpose",
                FormFieldPatchKey::Format => "format",
                FormFieldPatchKey::GroupId => "groupId",
                FormFieldPatchKey::Placeholder => "placeholder",
            };
            if patch.insert(name.into(), Value::Null).is_some_and(|v| !v.is_null()) {
                return Err(plugin_error(
                    code::INVALID_INPUT,
                    "form",
                    format!("field patch both sets and clears \"{name}\""),
                    None,
                    None,
                ));
            }
        }
        Ok(Value::Object(patch))
    }
}

/// How `duplicate` and `duplicate_widgets` copy (`FormDuplicateOptions`).
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormDuplicateOptions {
    /// The page the copied widgets go on; `None`: each on its original's page.
    #[uniffi(default = None)]
    pub page: Option<PageRef>,
    /// How far each copied widget moves, in page points: `x` to the right, `y` down.
    #[uniffi(default = None)]
    pub offset: Option<Point>,
    /// Whether a new field gets its original's value; `false`: it starts empty.
    #[uniffi(default = false)]
    pub values: bool,
}

impl FormDuplicateOptions {
    /// The options as the plugin reads them. A NaN or an infinity in the
    /// offset is `invalid-input`: JSON would carry it as `null` and drop it.
    fn to_json(&self) -> Result<Value, Error> {
        let mut options = Map::new();
        if let Some(page) = self.page {
            options.insert("page".into(), page_json(page));
        }
        if let Some(offset) = self.offset {
            if !offset.x.is_finite() || !offset.y.is_finite() {
                return Err(plugin_error(
                    code::INVALID_INPUT,
                    "form",
                    format!("an offset is not finite: ({}, {})", offset.x, offset.y),
                    None,
                    None,
                ));
            }
            options.insert("offset".into(), json!({ "x": offset.x, "y": offset.y }));
        }
        options.insert("values".into(), json!(self.values));
        Ok(Value::Object(options))
    }
}

/// What a duplicate made (`FormDuplicateResult`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormDuplicateResult {
    /// The fields made, and each field that got a new button, as they are now.
    pub fields: Vec<FormField>,
    /// The new widgets; for `duplicate_widgets`, in the order of the widgets given.
    pub widgets: Vec<AnnotationRef>,
    /// The new widgets as the engine wrote them, a JSON array in the same order.
    pub widgets_json: String,
    /// What was left out, and why, as JSON.
    pub dropped_json: String,
}

fn duplicate_result(result: &Value) -> Result<FormDuplicateResult, ViewerError> {
    let widgets = result.get("widgets").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    Ok(FormDuplicateResult {
        fields: fields_out(
            result.get("fields").and_then(Value::as_array).map_or(&[], Vec::as_slice),
        )?,
        widgets: widgets
            .iter()
            .map(|w| {
                annotation_ref_of(w.get("ref").unwrap_or(&Value::Null))?
                    .ok_or_else(|| invalid_state("a copied widget has no ref".into()))
            })
            .collect::<Result<_, Error>>()?,
        widgets_json: Value::Array(widgets.to_vec()).to_string(),
        dropped_json: result.get("dropped").cloned().unwrap_or_else(|| json!([])).to_string(),
    })
}

/// The pages a repeat goes on (`'all' | PageRef[]`).
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormRepeatPages {
    /// Every page of the document.
    All,
    /// These pages, in this order.
    Pages { pages: Vec<PageRef> },
}

/// What each page gets (`FormRepeatAs`): one more widget of the field, or a
/// new field of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormRepeatAs {
    /// One more widget of the field on each page.
    Boxes,
    /// A new field of its own on each page.
    Fields,
}

/// How to repeat a field (`repeat`'s options). With no `repeat_as`, what
/// the field holds says which (`as` upstream, renamed as no binding may
/// take it for a member).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormRepeatOptions {
    /// The pages to repeat it on.
    pub pages: FormRepeatPages,
    /// Widgets or fields. When absent, it lets what the field holds decide.
    #[uniffi(default = None)]
    pub repeat_as: Option<FormRepeatAs>,
}

impl FormRepeatOptions {
    fn to_json(&self) -> Value {
        let pages = match &self.pages {
            FormRepeatPages::All => json!("all"),
            FormRepeatPages::Pages { pages } => {
                Value::Array(pages.iter().map(|p| page_json(*p)).collect())
            }
        };
        let mut options = json!({ "pages": pages });
        if let Some(as_) = self.repeat_as {
            options["as"] = json!(match as_ {
                FormRepeatAs::Boxes => "boxes",
                FormRepeatAs::Fields => "fields",
            });
        }
        options
    }
}

/// What a repeat made (`repeat`'s `{ fields, widgets, dropped }`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormRepeatResult {
    /// As boxes, the field as it is now; as fields, the new fields, page by
    /// page. Empty when no page got anything.
    pub fields: Vec<FormField>,
    /// The new widgets, page by page.
    pub widgets: Vec<AnnotationRef>,
    /// The new widgets as the engine wrote them, a JSON array in the same order.
    pub widgets_json: String,
    /// What was left out, and why, as JSON.
    pub dropped_json: String,
}

/// What `import` did (`FormImportResult`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormImportResult {
    /// The fields imported.
    pub fields: Vec<FormField>,
    /// Each imported field's ref in the bundle and here, as JSON.
    pub ref_map_json: String,
    /// What was left out, and why, as JSON.
    pub dropped_json: String,
}

/// What activating a widget did.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormActivationResult {
    /// The form's own scripts ran.
    Form { result: FormCommitResult },
    /// The widget's action ran.
    Dispatched,
}

/// Options for moving the cursor to one field.
#[derive(Clone, Debug, Default, uniffi::Record)]
pub struct FormFocusOptions {
    /// Select a text box's text, so typing replaces it.
    #[uniffi(default = false)]
    pub select: bool,
    /// Which of the field's widgets. Absent means the first in Tab order: a radio group's checked
    /// button.
    #[uniffi(default = None)]
    pub widget: Option<AnnotationRef>,
}
/// Options for moving as Tab does.
#[derive(Clone, Debug, Default, uniffi::Record)]
pub struct FormFocusNextOptions {
    /// Go to the field before, as Shift+Tab does.
    #[uniffi(default = false)]
    pub backward: bool,
    /// Only a field that's still empty.
    #[uniffi(default = false)]
    pub empty: bool,
    /// Past the last field, start over at the first (or the last, going backward).
    #[uniffi(default = false)]
    pub wrap: bool,
    /// The field to go on from. Absent means the field the cursor is in, or was in last; with none,
    /// the start of the form.
    #[uniffi(default = None)]
    pub from: Option<FormFieldRef>,
}
/// A control lends a target while mounted (`FormFocusTarget`). Called on the
/// kernel thread; never wait on it.
#[uniffi::export(with_foreign)]
pub trait FormFocusTarget: Send + Sync {
    /// Asked each time the cursor is about to move: `false` for a box that
    /// holds nothing to focus (a signature field nobody here can sign), so
    /// `focus`, `focus_next` and Tab pass over its field.
    fn takes_cursor(&self) -> bool;
    /// Take the cursor (`select` selects a text box's text). `false` when
    /// nothing took it after all: the cursor then passes over the box.
    fn focus(&self, select: bool) -> bool;
}

/// The plugin's target for a native one: both calls go to it.
fn focus_target_of(target: Arc<dyn FormFocusTarget>) -> crate::services::cursor::FocusTarget {
    let takes = target.clone();
    crate::services::cursor::FocusTarget {
        takes_cursor: Some(std::rc::Rc::new(move || takes.takes_cursor())),
        focus: std::rc::Rc::new(move |select| target.focus(select)),
    }
}
/// A pointer or focus event on a widget.
#[derive(Clone, Copy, Debug, uniffi::Enum)]
pub enum FormWidgetEvent {
    /// The pointer entered the widget.
    CursorEnter,
    /// The pointer left the widget.
    CursorExit,
    /// A mouse button went down over it.
    MouseDown,
    /// A mouse button went up over it.
    MouseUp,
    /// It took the input focus.
    Focus,
    /// It lost the input focus.
    Blur,
}
impl From<FormWidgetEvent> for epdf_plugin_actions::PdfAnnotationEventKind {
    fn from(event: FormWidgetEvent) -> Self {
        match event {
            FormWidgetEvent::CursorEnter => Self::CursorEnter,
            FormWidgetEvent::CursorExit => Self::CursorExit,
            FormWidgetEvent::MouseDown => Self::MouseDown,
            FormWidgetEvent::MouseUp => Self::MouseUp,
            FormWidgetEvent::Focus => Self::Focus,
            FormWidgetEvent::Blur => Self::Blur,
        }
    }
}

// ── events ───────────────────────────────────────────────────────────────────

/// Something the form plugin did.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormEvent {
    /// The cursor moved to another field, or left the form.
    FocusChanged {
        /// The field the cursor is in. Absent when it left the form.
        field: Option<FormField>,
        /// The widget it's in. Absent when it left the form.
        widget: Option<AnnotationRef>,
    },
    /// A field's value changed, whoever changed it: you, the form's scripts, or another session.
    ValueChanged {
        /// The field as it is now.
        field: FormField,
        /// Who made the change, as JSON.
        origin_json: String,
    },
    /// A field was added.
    FieldCreated {
        /// The new field.
        field: FormField,
        /// Who made the change, as JSON.
        origin_json: String,
    },
    /// A field's settings changed.
    FieldUpdated {
        /// The field as it is now.
        field: FormField,
        /// Who made the change, as JSON.
        origin_json: String,
    },
    /// A field was removed.
    FieldDeleted {
        /// The field that was removed.
        field_ref: FormFieldRef,
        /// Who made the change, as JSON.
        origin_json: String,
    },
    /// The form's checks refused a value.
    ValidationRejected {
        /// The field.
        field: FormField,
        /// What the checks said.
        messages: Vec<String>,
    },
    /// The whole form was read.
    Resynced,
    /// `set_design_group` or `set_design_assignment` changed who fields
    /// placed with a tool are for: `group_id` is the assignment's shorthand.
    DesignGroupChanged {
        /// The group, the shorthand of `assignment`. Absent for anyone and for no one in
        /// particular.
        group_id: Option<String>,
        /// Who fields placed with a tool are for now.
        assignment: FormFieldAssignment,
    },
    /// `set_groups` changed who the document's groups are: the groups as
    /// `groups` gives them now.
    GroupsChanged {
        /// The groups.
        groups: Vec<FormGroup>,
    },
}

/// Receives the form plugin's events for one document. Called on the viewer's thread: return
/// quickly.
#[uniffi::export(with_foreign)]
pub trait FormEventListener: Send + Sync {
    /// An event happened.
    fn on_event(&self, event: FormEvent);
    /// The document closed: no event follows.
    fn on_end(&self);
}

/// The form as a submit button, an action or a script of the document submitted it. Nothing was
/// sent yet.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormSubmission {
    /// The fields and their values.
    pub entries: Vec<FormSubmissionEntry>,
    /// Where the document asks to send them. Absent when it names no address. The PDF's author wrote
    /// it: check it before you send anything there.
    pub url: Option<String>,
    /// The HTTP method: `post` or `get`.
    pub method: String,
    /// The format: `html`, `fdf`, `xfdf` or `pdf`.
    pub format: String,
}

impl FormSubmission {
    fn from_json(event: &Value) -> Result<Self, Error> {
        let text = |key: &str| event.get(key).and_then(Value::as_str).map(str::to_string);
        let named = |key: &str| {
            text(key).ok_or_else(|| invalid_state(format!("[form] a submit without its {key}")))
        };
        let entries: Vec<_> = decode_ref(event.get("entries").unwrap_or(&Value::Null))?;
        Ok(FormSubmission {
            entries: submission_entries(&entries)?,
            url: text("url"),
            method: named("method")?,
            format: named("format")?,
        })
    }
}

/// Receives the submits of one document's form. Called on the viewer's thread: return quickly.
#[uniffi::export(with_foreign)]
pub trait FormSubmitListener: Send + Sync {
    /// The form was submitted, and its values are in. This listener is only told: a submit handler
    /// or the document's home may take the same submit after it, and may fail. The `submit-form`
    /// rule of the actions policy decides which submits arrive.
    fn on_submitted(&self, submission: FormSubmission);
    /// The document closed: no submit follows.
    fn on_end(&self);
}

// ── the handle ───────────────────────────────────────────────────────────────

/// The form plugin for one open document: read, fill in and design fields. Calls fail with
/// `instance-closed` once the document is closed.
#[derive(uniffi::Object)]
pub struct FormHandle {
    cap: KernelBound<FormCapability>,
    post: KernelPost,
}

impl FormHandle {
    /// On the kernel thread.
    pub fn new(cap: FormCapability, post: KernelPost) -> Arc<Self> {
        Arc::new(FormHandle { cap: KernelBound::new(cap, post.clone()), post })
    }
}

fn field_result(value: &Value) -> Result<FormField, ViewerError> {
    Ok(FormField::from_json(value.get("field").unwrap_or(&Value::Null))?)
}

#[uniffi::export]
impl FormHandle {
    /// Put the cursor in a field: bring its widget into view and focus its control. `false` for a
    /// field the user can't fill in, a widget that doesn't show, or one off screen with no way to
    /// bring it in.
    pub async fn focus(
        &self,
        field: FormFieldRef,
        options: Option<FormFocusOptions>,
    ) -> Result<bool, ViewerError> {
        self.cap.call(move |c| {
            let options=options.map(|o|json!({"select":o.select,"widget":o.widget.map(|w|annotation_ref_json(&w))}));
            Ok(open(c)?.focus(&field_ref_json(&field),options.as_ref()))
        }).await
    }
    /// Move the cursor to the next field, as Tab does, skipping fields the user can't fill in.
    /// `false` when there's no such field.
    pub async fn focus_next(
        &self,
        options: Option<FormFocusNextOptions>,
    ) -> Result<bool, ViewerError> {
        self.cap
            .call(move |c| {
                let options = options.map(|o| {
                    let mut options = json!({"backward":o.backward,"empty":o.empty,"wrap":o.wrap});
                    if let Some(from) = o.from {
                        options["from"] = field_ref_json(&from);
                    }
                    options
                });
                Ok(open(c)?.focus_next(options.as_ref()))
            })
            .await
    }
    /// The field the cursor is in. Absent when it's in none.
    pub async fn focused_field(&self) -> Result<Option<FormField>, ViewerError> {
        self.cap
            .call(|c| open(c)?.get_focused_field().map(|f| FormField::from_json(&f)).transpose())
            .await
    }
    /// Move to the radio group's next button (the one before, with `backward`), going round, and
    /// pick it. `false` for a widget that isn't a radio button the user can pick, or a group of
    /// one.
    pub async fn move_in_group(
        &self,
        widget: AnnotationRef,
        backward: bool,
    ) -> Result<bool, ViewerError> {
        self.cap
            .call(move |c| Ok(open(c)?.move_in_group(&annotation_ref_json(&widget), backward)))
            .await
    }
    /// Lend a widget's control while it's on screen, so `focus` and `focusNext` can put the cursor
    /// in it. Call `unregister()` on the returned handle to take it back; releasing the handle
    /// doesn't.
    pub async fn attach_focus_target(
        &self,
        widget: AnnotationRef,
        target: Arc<dyn FormFocusTarget>,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.cap
            .call(move |c| {
                let off = open(c)?
                    .attach_focus_target(&annotation_ref_json(&widget), focus_target_of(target));
                Ok(RegistrationHandle::new(post, move || off.call()))
            })
            .await
    }
    /// Send a widget's pointer or focus event to the actions plugin, which runs the widget's
    /// actions for it. When the cursor goes from one widget to another, send the `Blur` of the
    /// first before the `Focus` of the second: a `Focus` ends what the plugin remembers about who
    /// moved the cursor, so a `Blur` after it counts as the user's. Starting the calls in that
    /// order is enough. You don't have to wait for the first before you start the second.
    pub async fn notify_widget_event(
        &self,
        field: FormFieldRef,
        widget: AnnotationRef,
        event: FormWidgetEvent,
    ) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.notify_widget_event(
                    &field_ref_json(&field),
                    &annotation_ref_json(&widget),
                    event.into(),
                )
            })
            .await
    }

    /// `None` until the form is read, or while reading is forbidden.
    pub async fn snapshot(&self) -> Result<Option<FormSnapshot>, ViewerError> {
        self.cap
            .call(|c| open(c)?.get_snapshot().map(|s| FormSnapshot::from_json(&s)).transpose())
            .await
    }

    /// Whether the form has been read.
    pub async fn status(&self) -> Result<ResourceStatus, ViewerError> {
        self.cap
            .call(|c| {
                use epdf_kernel::mirror::ResourceStatus as Kernel;
                Ok(match open(c)?.get_status() {
                    Kernel::Idle => ResourceStatus::Idle,
                    Kernel::Loading => ResourceStatus::Loading,
                    Kernel::Ready => ResourceStatus::Ready,
                    Kernel::Forbidden => ResourceStatus::Forbidden,
                    Kernel::Error => ResourceStatus::Error,
                })
            })
            .await
    }

    /// Read the form again and wait for it.
    pub async fn refresh(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap.call_promise_cancellable(cancel, |c| Ok(open(c)?.refresh(None)), |()| ()).await
    }

    /// One field. Absent when the form has no such field.
    pub async fn field(&self, field_ref: FormFieldRef) -> Result<Option<FormField>, ViewerError> {
        self.cap
            .call(move |c| optional_field(open(c)?.get(&field_ref_json(&field_ref)).as_deref()))
            .await
    }

    /// The field a widget belongs to. Absent when it belongs to none.
    pub async fn field_for_widget(
        &self,
        widget: AnnotationRef,
    ) -> Result<Option<FormField>, ViewerError> {
        self.cap
            .call(move |c| {
                optional_field(
                    open(c)?.get_field_for_widget(&annotation_ref_json(&widget)).as_deref(),
                )
            })
            .await
    }

    /// Every field, or those `filter` picks.
    pub async fn fields(&self, filter: Option<FormFilter>) -> Result<Vec<FormField>, ViewerError> {
        self.cap
            .call(move |c| {
                let filter = filter.map(|f| f.to_json());
                open(c)?.list(filter.as_ref()).iter().map(|f| FormField::from_json(f)).collect()
            })
            .await
    }

    /// One field's value, in the shape `setValue` takes. Absent for a field without one.
    pub async fn value(
        &self,
        field_ref: FormFieldRef,
    ) -> Result<Option<FormValueInput>, ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?
                    .get_value(&field_ref_json(&field_ref))
                    .as_deref()
                    .map(FormValueInput::from_json)
                    .transpose()
            })
            .await
    }

    /// Every value by full name, as plain data, JSON.
    pub async fn export_values(&self) -> Result<String, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.export_values().to_string())).await
    }

    /// Whether every required field you may fill in has a value.
    pub async fn validate(&self) -> Result<FormValidationResult, ViewerError> {
        self.cap
            .call(|c| {
                let result = open(c)?.validate();
                let list = |fields: &[std::rc::Rc<Value>]| {
                    fields.iter().map(|f| FormField::from_json(f)).collect::<Result<_, Error>>()
                };
                Ok(FormValidationResult {
                    valid: result.valid,
                    missing: list(&result.missing)?,
                    required: list(&result.required)?,
                })
            })
            .await
    }

    /// Each widget on a page, as a fill control draws it.
    pub async fn widgets(&self, page: PageRef) -> Result<Vec<FormFillItem>, ViewerError> {
        self.cap
            .call(move |c| open(c)?.list_widgets(&page_json(page)).iter().map(fill_item).collect())
            .await
    }

    /// Every page's widgets come with the form: resolves once it is read.
    pub async fn ensure_loaded(
        &self,
        page: PageRef,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.ensure_loaded(&page_json(page))),
                |()| (),
            )
            .await
    }

    /// The widget under page point (`x`, `y`), with its field. Absent when there's none.
    pub async fn widget_at(
        &self,
        page: PageRef,
        x: f64,
        y: f64,
    ) -> Result<Option<FormWidgetHit>, ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?
                    .get_widget_at(&page_json(page), x, y)
                    .map(|hit| {
                        let bounds = rect_of(&hit.place.rect);
                        Ok(FormWidgetHit {
                            annot_object_number: hit.annot_object_number as u32,
                            field: FormField::from_json(&hit.field)?,
                            bounds,
                            frame: if hit.place.bx.is_null() {
                                bounds
                            } else {
                                rect_of(&hit.place.bx)
                            },
                            rotation: rotation_of(Some(&hit.place.rotation)),
                            image_box: hit.image_box,
                        })
                    })
                    .transpose()
            })
            .await
    }

    /// The page's box in page space. Absent for a page that isn't there.
    pub async fn page_box(&self, page: PageRef) -> Result<Option<Rect>, ViewerError> {
        self.cap
            .call(move |c| {
                Ok(open(c)?.get_page_box(&page_json(page)).map(|b| Rect {
                    x: b.x,
                    y: b.y,
                    width: b.width,
                    height: b.height,
                }))
            })
            .await
    }

    /// Fill in a field, running the form's checks and scripts when the `validation` setting says
    /// so. Raises `ValueChanged`, or `ValidationRejected` when the form refuses the value.
    pub async fn set_value(
        &self,
        field_ref: FormFieldRef,
        value: FormValueInput,
        cancel: Arc<CancelToken>,
    ) -> Result<FormSetValueResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.set_value(field_ref_json(&field_ref), value.to_json(), None)),
                |result| set_value_result(&result),
            )
            .await?
    }

    /// Fill in several fields, in order. One that fails doesn't stop the rest.
    pub async fn set_values(
        &self,
        entries: Vec<FormValueEntry>,
        cancel: Arc<CancelToken>,
    ) -> Result<FormBatchResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let entries = entries
                        .iter()
                        .map(|e| (field_ref_json(&e.field_ref), e.value.to_json()))
                        .collect();
                    Ok(open(c)?.set_values(entries, None))
                },
                |result| batch_result(&result),
            )
            .await?
    }

    /// Plain values by full name (`exportValues()`' JSON).
    pub async fn import_values(
        &self,
        values_json: String,
        cancel: Arc<CancelToken>,
    ) -> Result<FormBatchResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let values: Value = decode(
                        serde_json::from_str(&values_json)
                            .map_err(|e| invalid_state(e.to_string()))?,
                    )?;
                    Ok(open(c)?.import_values(values, None))
                },
                |result| batch_result(&result),
            )
            .await?
    }

    /// Each field's default, for the fields given, or every field you may
    /// fill in. Resolves the fields it changed.
    pub async fn reset(
        &self,
        fields: Option<Vec<FormFieldRef>>,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<FormField>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    Ok(open(c)?.reset(fields.map(|f| f.iter().map(field_ref_json).collect()), None))
                },
                |result| {
                    Ok::<_, ViewerError>(fields_out(
                        result.get("fields").and_then(Value::as_array).map_or(&[], Vec::as_slice),
                    )?)
                },
            )
            .await?
    }

    /// Add a field with one widget. Raises `FieldCreated`.
    pub async fn create(
        &self,
        input: FormCreateFieldInput,
        cancel: Arc<CancelToken>,
    ) -> Result<FormField, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.create(input.to_json(), None)),
                |result| field_result(&result),
            )
            .await?
    }

    /// The field in one more place (`addWidget`).
    pub async fn add_widget(
        &self,
        field_ref: FormFieldRef,
        placement: FormWidgetPlacement,
        cancel: Arc<CancelToken>,
    ) -> Result<FormWidgetAdded, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    Ok(open(c)?.add_widget(field_ref_json(&field_ref), placement.to_json(), None))
                },
                |result| {
                    Ok::<_, ViewerError>(FormWidgetAdded {
                        field: field_result(&result)?,
                        widget_json: result
                            .get("widget")
                            .cloned()
                            .unwrap_or(Value::Null)
                            .to_string(),
                    })
                },
            )
            .await?
    }

    /// Change a field's settings: pass only what changes. Raises `FieldUpdated`.
    pub async fn update(
        &self,
        field_ref: FormFieldRef,
        patch: FormFieldPatch,
        cancel: Arc<CancelToken>,
    ) -> Result<FormField, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.update(field_ref_json(&field_ref), patch.to_json()?, None)),
                |result| field_result(&result),
            )
            .await?
    }

    /// Remove a field and every widget it has. Raises `FieldDeleted`.
    pub async fn delete(
        &self,
        field_ref: FormFieldRef,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.delete(field_ref_json(&field_ref), None)),
                |_| (),
            )
            .await
    }

    /// One widget out of a field: it stays on its page, in no field.
    pub async fn remove_widget(
        &self,
        field_ref: FormFieldRef,
        widget: AnnotationRef,
        cancel: Arc<CancelToken>,
    ) -> Result<FormField, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    Ok(open(c)?.remove_widget(
                        field_ref_json(&field_ref),
                        annotation_ref_json(&widget),
                        None,
                    ))
                },
                |result| field_result(&result),
            )
            .await?
    }

    /// Fields out as a bundle (`FormBundle`), JSON: every field, or the
    /// ones named.
    pub async fn export(
        &self,
        fields: Option<Vec<FormFieldRef>>,
        cancel: Arc<CancelToken>,
    ) -> Result<String, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let selection = fields.map(
                        |f| json!({ "fields": f.iter().map(field_ref_json).collect::<Vec<_>>() }),
                    );
                    Ok(open(c)?.export(selection, None))
                },
                |bundle| bundle.to_string(),
            )
            .await
    }

    /// A bundle's fields copied into this document. `options_json` is
    /// `FormImportOptions` (`{}` for the defaults).
    pub async fn import(
        &self,
        bundle_json: String,
        options_json: String,
        cancel: Arc<CancelToken>,
    ) -> Result<FormImportResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let bundle: Value = serde_json::from_str(&bundle_json)
                        .map_err(|e| invalid_state(e.to_string()))?;
                    let options: Value = serde_json::from_str(&options_json)
                        .map_err(|e| invalid_state(e.to_string()))?;
                    Ok(open(c)?.import(bundle, options, None))
                },
                |result| {
                    Ok::<_, ViewerError>(FormImportResult {
                        fields: fields_out(
                            result
                                .get("fields")
                                .and_then(Value::as_array)
                                .map_or(&[], Vec::as_slice),
                        )?,
                        ref_map_json: result
                            .get("refMap")
                            .cloned()
                            .unwrap_or(Value::Null)
                            .to_string(),
                        dropped_json: result
                            .get("dropped")
                            .cloned()
                            .unwrap_or(Value::Null)
                            .to_string(),
                    })
                },
            )
            .await?
    }

    /// Copy whole fields (`duplicate`): each a new field named after its
    /// original (`email` becomes `email_2`), with its settings, scripts and
    /// widgets, as one step to undo. Rejects `permission-denied` without
    /// `doc.forms.modify`, `not-found` for a field the form doesn't have.
    pub async fn duplicate(
        &self,
        fields: Vec<FormFieldRef>,
        options: FormDuplicateOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<FormDuplicateResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let fields = fields.iter().map(field_ref_json).collect();
                    let c = open(c)?;
                    let options = options.to_json()?;
                    epdf_ffi::signalled(|signal| Ok(c.duplicate(fields, options, Some(signal))))
                },
                |result| duplicate_result(&result),
            )
            .await?
    }

    /// Copy widgets as Duplicate does in a form designer (`duplicateWidgets`):
    /// a radio button's copy joins its group, any other widget's copy is a new
    /// field. Rejects `permission-denied` without `doc.forms.modify`,
    /// `not-found` for a widget the form doesn't show.
    pub async fn duplicate_widgets(
        &self,
        widgets: Vec<AnnotationRef>,
        options: FormDuplicateOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<FormDuplicateResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let widgets = widgets.iter().map(annotation_ref_json).collect();
                    let c = open(c)?;
                    let options = options.to_json()?;
                    epdf_ffi::signalled(|signal| {
                        Ok(c.duplicate_widgets(widgets, options, Some(signal)))
                    })
                },
                |result| duplicate_result(&result),
            )
            .await?
    }

    /// Show a field at the same place on more pages (`repeat`), as one more
    /// widget of the field on each page or a new field on each, as one step
    /// to undo. A page the field already shows on is left alone. Rejects
    /// `permission-denied` without `doc.forms.modify`, `not-found` for a
    /// field or page the document lacks, `invalid-input` for a signature
    /// field or a field on no page.
    pub async fn repeat(
        &self,
        field: FormFieldRef,
        options: FormRepeatOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<FormRepeatResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let reference = field_ref_json(&field);
                    let c = open(c)?;
                    let options = options.to_json();
                    epdf_ffi::signalled(|signal| Ok(c.repeat(reference, options, Some(signal))))
                },
                |result| {
                    duplicate_result(&result).map(|r| FormRepeatResult {
                        fields: r.fields,
                        widgets: r.widgets,
                        widgets_json: r.widgets_json,
                        dropped_json: r.dropped_json,
                    })
                },
            )
            .await?
    }

    /// Whether `repeat` would take this field (`canRepeat`):
    /// `doc.forms.modify`, and the field shows on a page and is no signature
    /// field. `false` for a field the form doesn't have.
    pub async fn can_repeat(&self, field: FormFieldRef) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_repeat(&field_ref_json(&field)))).await
    }

    /// Fix a form other apps read differently. Resolves the repair's result
    /// as JSON (`FormRepairResult`).
    pub async fn repair(
        &self,
        bake_appearances: bool,
        cancel: Arc<CancelToken>,
    ) -> Result<String, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    Ok(open(c)?.repair(Some(json!({ "bakeAppearances": bake_appearances })), None))
                },
                |result| result.to_string(),
            )
            .await
    }

    /// What a click on a widget does.
    pub async fn activate_widget(
        &self,
        widget: AnnotationRef,
        cancel: Arc<CancelToken>,
    ) -> Result<FormActivationResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.activate_widget(annotation_ref_json(&widget), None)),
                |r| match r {
                    crate::WidgetActivationResult::Form(result) => {
                        FormActivationResult::Form { result: result.into() }
                    }
                    crate::WidgetActivationResult::Dispatched(_) => {
                        FormActivationResult::Dispatched
                    }
                },
            )
            .await
    }

    /// The document's groups (`listGroups`): the ones `set_groups` named, in
    /// that order, then the other groups the form's fields are in.
    pub async fn groups(&self) -> Result<Vec<FormGroup>, ViewerError> {
        self.cap.call(|c| Ok(groups_out(&open(c)?.list_groups()))).await
    }

    /// Say who this document's groups are, the whole list (`setGroups`); an
    /// empty list clears it. Fires `GroupsChanged`; the same list again
    /// changes nothing. Session state: nothing is written into the PDF.
    pub async fn set_groups(&self, groups: Vec<FormGroupInput>) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                let groups: Vec<Value> = groups.iter().map(FormGroupInput::to_json).collect();
                open(c)?.set_groups(&groups);
                Ok(())
            })
            .await
    }

    /// The group fields placed with a tool go in (`getDesignGroup`); `None`,
    /// where it starts, names none.
    pub async fn design_group(&self) -> Result<Option<String>, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.get_design_group())).await
    }

    /// Fields placed with a tool go into this group; `None` names none
    /// (`setDesignGroup`). Fires `DesignGroupChanged`. Refused with
    /// `permission-denied` for a group the session may not put a field in.
    pub async fn set_design_group(&self, group_id: Option<String>) -> Result<(), ViewerError> {
        self.cap.call(move |c| open(c)?.set_design_group(group_id.as_deref())).await
    }

    /// Whether the session may design the form and put a field in this
    /// group (`canSetGroup`).
    pub async fn can_set_group(&self, group_id: String) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_set_group(&group_id))).await
    }

    /// Put fields in a group, or with `None` take them out of theirs, as one
    /// step to undo (`moveToGroup`). Resolves the fields as they are now, in
    /// the order given. Rejects `permission-denied` without
    /// `doc.forms.modify` or for a group the session may not put a field in,
    /// `not-found` for a field the form doesn't have.
    pub async fn move_to_group(
        &self,
        fields: Vec<FormFieldRef>,
        group_id: Option<String>,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<FormField>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let refs = fields.iter().map(field_ref_json).collect();
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| Ok(c.move_to_group(refs, group_id, Some(signal))))
                },
                |result| {
                    Ok::<_, ViewerError>(fields_out(
                        result.get("fields").and_then(Value::as_array).map_or(&[], Vec::as_slice),
                    )?)
                },
            )
            .await?
    }

    /// Who fields placed with a tool are for (`getDesignAssignment`):
    /// `Unassigned` where it starts.
    pub async fn design_assignment(&self) -> Result<FormFieldAssignment, ViewerError> {
        self.cap
            .call(|c| Ok(FormFieldAssignment::from_json(Some(&open(c)?.get_design_assignment()))))
            .await
    }

    /// A field placed with a tool gets this assignment
    /// (`setDesignAssignment`). Fires `DesignGroupChanged`. Refused with
    /// `permission-denied` for one the session may not give (`can_assign`).
    pub async fn set_design_assignment(
        &self,
        assignment: FormFieldAssignment,
    ) -> Result<(), ViewerError> {
        self.cap.call(move |c| open(c)?.set_design_assignment(&assignment.to_json())).await
    }

    /// Whether the session may design the form and give a field this
    /// assignment (`canAssign`).
    pub async fn can_assign(&self, assignment: FormFieldAssignment) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_assign(&assignment.to_json()))).await
    }

    /// Say who fields are for, as one step to undo (`assign`). Resolves the
    /// fields as they are now, in the order given. Rejects
    /// `permission-denied` for an assignment the session may not give,
    /// `invalid-input` for `Anyone` on a field that can't be anyone's,
    /// `not-found` for a field the form doesn't have. Nothing changes when
    /// it rejects.
    pub async fn assign(
        &self,
        fields: Vec<FormFieldRef>,
        assignment: FormFieldAssignment,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<FormField>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let refs = fields.iter().map(field_ref_json).collect();
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| {
                        Ok(c.assign(refs, assignment.to_json(), Some(signal)))
                    })
                },
                |result| {
                    Ok::<_, ViewerError>(fields_out(
                        result.get("fields").and_then(Value::as_array).map_or(&[], Vec::as_slice),
                    )?)
                },
            )
            .await?
    }

    /// Whether the form is in design mode (`isDesigning`): its widgets are
    /// lent to the annotation plugin under a form design tool.
    pub async fn is_designing(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.is_designing())).await
    }

    /// What the form layer does now (`getLayerMode`).
    pub async fn layer_mode(&self) -> Result<FormLayerMode, ViewerError> {
        self.cap
            .call(|c| {
                Ok(match open(c)?.get_layer_mode() {
                    "design" => FormLayerMode::Design,
                    "show" => FormLayerMode::Show,
                    _ => FormLayerMode::Fill,
                })
            })
            .await
    }

    /// The purposes the plugin knows, each with its label in the viewer's
    /// language (`listPurposes`).
    pub async fn purposes(&self) -> Result<Vec<FormPurpose>, ViewerError> {
        self.cap
            .call(|c| {
                Ok(open(c)?
                    .list_purposes()
                    .iter()
                    .map(|p| FormPurpose {
                        id: p["id"].as_str().unwrap_or_default().into(),
                        label: p["label"].as_str().unwrap_or_default().into(),
                    })
                    .collect())
            })
            .await
    }

    /// What `validate` returns, and every value of yours one of its field's
    /// own rules refuses (`validateValues`): the format, validate and
    /// keystroke scripts run in a script realm of their own, one form at a
    /// time.
    pub async fn validate_values(
        &self,
        cancel: Arc<CancelToken>,
    ) -> Result<FormValuesValidation, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |c| {
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| Ok(c.validate_values(Some(signal))))
                },
                |result| values_validation(&result).map_err(ViewerError::from),
            )
            .await?
    }

    /// Fill in the session's own empty fields whose purpose the app has a
    /// value for, as one change and one step to undo (`prefill`).
    pub async fn prefill(
        &self,
        cancel: Arc<CancelToken>,
    ) -> Result<FormPrefillResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |c| {
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| Ok(c.prefill(Some(signal))))
                },
                |result| prefill_result(&result),
            )
            .await?
    }

    /// Put a picture into an image field, or with `None` take it out: the
    /// plugin's `setButtonImage` (#1178), a PNG, a JPEG or a one-page PDF.
    /// It is filling in: one change, one step to undo, the field's events,
    /// gated by the right to fill the field in. Refused with `invalid-input`
    /// for a push button that takes no image (`takes_image`) and any other
    /// family, `permission-denied` for a field the session may not fill or
    /// a signature locked, `not-found` for a field the form doesn't have.
    /// `set_button_image` is the engine's verb for any push button.
    pub async fn set_field_image(
        &self,
        field_ref: FormFieldRef,
        image: Option<Vec<u8>>,
        cancel: Arc<CancelToken>,
    ) -> Result<FormField, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let image = image.map(
                        |bytes| json!({ "source": epdf_kernel::bytes::Bytes(bytes).to_json() }),
                    );
                    let c = open(c)?;
                    epdf_ffi::signalled(|signal| {
                        Ok(c.set_button_image(field_ref_json(&field_ref), image, Some(signal)))
                    })
                },
                |result| field_result(&result),
            )
            .await?
    }

    /// Every field with a selected widget in design mode, in the
    /// selection's order, each once (`listSelectedFields`).
    pub async fn selected_fields(&self) -> Result<Vec<FormField>, ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.list_selected_fields().iter().map(|f| FormField::from_json(f)).collect()
            })
            .await
    }

    /// Where UI attaches to one box of a field (`getWidgetAnchor`); `None`
    /// for a box that isn't there, or shows nowhere.
    pub async fn widget_anchor(
        &self,
        widget: AnnotationRef,
    ) -> Result<Option<FormWidgetAnchor>, ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?
                    .get_widget_anchor(&annotation_ref_json(&widget))
                    .map(|anchor| {
                        Ok(FormWidgetAnchor {
                            page: page_of(anchor.get("page").unwrap_or(&Value::Null))?,
                            bounds: rect_of(anchor.get("bounds").unwrap_or(&Value::Null)),
                        })
                    })
                    .transpose()
            })
            .await
    }

    /// Whether the cursor is in this box (`isWidgetFocused`).
    pub async fn is_widget_focused(&self, widget: AnnotationRef) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.is_widget_focused(&annotation_ref_json(&widget)))).await
    }

    /// Whether you may read the form.
    pub async fn can_read(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_read())).await
    }

    /// Whether you may fill in this field. `false` for a field the form doesn't have, and for one a
    /// signed signature locked.
    pub async fn can_fill(&self, field_ref: FormFieldRef) -> Result<bool, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.can_fill(&field_ref_json(&field_ref)))).await
    }

    /// Whether you may add, change and remove fields.
    pub async fn can_design(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_design())).await
    }

    /// Whether an import may restore who created and filled in the fields it brings, instead of
    /// naming you.
    pub async fn can_restore_attribution(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_restore_attribution())).await
    }

    /// Whether you may write scripts, submit buttons and links into fields. Running a form's
    /// scripts never needs it.
    pub async fn can_write_scripts(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_write_scripts())).await
    }

    /// Listens to the submits of this document's form until you cancel the returned subscription or
    /// the document closes. While someone listens, a submit counts as taken; with nobody listening
    /// and no submit handler of the actions plugin, it is reported as one that nobody took.
    pub fn subscribe_submits(&self, listener: Arc<dyn FormSubmitListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |c| {
            let ending = listener.clone();
            slot.fill_until_end(
                c.lifetime(),
                || {
                    c.on_submitted(move |event| {
                        listener.on_submitted(FormSubmission::from_json(event)?);
                        Ok(())
                    })
                },
                move || ending.on_end(),
            );
        });
        subscription
    }

    /// Listens to this document's form events until you cancel the returned subscription or the
    /// document closes. Submits come through `subscribe_submits`.
    pub fn subscribe(&self, listener: Arc<dyn FormEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |c| {
            let ending = listener.clone();
            slot.fill_until_end(
                c.lifetime(),
                || {
                    let origin =
                        |e: &Value| e.get("origin").cloned().unwrap_or(Value::Null).to_string();
                    let field =
                        |e: &Value| FormField::from_json(e.get("field").unwrap_or(&Value::Null));
                    let l = listener.clone();
                    let value = c.on_value_changed(move |e| {
                        l.on_event(FormEvent::ValueChanged {
                            field: field(e)?,
                            origin_json: origin(e),
                        });
                        Ok(())
                    });
                    let l = listener.clone();
                    let created = c.on_field_created(move |e| {
                        l.on_event(FormEvent::FieldCreated {
                            field: field(e)?,
                            origin_json: origin(e),
                        });
                        Ok(())
                    });
                    let l = listener.clone();
                    let updated = c.on_field_updated(move |e| {
                        l.on_event(FormEvent::FieldUpdated {
                            field: field(e)?,
                            origin_json: origin(e),
                        });
                        Ok(())
                    });
                    let l = listener.clone();
                    let deleted = c.on_field_deleted(move |e| {
                        l.on_event(FormEvent::FieldDeleted {
                            field_ref: field_ref_of(e.get("ref").unwrap_or(&Value::Null))?,
                            origin_json: origin(e),
                        });
                        Ok(())
                    });
                    let l = listener.clone();
                    let rejected = c.on_validation_rejected(move |e| {
                        let messages = e
                            .get("issues")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|d| {
                                d.get("message").and_then(Value::as_str).map(str::to_string)
                            })
                            .collect();
                        l.on_event(FormEvent::ValidationRejected { field: field(e)?, messages });
                        Ok(())
                    });
                    let l = listener.clone();
                    let resynced = c.on_resynced(move |_| {
                        l.on_event(FormEvent::Resynced);
                        Ok(())
                    });
                    let l = listener.clone();
                    let focused = c.on_focus_changed(move |event| {
                        let field = event
                            .get("field")
                            .filter(|f| !f.is_null())
                            .map(FormField::from_json)
                            .transpose()?;
                        let widget =
                            annotation_ref_of(event.get("widget").unwrap_or(&Value::Null))?;
                        l.on_event(FormEvent::FocusChanged { field, widget });
                        Ok(())
                    });
                    let l = listener.clone();
                    let design_group = c.on_design_group_changed(move |event| {
                        let group_id =
                            event.get("groupId").and_then(Value::as_str).map(str::to_string);
                        let assignment = FormFieldAssignment::from_json(event.get("assignment"));
                        l.on_event(FormEvent::DesignGroupChanged { group_id, assignment });
                        Ok(())
                    });
                    let l = listener.clone();
                    let groups = c.on_groups_changed(move |event| {
                        let list = event.get("groups").and_then(Value::as_array);
                        let groups = groups_out(list.map_or(&[], Vec::as_slice));
                        l.on_event(FormEvent::GroupsChanged { groups });
                        Ok(())
                    });
                    let offs = [
                        value,
                        created,
                        updated,
                        deleted,
                        rejected,
                        resynced,
                        focused,
                        design_group,
                        groups,
                    ];
                    Unsubscribe::new(move || offs.iter().for_each(Unsubscribe::call))
                },
                move || ending.on_end(),
            );
        });
        subscription
    }
}

/// One entry of `set_values`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormValueEntry {
    /// The field.
    pub field_ref: FormFieldRef,
    /// The value to write.
    pub value: FormValueInput,
}

/// Which fields `fields` returns: every member optional.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormFilter {
    /// Only fields of this kind. Absent means every kind.
    #[uniffi(default = None)]
    pub family: Option<FormFieldFamily>,
    /// Fields with a widget on this page.
    #[uniffi(default = None)]
    pub page: Option<PageRef>,
    /// One full name.
    #[uniffi(default = None)]
    pub name: Option<String>,
}

impl FormFilter {
    fn to_json(&self) -> Value {
        let mut filter = Map::new();
        if let Some(family) = self.family {
            filter.insert("kind".into(), json!(family.as_str()));
        }
        if let Some(page) = self.page {
            filter.insert("page".into(), page_json(page));
        }
        if let Some(name) = &self.name {
            filter.insert("name".into(), json!(name));
        }
        Value::Object(filter)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use epdf_acrojs::{ScriptDiagnostic, ScriptDiagnosticCode};

    /// A refusal by the form's own scripts is a result, not an error.
    #[test]
    fn a_rejected_commit_is_a_result_not_an_error() {
        let rejected = crate::FormCommitResult {
            diagnostics: vec![ScriptDiagnostic {
                code: ScriptDiagnosticCode::InvalidFieldValue,
                message: "Enter a number".into(),
            }],
            ..crate::FormCommitResult::bare(crate::FormCommitStatus::Rejected, true)
        };
        assert_eq!(
            FormCommitResult::from(rejected),
            FormCommitResult {
                status: FormCommitStatus::Rejected,
                scripted: true,
                diagnostics: vec!["Enter a number".into()],
                error: None,
            }
        );
    }

    /// A checkbox or radio row says whether the field names its values in a
    /// list (`hasValuesList`); an older row without it reads `false`.
    #[test]
    fn a_toggle_row_reads_has_values_list() {
        let row = |kind: &str, list: Option<bool>| {
            let mut row = json!({
                "ref": { "kind": "objectNumber", "objectNumber": 7 }, "name": "choice",
                "kind": kind, "origin": "acroform", "readOnly": false, "required": false,
                "noExport": false, "value": "B", "checked": true, "exportValue": "B",
            });
            if let Some(list) = list {
                row["hasValuesList"] = json!(list);
            }
            FormField::from_json(&row).unwrap().detail
        };
        assert!(matches!(
            row("radio", Some(true)),
            FormFieldDetail::Radio { has_values_list: true, .. }
        ));
        assert!(matches!(
            row("radio", None),
            FormFieldDetail::Radio { has_values_list: false, .. }
        ));
        assert!(matches!(
            row("checkbox", Some(true)),
            FormFieldDetail::Checkbox { has_values_list: true, .. }
        ));
    }

    /// Repeat options go to the plugin as `{ pages, as? }`.
    #[test]
    fn repeat_options_are_written_as_the_plugin_reads_them() {
        let all = FormRepeatOptions { pages: FormRepeatPages::All, repeat_as: None };
        assert_eq!(all.to_json(), json!({ "pages": "all" }));
        let some = FormRepeatOptions {
            pages: FormRepeatPages::Pages {
                pages: vec![PageRef { page_object_number: 4 }, PageRef { page_object_number: 9 }],
            },
            repeat_as: Some(FormRepeatAs::Fields),
        };
        assert_eq!(
            some.to_json(),
            json!({ "pages": [{ "kind": "objectNumber", "objectNumber": 4 },
                { "kind": "objectNumber", "objectNumber": 9 }], "as": "fields" })
        );
        let boxes = FormRepeatOptions { repeat_as: Some(FormRepeatAs::Boxes), ..all };
        assert_eq!(boxes.to_json()["as"], "boxes");
    }

    /// `FormSnapshot::from_json` as it decoded a copy of the whole value.
    fn snapshot_from_a_copy(value: &Value) -> Result<FormSnapshot, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Dto {
            form_kind: FormKind,
            needs_appearances: bool,
            fields: Vec<Value>,
            #[serde(default)]
            widgets: Vec<Value>,
            #[serde(default)]
            calculation_order: Vec<Value>,
        }
        let dto: Dto = decode(value.clone())?;
        Ok(FormSnapshot {
            form_kind: dto.form_kind,
            needs_appearances: dto.needs_appearances,
            fields: fields_out(&dto.fields)?,
            calculation_order: dto
                .calculation_order
                .iter()
                .map(|r| if r.is_null() { Ok(None) } else { field_ref_of(r).map(Some) })
                .collect::<Result<_, Error>>()?,
            widgets_json: Value::Array(dto.widgets).to_string(),
        })
    }

    fn a_field() -> Value {
        json!({
            "ref": { "kind": "objectNumber", "objectNumber": 4 }, "name": "f", "kind": "text",
            "origin": "acroform", "readOnly": false, "required": true, "noExport": false,
            "value": "typed", "maxLength": 9,
            "widgets": [{ "ref": { "kind": "objectNumber", "objectNumber": 5,
                                   "page": { "kind": "objectNumber", "objectNumber": 1 } },
                          "objectNumber": 5, "page": { "kind": "objectNumber", "objectNumber": 1 } }],
        })
    }

    /// Read in place, a snapshot and a field decode as a copy of them did:
    /// the same records, and the same refusals word for word.
    #[test]
    fn decoding_in_place_accepts_and_refuses_as_a_copy_did() {
        let whole = json!({
            "formKind": "acroform", "needsAppearances": false, "fields": [a_field()],
            "widgets": [{ "subtype": "widget", "rect": { "x": 1.5 } }],
            "calculationOrder": [null, { "kind": "objectNumber", "objectNumber": 4 }],
        });
        let with = |key: &str, member: Value| {
            let mut value = whole.clone();
            value[key] = member;
            value
        };
        let without = |key: &str| {
            let mut value = whole.clone();
            value.as_object_mut().unwrap().shift_remove(key);
            value
        };
        let mut bad_field = a_field();
        bad_field["readOnly"] = json!("no");
        let snapshots = [
            whole.clone(),
            without("widgets"),
            without("calculationOrder"),
            without("fields"),
            with("fields", json!({})),
            with("fields", json!([bad_field])),
            with("widgets", Value::Null),
            with("widgets", json!("rows")),
            with("calculationOrder", json!([7])),
            with("formKind", json!("pdf")),
            with("needsAppearances", json!(1)),
            json!([]),
            Value::Null,
        ];
        for value in &snapshots {
            assert_eq!(
                format!("{:?}", FormSnapshot::from_json(value)),
                format!("{:?}", snapshot_from_a_copy(value)),
                "{value}"
            );
        }
        assert!(FormSnapshot::from_json(&whole).is_ok(), "{:?}", FormSnapshot::from_json(&whole));
        let mut fields = vec![a_field(), json!(7), json!({ "name": "f" })];
        for (key, member) in
            [("widgets", json!([{}])), ("maxLength", json!(1.5)), ("kind", json!(3))]
        {
            let mut field = a_field();
            field[key] = member;
            fields.push(field);
        }
        for field in &fields {
            let in_place = FieldDto::deserialize(field).map(|_| ()).map_err(|e| e.to_string());
            let copied = serde_json::from_value::<FieldDto>(field.clone())
                .map(|_| ())
                .map_err(|e| e.to_string());
            assert_eq!(in_place, copied, "{field}");
            assert_eq!(
                format!("{:?}", FormField::from_json(field)),
                format!(
                    "{:?}",
                    decode::<FieldDto>(field.clone()).and_then(|_| FormField::from_json(field))
                ),
            );
        }
    }

    /// A radio button's item says where it comes in its group; an item with
    /// no frame (`box: null`) is laid out in the rect it stands in, unturned.
    #[test]
    fn a_radio_item_reads_its_place_in_the_group() {
        let item = json!({
            "fieldRef": { "kind": "objectNumber", "objectNumber": 4 }, "annotObjectNumber": 5,
            "annotationRef": null, "groupId": null, "canFill": true, "required": true,
            "empty": true, "accent": null, "box": null, "rotation": null,
            "rect": { "x": 1, "y": 2, "width": 3, "height": 4 }, "look": {}, "disabled": false,
            "label": "Plan: monthly", "control": "toggle", "kind": "radio", "checked": false,
            "exportValue": "monthly", "inGroup": { "position": 2, "size": 3 },
        });
        let read = fill_item(&item).unwrap();
        assert_eq!(read.frame, read.bounds);
        assert_eq!(read.rotation, 0.0);
        assert!(read.required && read.empty && read.accent.is_none());
        assert!(matches!(
            read.control,
            FormFillControl::Toggle {
                radio: true,
                in_group: Some(FormGroupPosition { position: 2, size: 3 }),
                ..
            }
        ));
        let mut unknown = item.clone();
        unknown["inGroup"] = Value::Null;
        assert!(matches!(
            fill_item(&unknown).unwrap().control,
            FormFillControl::Toggle { in_group: None, .. }
        ));
    }

    #[test]
    fn a_format_reads_and_writes_in_the_engines_spelling() {
        for (format, written) in [
            (
                FormFieldFormat::Date { pattern: "d/m/yy".into() },
                json!({ "kind": "date", "pattern": "d/m/yy" }),
            ),
            (
                FormFieldFormat::Time { pattern: "h:MM tt".into() },
                json!({ "kind": "time", "pattern": "h:MM tt" }),
            ),
            (FormFieldFormat::Other, json!({ "kind": "other" })),
        ] {
            assert_eq!(format.to_json(), written);
            assert_eq!(FormFieldFormat::from_json(&written), Some(format));
        }
        assert_eq!(FormFieldFormat::from_json(&Value::Null), None);
        assert_eq!(
            FormFieldFormat::from_json(&json!({ "kind": "number" })),
            Some(FormFieldFormat::Other)
        );
    }

    #[test]
    fn refs_are_written_in_the_current_spelling() {
        let field = FormFieldRef::ObjectNumber { field_object_number: 7 };
        assert_eq!(field_ref_json(&field), json!({ "kind": "objectNumber", "objectNumber": 7 }));
        assert_eq!(field_ref_of(&field_ref_json(&field)).unwrap(), field);
    }
}

mod settings;
pub use settings::*;

mod editing;
pub use editing::{
    FormCalculationPosition, FormFieldPanelSettings, FormSettingControl, FormSettingProperty,
    FormWidgetRecord,
};
