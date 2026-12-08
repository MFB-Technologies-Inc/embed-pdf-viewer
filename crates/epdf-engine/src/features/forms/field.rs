//! Creating, changing and removing a form field and its widgets.
//!
//! G12. Ports the structural half of
//! `services/src/features/forms/FormMutator.ts` (`createField`,
//! `updateField`, `reorderCalculations`, `followCalculateScript`,
//! `deleteField`, `addWidget`, `detachWidget`, `assertPatchFitsFamily`,
//! `onStateOf`), `internal/authorWidget.ts`, `internal/fieldFlagBits.ts`,
//! `internal/fieldAttribution.ts` (`stampFieldCreation`, `writeFieldGroup`,
//! `writeFieldForAnyone`, `writeFieldPurpose`, `writeFieldPlaceholder`),
//! and the core rules they run: `core/src/forms/draft.ts`, `patch.ts`,
//! `placement.ts` (`placedWidgetOf`), `widgets.ts` (`fitWidgetToFamily`) and
//! `predict.ts` (`defaultEntryOfDraft`, `formFieldAfter`). The change ops of
//! [`crate::features::changes::fields`] run them.
//!
//! # A field and its widgets are born apart and joined
//!
//! `EPDFForm_CreateField` makes the FIELD: a dictionary in `/AcroForm
//! /Fields` with a name, a family and no geometry. What a reader sees on a
//! page is a WIDGET, which is an annotation, born through the annotation
//! plane (`EPDFPage_CreateAnnotRaw`). Adoption (`EPDFForm_AttachWidget`)
//! ties them together and draws the widget's appearance.
//!
//! # All of it, or none
//!
//! Everything a caller can get wrong is checked before the first write; a
//! failure after it aborts the layer transaction the write runs in, so a
//! refused draft creates nothing.
//!
//! # The family-defining bits are not patchable
//!
//! `/Ff` bit 16 makes a radio, bit 17 a push button and bit 18 a combo box.
//! `EPDFForm_CreateField` sets them and the setter refuses them afterwards,
//! so [`FieldFlags`] does not name them.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::features::forms::format::{
    FormFieldFormat, checked_purpose, format_write_of, formats_equal, scripts_of_format,
};
use pdfium::{CreatableFieldFamily, Document};

use super::assignment::{FieldAssignment, assignment_after, draft_assignment};
use super::calculation::{
    OrderChange, read_calculation_order, same_order, write_calculation_order,
};
use super::placeholder::checked_placeholder;
use super::snapshot::{
    FormFieldDto, FormFieldFamily, FormFieldKind, FormFieldOption, FormFieldRef, FormValueEntry,
    FormWidgetRef, KEY_FOR_ANYONE, read_for_anyone_entry,
};
use super::takes_image::{
    assert_takes_image_draft, assert_takes_image_read, image_field_widget_actions, press_write_of,
    takes_image_write_of,
};
use super::write::{FormMutator, load_model, read_at, read_field_back, resolve};
use crate::access::OwnedDocument;
use crate::auth::scope::IdentityClaims;
use crate::cancel::CancelToken;
use crate::dto::Patch;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::actions::write::{
    FieldActionsPatch, WidgetActionsPatch, write_field_scripts, write_widget_actions,
};
use crate::features::annotation::write::context::AnnotationWriteContext;
use crate::features::annotation::write::widget::{
    WIDGET_STYLE_NAMES, WidgetStyle, apply_widget_style, read_style_field,
};
use crate::geom::{PdfRect, PdfRotation, normalize_pdf_rect};
use crate::identity::{AnnotationRef, PageObjectNumber};
use crate::page_space::{Coordinates, PdfCoordinates};

/// The `/Ff` bits a draft or a patch may set (`FIELD_FLAG_BITS`).
///
/// Optional booleans rather than a word: `Some(true)` sets the bit,
/// `Some(false)` clears it, `None` leaves it alone. A word would have no way
/// to say the third thing, and a field's `/Ff` carries bits this build does
/// not model that a whole-word write would drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FieldFlags {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_export: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub no_toggle_to_off: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multi_select: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comb: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radios_in_unison: Option<bool>,
}

impl FieldFlags {
    /// The bits to set and the bits to clear (`flagMasks`).
    ///
    /// The shifts are 0-based and the spec's bit numbers are 1-based, which
    /// is where a table read straight off §12.7.4 goes wrong by one.
    pub fn masks(self) -> (u32, u32) {
        /// One bit: how to read it off the struct, and where it sits.
        type Bit = (fn(&FieldFlags) -> Option<bool>, u32);
        const BITS: [Bit; 10] = [
            (|f| f.read_only, 1 << 0),
            (|f| f.required, 1 << 1),
            (|f| f.no_export, 1 << 2),
            (|f| f.multiline, 1 << 12),
            (|f| f.password, 1 << 13),
            (|f| f.no_toggle_to_off, 1 << 14),
            (|f| f.edit, 1 << 18),
            (|f| f.multi_select, 1 << 21),
            (|f| f.comb, 1 << 24),
            (|f| f.radios_in_unison, 1 << 25),
        ];
        let mut set = 0;
        let mut clear = 0;
        for (read, bit) in BITS {
            match read(&self) {
                Some(true) => set |= bit,
                Some(false) => clear |= bit,
                None => {}
            }
        }
        (set, clear)
    }
}

/// One choice of a combo box or a list box at authoring time
/// (`FormFieldOptionInput`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldOptionInput {
    /// What a reader shows.
    pub label: String,
    /// What a value write and an export use.
    pub value: String,
}

/// The families a draft makes: every family but `unknown`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CreatableFamily {
    Text,
    Checkbox,
    Radio,
    Combobox,
    Listbox,
    Pushbutton,
    Signature,
}

impl CreatableFamily {
    fn native(self) -> CreatableFieldFamily {
        match self {
            Self::Text => CreatableFieldFamily::Text,
            Self::Checkbox => CreatableFieldFamily::Checkbox,
            Self::Radio => CreatableFieldFamily::Radio,
            Self::Combobox => CreatableFieldFamily::Combobox,
            Self::Listbox => CreatableFieldFamily::Listbox,
            Self::Pushbutton => CreatableFieldFamily::Pushbutton,
            Self::Signature => CreatableFieldFamily::Signature,
        }
    }

    pub fn family(self) -> FormFieldFamily {
        match self {
            Self::Text => FormFieldFamily::Text,
            Self::Checkbox => FormFieldFamily::Checkbox,
            Self::Radio => FormFieldFamily::Radio,
            Self::Combobox => FormFieldFamily::Combobox,
            Self::Listbox => FormFieldFamily::Listbox,
            Self::Pushbutton => FormFieldFamily::Pushbutton,
            Self::Signature => FormFieldFamily::Signature,
        }
    }
}

/// A default as a draft or a patch gives it: one string for a text field
/// or a dropdown, option values for a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DefaultValueInput {
    One(String),
    Many(Vec<String>),
}

impl DefaultValueInput {
    fn values(&self) -> Vec<String> {
        match self {
            Self::One(value) => vec![value.clone()],
            Self::Many(values) => values.clone(),
        }
    }
}

/// Where a widget goes and how it looks (`WidgetPlacement<C>`): its page,
/// its place (`rect`, where it stands, or `box`, the frame its contents are
/// laid out in before the turn), its turn, a toggle's export value, its
/// actions, and the style fields a widget's update takes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound = "")]
pub struct WidgetPlacement<C: Coordinates = PdfCoordinates> {
    #[serde(with = "crate::identity::page_ref")]
    pub page: PageObjectNumber,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<C::Rect>,
    #[serde(default, rename = "box", skip_serializing_if = "Option::is_none")]
    pub content_box: Option<C::Rect>,
    /// Degrees clockwise, a quarter turn; kept as sent so a turn that isn't
    /// one is the placement's refusal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export_value: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<WidgetActionsPatch<C::Destination>>,
    /// The style fields, as sent ([`WIDGET_STYLE_NAMES`]).
    #[serde(flatten)]
    pub style: Map<String, Value>,
}

/// What `forms.create` takes (`FormFieldDraft<C>`). The worker does not
/// check a draft against its family's schema: a member another family has
/// is written, and the native write refuses what the field can't hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound = "")]
pub struct FormFieldDraft<C: Coordinates = PdfCoordinates> {
    /// `kind` on the wire (c4b286a69).
    #[serde(rename = "kind")]
    pub family: CreatableFamily,
    /// The dotted fully qualified name. Missing ancestors are created and a
    /// sibling collision is refused.
    pub name: String,
    /// The `/Ff` bits, at the top level of the wire object.
    #[serde(flatten)]
    pub flags: FieldFlags,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alternate_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mapping_name: Option<String>,
    /// The group the field goes in, as sent: the shorthand for
    /// `assignment`, a group id for that group and `null` for `unassigned`.
    /// Not with `assignment` ([`draft_assignment`]).
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    pub group_id: Patch<Value>,
    /// Who fills the field in, as sent: checked by [`draft_assignment`].
    /// Left out, `unassigned`.
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    pub assignment: Patch<Value>,
    /// What the field's value means, as sent: checked by
    /// [`checked_purpose`]. Left out or `null`, the field has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<Value>,
    /// The text to show in the field while it is empty, as sent: checked by
    /// [`checked_placeholder`]. Left out or `null`, the field has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<Value>,
    /// A text field's or a dropdown's format, as sent: checked by
    /// [`format_write_of`]. Left out or `null`, the field has none.
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    pub format: Patch<Value>,
    /// A push button's: make it an image field (#1177), as sent: checked by
    /// [`takes_image_write_of`]. The engine writes Acrobat's import-icon
    /// script as each widget's activation action, so it takes no
    /// `doc.forms.script`.
    #[serde(default, skip_serializing_if = "Patch::is_keep")]
    pub takes_image: Patch<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<FieldActionsPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<DefaultValueInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_length: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<FieldOptionInput>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widgets: Option<Vec<WidgetPlacement<C>>>,
}

impl<C: Coordinates> FormFieldDraft<C> {
    /// `draftAssignment`: who the new field is for, checked.
    pub fn assignment(&self) -> Result<FieldAssignment, EngineError> {
        draft_assignment(self.family.family(), &self.group_id, &self.assignment)
    }

    /// `draftWritesScripts`: a script among its actions, or a widget action
    /// that holds JavaScript, a submit or a link.
    pub fn writes_scripts(&self) -> bool {
        self.actions.as_ref().is_some_and(FieldActionsPatch::writes_scripts)
            || self
                .widgets
                .iter()
                .flatten()
                .any(|w| w.actions.as_ref().is_some_and(WidgetActionsPatch::writes_scripts))
    }
}

/// What `forms.update` changes (`FormFieldPatch`): the settings it names.
/// `kind` is optional (the ref says it); when given it must match.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FormFieldPatch {
    /// `kind` on the wire (c4b286a69).
    #[serde(rename = "kind", skip_serializing_if = "Option::is_none")]
    pub family: Option<FormFieldFamily>,
    /// The field's own `/T` segment. Reparenting is not supported.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(flatten)]
    pub flags: FieldFlags,
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub alternate_name: Patch<String>,
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub mapping_name: Patch<String>,
    /// Move the field to a group, as sent: the shorthand for `assignment`,
    /// a group id for that group and `Clear` for `unassigned`, whatever the
    /// field's assignment was. Not with `assignment` ([`assignment_after`]).
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub group_id: Patch<Value>,
    /// Who fills the field in, from any assignment, as sent: checked by
    /// [`assignment_after`].
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub assignment: Patch<Value>,
    /// What the field's value means, as sent; `Clear` takes it away.
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub purpose: Patch<Value>,
    /// The text shown in the field while it is empty, as sent; `Clear`
    /// takes the placeholder away.
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub placeholder: Patch<Value>,
    /// A text field's or a dropdown's format, as sent; `Clear` removes its
    /// format and keystroke scripts.
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub format: Patch<Value>,
    /// A push button's: whether it is an image field (#1177), as sent:
    /// checked by [`takes_image_write_of`]. `true` writes the import-icon
    /// script on each widget whose press is free, `false` takes it off each
    /// widget whose press is exactly it.
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub takes_image: Patch<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actions: Option<FieldActionsPatch>,
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub default_value: Patch<DefaultValueInput>,
    /// `Clear` removes the limit; a limit below the current value's length
    /// is refused.
    #[serde(skip_serializing_if = "Patch::is_keep")]
    pub max_length: Patch<f64>,
    /// Replace the option list; the selection is re-synced.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<FieldOptionInput>>,
}

impl FormFieldPatch {
    /// A patch as the wire sends it, checked against the field's family
    /// (`assertPatchFitsFamily`) first, on the members it names.
    pub fn of_wire(
        patch: &Map<String, Value>,
        family: FormFieldFamily,
    ) -> Result<Self, EngineError> {
        assert_patch_fits_family(patch, family)?;
        serde_json::from_value(Value::Object(patch.clone())).map_err(|e| {
            EngineError::with_message(
                EngineErrorCode::InvalidArg,
                format!("the patch is not the shape a field update takes: {e}"),
            )
        })
    }
}

/// The patch members every family has (`PATCH_BASE_MEMBERS`).
const PATCH_BASE_MEMBERS: [&str; 12] = [
    "kind",
    "name",
    "readOnly",
    "required",
    "noExport",
    "alternateName",
    "mappingName",
    "groupId",
    "assignment",
    "purpose",
    "placeholder",
    "actions",
];

/// The members each family's patch adds (`PATCH_FAMILY_MEMBERS`).
fn patch_family_members(family: FormFieldFamily) -> &'static [&'static str] {
    match family {
        FormFieldFamily::Text => {
            &["defaultValue", "maxLength", "multiline", "password", "comb", "format"]
        }
        FormFieldFamily::Radio => &["radiosInUnison", "noToggleToOff"],
        FormFieldFamily::Combobox => &["edit", "defaultValue", "options", "format"],
        FormFieldFamily::Listbox => &["multiSelect", "options", "defaultValue"],
        FormFieldFamily::Pushbutton => &["takesImage"],
        _ => &[],
    }
}

/// `assertPatchFitsFamily`: a patch names no family (the ref says it) or the
/// field's own, and sets only members that family has; a list's default is
/// option values, a text field's or a dropdown's one string.
fn assert_patch_fits_family(
    patch: &Map<String, Value>,
    family: FormFieldFamily,
) -> Result<(), EngineError> {
    let invalid = |message: String, field: &str| {
        EngineError::with_message(EngineErrorCode::InvalidArg, message)
            .with_details(serde_json::json!({ "field": field }))
    };
    if let Some(named) = patch.get("kind") {
        let named_family = serde_json::from_value::<FormFieldFamily>(named.clone()).ok();
        if named_family != Some(family) {
            return Err(invalid(
                format!(
                    "patch family '{}' does not match field family '{}'",
                    named.as_str().unwrap_or_default(),
                    family_name(family)
                ),
                "kind",
            ));
        }
    }
    let own = patch_family_members(family);
    for member in patch.keys() {
        if !PATCH_BASE_MEMBERS.contains(&member.as_str()) && !own.contains(&member.as_str()) {
            return Err(invalid(
                format!("'{member}' does not apply to a {} field", family_name(family)),
                member,
            ));
        }
    }
    if let Some(default) = patch.get("defaultValue").filter(|value| !value.is_null())
        && default.is_array() != (family == FormFieldFamily::Listbox)
    {
        return Err(invalid(
            if family == FormFieldFamily::Listbox {
                "a list's defaultValue is a list of option values".to_owned()
            } else {
                format!("a {} field's defaultValue is one string", family_name(family))
            },
            "defaultValue",
        ));
    }
    Ok(())
}

/// A family as upstream spells it in a message.
fn family_name(family: FormFieldFamily) -> String {
    serde_json::to_value(family)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| "unknown".to_owned())
}

/// A placement once resolved (`PlacedWidget`): where the widget stands, its
/// turn, and its style and actions read into their types.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedWidget {
    pub page: PageObjectNumber,
    pub rect: PdfRect,
    pub rotation: Option<PdfRotation>,
    pub export_value: Option<String>,
    pub actions: Option<WidgetActionsPatch>,
    pub style: WidgetStyle,
}

/// `fitWidgetToFamily`: `/MK /CA` is a push button's caption and a
/// checkbox's or radio button's symbol (`checkStyle`), and `/MK /TP` a push
/// button's layout, so each goes on its own family's widgets only: on
/// another widget a `null` (as its row reads) is dropped, and a value is
/// refused. A push button's widget always has a layout, so `null` there is
/// refused.
pub fn fit_widget_to_family(
    family: FormFieldFamily,
    mut value: Map<String, Value>,
) -> Result<Map<String, Value>, EngineError> {
    let toggle = matches!(family, FormFieldFamily::Checkbox | FormFieldFamily::Radio);
    let button = family == FormFieldFamily::Pushbutton;
    if button && value.get("layout").is_some_and(Value::is_null) {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a push button's widget always has a layout: 'caption' shows its caption alone",
        )
        .with_details(serde_json::json!({ "field": "layout" })));
    }
    for (key, takes, whose) in [
        ("caption", button, "a push button's"),
        ("layout", button, "a push button's"),
        ("checkStyle", toggle, "a checkbox's or radio button's"),
    ] {
        let Some(given) = value.get(key) else { continue };
        if takes {
            continue;
        }
        if !given.is_null() {
            let widget = if family == FormFieldFamily::Unknown {
                "this widget".to_owned()
            } else {
                format!("a {} field's widget", family_name(family))
            };
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                format!("'{key}' applies to {whose} widgets, not to {widget}"),
            )
            .with_details(serde_json::json!({ "field": key })));
        }
        value.remove(key);
    }
    Ok(value)
}

/// `placedWidgetOf` (after `fitWidgetToFamily`): a placement as the file
/// holds it, `/Rect` where the widget stands and its turn. A `box` given is
/// turned into the rect it stands in; without one, `rect` is that place.
/// Refused: a placement with neither, and a turn that isn't a quarter turn.
pub fn placed_widget_of(
    family: FormFieldFamily,
    placement: &WidgetPlacement,
) -> Result<PlacedWidget, EngineError> {
    let style_fields = fit_widget_to_family(family, placement.style.clone())?;
    let mut style = WidgetStyle::default();
    for (name, value) in &style_fields {
        if WIDGET_STYLE_NAMES.contains(&name.as_str()) {
            read_style_field("widget placement", name, value, &mut style)?;
        }
    }
    let rotation = match placement.rotation {
        None => None,
        Some(degrees) => {
            if ![0.0, 90.0, 180.0, 270.0].contains(&degrees) {
                return Err(EngineError::with_message(
                    EngineErrorCode::InvalidArg,
                    format!("a widget turns by a quarter turn (0, 90, 180 or 270), not {degrees}"),
                )
                .with_details(serde_json::json!({ "field": "rotation" })));
            }
            crate::features::annotation::write::widget::quarter_turn(degrees).flatten()
        }
    };
    let rect = match (placement.content_box, placement.rect) {
        (Some(content_box), _) => {
            let content_box = normalize_pdf_rect(content_box);
            match rotation {
                Some(turn) => {
                    crate::geom::pdf_rect_turned_bounds(content_box, f64::from(turn.degrees()))
                }
                None => content_box,
            }
        }
        (None, Some(rect)) => rect,
        (None, None) => {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "a widget's placement needs its `rect` or its `box`",
            )
            .with_details(serde_json::json!({ "field": "rect" })));
        }
    };
    Ok(PlacedWidget {
        page: placement.page,
        rect,
        rotation,
        export_value: placement.export_value.clone(),
        actions: placement.actions.clone(),
        style,
    })
}

/// `onStateOf`: the on-state a new widget of a `family` field gets, its
/// export value. A radio button needs one other than `Off`; a checkbox's is
/// `Yes` when left out; other families take none.
fn on_state_of(family: FormFieldFamily, placement: &PlacedWidget) -> Result<String, EngineError> {
    let invalid = |message: String| {
        EngineError::with_message(EngineErrorCode::InvalidArg, message)
            .with_details(serde_json::json!({ "field": "exportValue" }))
    };
    if !matches!(family, FormFieldFamily::Checkbox | FormFieldFamily::Radio) {
        if placement.export_value.is_some() {
            return Err(invalid(format!(
                "'exportValue' applies to checkbox and radio widgets, not a {} field's",
                family_name(family)
            )));
        }
        return Ok(String::new());
    }
    let value = placement
        .export_value
        .clone()
        .or_else(|| (family == FormFieldFamily::Checkbox).then(|| "Yes".to_owned()))
        .filter(|value| !value.is_empty() && value != "Off");
    value.ok_or_else(|| {
        invalid(if family == FormFieldFamily::Radio {
            "every radio button needs an exportValue other than \"Off\"".to_owned()
        } else {
            "a checkbox's exportValue can't be \"Off\"".to_owned()
        })
    })
}

/// `preflightPlacement`: check a placement before anything is written;
/// answers its page index.
fn preflight_placement(owned: &OwnedDocument, placed: &PlacedWidget) -> Result<u32, EngineError> {
    let page_index = owned.page_index(placed.page)?;
    let PdfRect { left, bottom, right, top } = placed.rect;
    if ![left, bottom, right, top].iter().all(|edge| edge.is_finite()) {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "widget rect must be finite numbers",
        )
        .with_details(serde_json::json!({ "field": "rect" })));
    }
    Ok(page_index)
}

/// `assertChoiceDefault`: a choice field's default is option values, each
/// once, and one unless it's a multi-select list; an editable dropdown's may
/// be free text.
fn assert_choice_default(
    family: FormFieldFamily,
    multi_select: bool,
    edit: bool,
    options: &[FormFieldOption],
    values: &[String],
) -> Result<(), EngineError> {
    let invalid = |message: String| {
        EngineError::with_message(EngineErrorCode::InvalidArg, message)
            .with_details(serde_json::json!({ "field": "defaultValue" }))
    };
    let unique: std::collections::BTreeSet<&String> = values.iter().collect();
    if unique.len() != values.len() {
        return Err(invalid("the default values must not repeat".to_owned()));
    }
    let list = family == FormFieldFamily::Listbox;
    if values.len() > 1 && !(list && multi_select) {
        return Err(invalid(format!(
            "a {} has one default",
            if list { "list without multiSelect" } else { "dropdown" }
        )));
    }
    let free_text = family == FormFieldFamily::Combobox && edit;
    if let Some(unknown) =
        values.iter().find(|value| !options.iter().any(|option| &option.value == *value))
        && !free_text
    {
        return Err(invalid(format!(
            "'{unknown}' is not an option value of the {}",
            if list { "list" } else { "dropdown" }
        )));
    }
    Ok(())
}

fn option_of(input: &FieldOptionInput) -> FormFieldOption {
    FormFieldOption { label: input.label.clone(), value: input.value.clone(), selected: false }
}

/// `values` that are option values, in option order (`inOptionOrder`).
fn in_option_order(options: &[FormFieldOption], values: &[String]) -> Vec<String> {
    super::value::matched_indexes(options, values)
        .into_iter()
        .map(|at| options[at].value.clone())
        .collect()
}

/// `defaultEntryOfDraft`: the default (`/DV`) a draft gives its field: a
/// text field's or dropdown's one value, a list box's option values in
/// option order; none without one.
pub fn default_entry_of_draft<C: Coordinates>(
    draft: &FormFieldDraft<C>,
) -> Result<FormValueEntry, EngineError> {
    let options: Vec<FormFieldOption> = draft.options.iter().flatten().map(option_of).collect();
    let family = draft.family.family();
    if matches!(draft.family, CreatableFamily::Combobox | CreatableFamily::Listbox)
        && let Some(default) = &draft.default_value
    {
        assert_choice_default(
            family,
            draft.flags.multi_select == Some(true),
            draft.flags.edit == Some(true),
            &options,
            &default.values(),
        )?;
    }
    let one = |default: &DefaultValueInput| match default {
        DefaultValueInput::One(value) => Ok(FormValueEntry::Scalar { value: value.clone() }),
        DefaultValueInput::Many(_) => Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("a {} field's defaultValue is one string", family_name(family)),
        )
        .with_details(serde_json::json!({ "field": "defaultValue" }))),
    };
    match draft.family {
        CreatableFamily::Text | CreatableFamily::Combobox => match &draft.default_value {
            Some(default) => one(default),
            None => Ok(FormValueEntry::None),
        },
        CreatableFamily::Listbox => {
            let values = match &draft.default_value {
                None => Vec::new(),
                Some(DefaultValueInput::Many(values)) => values.clone(),
                Some(DefaultValueInput::One(_)) => {
                    return Err(EngineError::with_message(
                        EngineErrorCode::InvalidArg,
                        "a list's defaultValue is a list of option values",
                    )
                    .with_details(serde_json::json!({ "field": "defaultValue" })));
                }
            };
            Ok(super::value::choice_entry_of(&in_option_order(&options, &values)))
        }
        _ => Ok(FormValueEntry::None),
    }
}

/// `formFieldAfter`, the half a field update writes: the default and the
/// options a patch names, and the selection that goes with new options (the
/// fields a write reads back say the rest). A new name, the flags and the
/// names are written as given.
pub fn form_field_after(
    current: &FormFieldDto,
    patch: &FormFieldPatch,
) -> Result<FormFieldDto, EngineError> {
    let mut field = current.clone();
    if let FormFieldKind::Text { max_length, default_value, .. } = &mut field.kind {
        match &patch.max_length {
            Patch::Keep => {}
            Patch::Clear => *max_length = None,
            Patch::Set(limit) => *max_length = Some(*limit as i32),
        }
        match &patch.default_value {
            Patch::Keep => {}
            Patch::Clear => {
                *default_value = String::new();
                field.base.default_value_entry = FormValueEntry::None;
            }
            Patch::Set(default) => {
                let value = match default {
                    DefaultValueInput::One(value) => value.clone(),
                    DefaultValueInput::Many(_) => {
                        return Err(EngineError::with_message(
                            EngineErrorCode::InvalidArg,
                            "a text field's defaultValue is one string",
                        )
                        .with_details(serde_json::json!({ "field": "defaultValue" })));
                    }
                };
                *default_value = value.clone();
                field.base.default_value_entry = FormValueEntry::Scalar { value };
            }
        }
    }
    if matches!(field.kind, FormFieldKind::Combobox { .. } | FormFieldKind::Listbox { .. }) {
        if let Some(options) = &patch.options {
            field = with_options(&field, options.iter().map(option_of).collect());
        }
        let defaults = match &patch.default_value {
            Patch::Keep => None,
            Patch::Clear => Some(Vec::new()),
            Patch::Set(default) => Some(default.values()),
        };
        if let Some(values) = defaults {
            let (multi_select, edit, options) = match &field.kind {
                FormFieldKind::Listbox { multi_select, options, .. } => {
                    (*multi_select, false, options.clone())
                }
                FormFieldKind::Combobox { edit, options, .. } => (false, *edit, options.clone()),
                _ => (false, false, Vec::new()),
            };
            assert_choice_default(field.base.family, multi_select, edit, &options, &values)?;
            field = with_default(&field, &values, false);
        }
    }
    Ok(field)
}

/// `withOptions`: a choice field with new options: what is still an option
/// stays selected, and stays its default.
fn with_options(field: &FormFieldDto, options: Vec<FormFieldOption>) -> FormFieldDto {
    let exports: Vec<String> = options.iter().map(|option| option.value.clone()).collect();
    let keeps_free_text = matches!(field.kind, FormFieldKind::Combobox { edit: true, .. });
    let current = match &field.kind {
        FormFieldKind::Combobox { value, .. } if value.is_empty() => Vec::new(),
        FormFieldKind::Combobox { value, .. } => vec![value.clone()],
        FormFieldKind::Listbox { selected_values, .. } => selected_values.clone(),
        _ => Vec::new(),
    };
    let kept = kept_values(&current, &exports, keeps_free_text);
    let mut listed = field.clone();
    match &mut listed.kind {
        FormFieldKind::Listbox { options: list, top_index, .. } => {
            // A list box's top row stays among its options.
            *top_index = (*top_index).min(options.len().saturating_sub(1) as u32);
            *list = options;
        }
        FormFieldKind::Combobox { options: list, .. } => *list = options,
        _ => {}
    }
    let reselected = super::value::choice_field_with(&listed, &kept);
    if field.base.default_value_entry == FormValueEntry::None {
        return reselected;
    }
    let defaults = match &field.base.default_value_entry {
        FormValueEntry::Scalar { value } => vec![value.clone()],
        FormValueEntry::Array { values } => values.clone(),
        _ => Vec::new(),
    };
    let kept_defaults = kept_values(&defaults, &exports, keeps_free_text);
    with_default(&reselected, &kept_defaults, true)
}

/// `keptValues`: the values still among `exports`; free text survives when
/// nothing else does.
fn kept_values(values: &[String], exports: &[String], keep_free_text: bool) -> Vec<String> {
    let kept: Vec<String> = values.iter().filter(|v| exports.contains(v)).cloned().collect();
    if kept.is_empty() && keep_free_text && !values.is_empty() {
        return values.to_vec();
    }
    kept
}

/// `withDefault`: a choice field's default set to `values` (option order; a
/// dropdown's free text as it is). `filtered`: what new options left of the
/// old default, where none left is an empty default rather than none.
fn with_default(field: &FormFieldDto, values: &[String], filtered: bool) -> FormFieldDto {
    let mut after = field.clone();
    let options = match &field.kind {
        FormFieldKind::Combobox { options, .. } | FormFieldKind::Listbox { options, .. } => {
            options.clone()
        }
        _ => return after,
    };
    let multi_select = matches!(field.kind, FormFieldKind::Listbox { multi_select: true, .. });
    let (entry, ordered) = if values.is_empty() {
        let entry = if !filtered {
            FormValueEntry::None
        } else if multi_select {
            FormValueEntry::Array { values: Vec::new() }
        } else {
            FormValueEntry::Scalar { value: String::new() }
        };
        (entry, Vec::new())
    } else if super::value::choice_matches(&options, values) {
        let ordered = in_option_order(&options, values);
        (super::value::choice_entry_of(&ordered), ordered)
    } else {
        (FormValueEntry::Scalar { value: values[0].clone() }, values.to_vec())
    };
    after.base.default_value_entry = entry;
    match &mut after.kind {
        FormFieldKind::Combobox { default_value, .. } => {
            *default_value = ordered.first().cloned().unwrap_or_default();
        }
        FormFieldKind::Listbox { default_value, .. } => *default_value = ordered,
        _ => {}
    }
    after
}

/// `writeFieldEntry(…, 'default')`: `/DV` as `entry` holds it.
fn write_default(
    document: &Document,
    object_number: u32,
    before: &FormValueEntry,
    after: &FormValueEntry,
) -> Result<(), EngineError> {
    if super::value::value_entries_equal(before, after) {
        return Ok(());
    }
    let write = match after {
        FormValueEntry::None => pdfium::FieldValueWrite::None,
        FormValueEntry::Scalar { value } => pdfium::FieldValueWrite::Scalar(value),
        FormValueEntry::Array { values } => pdfium::FieldValueWrite::Array(values),
        FormValueEntry::Unsupported => return Err(rejected("default value rejected")),
    };
    if !document.set_field_default_value(object_number, write) {
        return Err(rejected("default value rejected"));
    }
    Ok(())
}

fn rejected(message: &str) -> EngineError {
    EngineError::with_message(EngineErrorCode::InvalidArg, message)
}

fn write_options(
    document: &Document,
    object_number: u32,
    options: &[FieldOptionInput],
) -> Result<(), EngineError> {
    let labels: Vec<String> = options.iter().map(|o| o.label.clone()).collect();
    let exports: Vec<String> = options.iter().map(|o| o.value.clone()).collect();
    if !document.set_field_options(object_number, &labels, &exports) {
        return Err(rejected("options rejected"));
    }
    Ok(())
}

/// Who writes a structural field write, and with what: the document and
/// its pages, the value writer (for its checks and its meta stamp), and
/// what a new widget is born with.
pub struct FieldWriter<'a> {
    pub owned: &'a OwnedDocument,
    pub mutator: FormMutator<'a>,
    pub context: AnnotationWriteContext<'a>,
    /// A new widget's `/NM`, a fresh UUIDv7.
    pub new_name: Box<dyn Fn() -> Result<String, EngineError> + 'a>,
    /// The creation stamp's date, as a PDF date.
    pub now: Option<String>,
}

/// A create checked, ready to write (`createField` up to the apply
/// boundary): each widget placed, its page and on-state known, the default
/// stated.
#[derive(Debug, Clone)]
pub struct PlannedCreate {
    placements: Vec<(PlacedWidget, u32, String)>,
    default_entry: FormValueEntry,
    /// Who fills it in, and the draft's purpose, placeholder and format,
    /// checked.
    assignment: FieldAssignment,
    purpose: Option<String>,
    placeholder: Option<String>,
    format: Option<FormFieldFormat>,
}

/// `createField` up to the apply boundary: everything a draft can be wrong
/// about, checked before anything is written.
pub fn plan_create(
    owned: &OwnedDocument,
    draft: &FormFieldDraft,
    widget_object_numbers: Option<&[u32]>,
) -> Result<PlannedCreate, EngineError> {
    let family = draft.family.family();
    let mut placements = Vec::new();
    let mut placed_all = Vec::new();
    for placement in draft.widgets.iter().flatten() {
        placed_all.push(placed_widget_of(family, placement)?);
    }
    let mut pages = Vec::new();
    for placed in &placed_all {
        pages.push(preflight_placement(owned, placed)?);
    }
    let mut states = Vec::new();
    for placed in &placed_all {
        states.push(on_state_of(family, placed)?);
    }
    for ((placed, page), state) in placed_all.into_iter().zip(pages).zip(states) {
        placements.push((placed, page, state));
    }
    // The default is checked against the draft before anything is written,
    // and so are who fills it in, the purpose, the placeholder and the
    // format.
    let default_entry = default_entry_of_draft(draft)?;
    let assignment = draft.assignment()?;
    let purpose = checked_purpose(draft.purpose.as_ref())?;
    let placeholder = checked_placeholder(draft.placeholder.as_ref())?;
    let format = format_write_of(&draft.format, draft.actions.as_ref(), family)?.flatten();
    // An image field is its widgets' press script, checked against the
    // placements: one write has one author for each press.
    let takes_image = takes_image_write_of(&draft.takes_image, family)?;
    let placed_actions: Vec<_> =
        draft.widgets.iter().flatten().map(|placement| placement.actions.as_ref()).collect();
    assert_takes_image_draft(takes_image, &placed_actions)?;
    if takes_image == Some(true) {
        // An image field's widget is placed with the import-icon script as
        // its press.
        for (placed, _, _) in &mut placements {
            placed.actions = Some(image_field_widget_actions(placed.actions.take()));
        }
    }
    if let Some(limit) = draft.max_length
        && (limit.fract() != 0.0 || limit <= 0.0 || !limit.is_finite())
    {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("maxLength must be a positive integer, got {limit}"),
        )
        .with_details(serde_json::json!({ "field": "maxLength" })));
    }
    if let Some(numbers) = widget_object_numbers
        && numbers.len() != placements.len()
    {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!(
                "forms.create needs one widget object number per widget: {} for {}",
                numbers.len(),
                placements.len()
            ),
        )
        .with_details(serde_json::json!({ "field": "widgetObjectNumbers" })));
    }
    Ok(PlannedCreate { placements, default_entry, assignment, purpose, placeholder, format })
}

/// What a create or an update did: the field read back, and the
/// calculation order before and after, when the write changed it.
#[derive(Debug, Clone)]
pub struct WrittenField {
    pub field: FormFieldDto,
    pub calculation_order: Option<OrderChange>,
}

/// `createField` from the apply boundary: the field at `object_number` (the
/// next free one when absent), its settings, who created it and its group,
/// its widgets at `widget_object_numbers`, and its place in the calculation
/// order when it has a calculate script.
pub fn create_field(
    writer: &FieldWriter<'_>,
    draft: &FormFieldDraft,
    plan: &PlannedCreate,
    object_number: Option<u32>,
    widget_object_numbers: Option<&[u32]>,
    actor: &IdentityClaims,
    cancel: &CancelToken,
) -> Result<WrittenField, EngineError> {
    cancel.check()?;
    let document = writer.owned.document();
    let created = document
        .create_field(draft.family.native(), &draft.name, object_number.unwrap_or(0))
        .ok_or_else(|| {
            rejected(&format!("cannot create field \"{}\" (name conflict or invalid)", draft.name))
        })?;
    configure_new_field(document, draft, &plan.default_entry, created)?;
    // A format is the field's format and keystroke scripts, composed from
    // its pattern.
    if let Some(format) = &plan.format {
        write_field_scripts(document, created, None, &scripts_of_format(Some(format)))?;
    }
    stamp_field_creation(document, created, actor, writer.now.as_deref())?;
    // An unassigned field holds neither entry.
    match &plan.assignment {
        FieldAssignment::Group { group_id } => {
            write_field_group(document, created, Some(group_id))?;
        }
        FieldAssignment::Anyone => write_field_for_anyone(document, created, true)?,
        FieldAssignment::Unassigned => {}
    }
    if let Some(purpose) = &plan.purpose {
        write_field_purpose(document, created, Some(purpose))?;
    }
    if let Some(placeholder) = &plan.placeholder {
        write_field_placeholder(document, created, Some(placeholder))?;
    }
    for (at, (placed, page_index, on_state)) in plan.placements.iter().enumerate() {
        let number = widget_object_numbers.and_then(|numbers| numbers.get(at).copied());
        let widget = create_unattached_widget(writer, *page_index, placed, number)?;
        // A new field is never merged, so no split number is needed.
        let adopted = document
            .attach_widget(created, widget, on_state, None, 0)
            .map_err(|_| rejected("the export value is not a name a PDF can hold"))?;
        if !adopted {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "widget adoption failed",
            ));
        }
    }
    let calculation_order = follow_calculate_script(
        document,
        created,
        draft.actions.as_ref().map(|actions| &actions.calculate),
    )?;
    let field = read_back_field(&writer.mutator, created, cancel)?;
    Ok(WrittenField { field, calculation_order })
}

/// `configureNewField`: the draft's field-plane settings, on a field just
/// created.
fn configure_new_field(
    document: &Document,
    draft: &FormFieldDraft,
    default_entry: &FormValueEntry,
    object_number: u32,
) -> Result<(), EngineError> {
    let (set, clear) = draft.flags.masks();
    if (set, clear) != (0, 0) {
        // Upstream leaves this call's answer unread.
        let _ = document.set_field_flags(object_number, set, clear);
    }
    if let Some(options) = &draft.options {
        write_options(document, object_number, options)?;
    }
    write_default(document, object_number, &FormValueEntry::None, default_entry)?;
    if let Some(limit) = draft.max_length
        && !document.set_field_max_length(object_number, limit as i32)
    {
        return Err(rejected("maxLength rejected"));
    }
    if let Some(name) = &draft.alternate_name
        && !document.set_field_alternate_name(object_number, name)
    {
        return Err(rejected("alternate name rejected"));
    }
    if let Some(name) = &draft.mapping_name
        && !document.set_field_mapping_name(object_number, name)
    {
        return Err(rejected("mapping name rejected"));
    }
    if let Some(actions) = &draft.actions {
        write_field_scripts(document, object_number, None, actions)?;
    }
    Ok(())
}

/// `/EMBD_Metadata` keys of a field's creation and group
/// (`fieldAttribution.ts`).
const KEY_SCHEMA_VERSION: &str = "SchemaVersion";
const KEY_GROUP_ID: &str = "GroupID";
const KEY_PURPOSE: &str = "Purpose";
const KEY_PLACEHOLDER: &str = "Placeholder";
const KEY_CREATED_BY: &str = "CreatedBy";
const KEY_CREATED_AT: &str = "CreatedAt";
const KEY_IMPORTED_BY: &str = "ImportedBy";

/// `writeAttribution`: each entry written, the ones with no value cleared.
fn write_attribution(
    document: &Document,
    object_number: u32,
    entries: &[(&str, Option<&str>)],
) -> Result<(), EngineError> {
    let failed = || {
        EngineError::with_message(
            EngineErrorCode::Unknown,
            format!("the metadata of field {object_number} could not be written"),
        )
    };
    let wrote = document
        .set_field_embed_metadata_number(
            object_number,
            KEY_SCHEMA_VERSION,
            crate::features::annotation::write::primitives::EMBD_METADATA_SCHEMA_VERSION,
        )
        .map_err(|_| failed())?;
    if !wrote {
        return Err(failed());
    }
    for (key, value) in entries {
        let wrote = match value {
            Some(value) => document.set_field_embed_metadata_string(object_number, key, value),
            None => document.clear_field_embed_metadata_key(object_number, key),
        };
        if !wrote.map_err(|_| failed())? {
            return Err(failed());
        }
    }
    Ok(())
}

/// `stampFieldCreation`: who created a field, and when. An anonymous session
/// stamps nothing.
fn stamp_field_creation(
    document: &Document,
    object_number: u32,
    actor: &IdentityClaims,
    now: Option<&str>,
) -> Result<(), EngineError> {
    let Some(user_id) = actor.user_id.as_deref().filter(|id| !id.is_empty()) else {
        return Ok(());
    };
    write_attribution(
        document,
        object_number,
        &[(KEY_CREATED_BY, Some(user_id)), (KEY_CREATED_AT, now)],
    )
}

/// `restoreFieldCreation`: who created a field and when, as a restoring
/// import has it (`created_at` ISO 8601), and the importing session's user
/// as `importedBy`. An absent one clears the entry.
pub fn restore_field_creation(
    document: &Document,
    object_number: u32,
    created_by: Option<&str>,
    created_at: Option<&str>,
    imported_by: Option<&str>,
) -> Result<(), EngineError> {
    let created_at = created_at.map(crate::clock::format_pdf_date).transpose()?;
    write_attribution(
        document,
        object_number,
        &[
            (KEY_CREATED_BY, created_by),
            (KEY_CREATED_AT, created_at.as_deref()),
            (KEY_IMPORTED_BY, imported_by),
        ],
    )
}

/// `writeFieldForAnyone`: make a field one anyone fills in; `false` takes the
/// entry away.
pub fn write_field_for_anyone(
    document: &Document,
    object_number: u32,
    for_anyone: bool,
) -> Result<(), EngineError> {
    write_attribution(document, object_number, &[])?;
    let failed = || {
        EngineError::with_message(
            EngineErrorCode::Unknown,
            format!("the metadata of field {object_number} could not be written"),
        )
    };
    let wrote = if for_anyone {
        document.set_field_embed_metadata_boolean(object_number, KEY_FOR_ANYONE, true)
    } else {
        document.clear_field_embed_metadata_key(object_number, KEY_FOR_ANYONE)
    };
    if !wrote.map_err(|_| failed())? {
        return Err(failed());
    }
    Ok(())
}

/// `writeFieldGroup`: put a field in `group_id`; `None` takes it out of its
/// group.
pub fn write_field_group(
    document: &Document,
    object_number: u32,
    group_id: Option<&str>,
) -> Result<(), EngineError> {
    write_attribution(document, object_number, &[(KEY_GROUP_ID, group_id)])
}

/// `writeFieldPurpose`: give a field `purpose`; `None` takes its purpose
/// away.
pub fn write_field_purpose(
    document: &Document,
    object_number: u32,
    purpose: Option<&str>,
) -> Result<(), EngineError> {
    write_attribution(document, object_number, &[(KEY_PURPOSE, purpose)])
}

/// `writeFieldPlaceholder`: give a field `placeholder`; `None` takes its
/// placeholder away.
pub fn write_field_placeholder(
    document: &Document,
    object_number: u32,
    placeholder: Option<&str>,
) -> Result<(), EngineError> {
    write_attribution(document, object_number, &[(KEY_PLACEHOLDER, placeholder)])
}

/// `createUnattachedWidget`: a widget born through the annotation plane at
/// `object_number` (the next free one when absent), with a fresh `/NM`,
/// placed and turned, styled with the placement's style fields, and given
/// its actions. Answers its object number, ready for adoption, which draws
/// its appearance turned.
fn create_unattached_widget(
    writer: &FieldWriter<'_>,
    page_index: u32,
    placed: &PlacedWidget,
    object_number: Option<u32>,
) -> Result<u32, EngineError> {
    use crate::features::annotation::subtype::AnnotationSubtype;
    let document = writer.owned.document();
    // Drawn before the widget exists: an id source that fails leaves no
    // nameless widget behind.
    let name = (writer.new_name)()?;
    let annotation = document
        .create_annotation_raw(
            page_index,
            AnnotationSubtype::Widget.code(),
            object_number.unwrap_or(0),
        )
        .ok_or_else(|| match object_number {
            Some(number) => crate::session::document::object_number_unavailable(number, "taken"),
            None => EngineError::with_message(
                EngineErrorCode::Unknown,
                "failed to create widget annotation",
            ),
        })?;
    crate::features::annotation::write::primitives::set_string(&annotation, "NM", &name)?;
    crate::features::annotation::write::primitives::set_rect(&annotation, placed.rect)?;
    if let Some(turn) = placed.rotation {
        crate::features::annotation::write::widget::set_widget_turn(&annotation, Some(turn))?;
    }
    if placed.style != WidgetStyle::default() {
        apply_widget_style(&annotation, &placed.style, &writer.context)?;
    }
    if let Some(actions) = &placed.actions {
        write_widget_actions(document, &annotation, Some(actions))?;
    }
    let widget_object_number = annotation.object_number();
    if widget_object_number == 0 {
        return Err(EngineError::with_message(
            EngineErrorCode::Unknown,
            "widget annotation has no object number",
        ));
    }
    Ok(widget_object_number)
}

/// `readBackField`: the field read through a fresh model.
fn read_back_field(
    mutator: &FormMutator<'_>,
    object_number: u32,
    cancel: &CancelToken,
) -> Result<FormFieldDto, EngineError> {
    read_field_back(mutator.document, object_number, mutator.read_locks(), cancel).map_err(|e| {
        if e.code == EngineErrorCode::Unknown {
            EngineError::with_message(EngineErrorCode::Unknown, "form field vanished after write")
        } else {
            e
        }
    })
}

/// A field as a write found it: its object number and its read.
pub struct FoundField {
    pub object_number: u32,
    pub field: FormFieldDto,
}

/// Resolve `reference`, check it can be written (`assertWritable`), and read
/// the field.
fn found_writable(
    mutator: &FormMutator<'_>,
    reference: &FormFieldRef,
) -> Result<FoundField, EngineError> {
    let model = load_model(mutator.document)?;
    let resolved = resolve(&model, reference)?;
    mutator.assert_writable(&model, &resolved)?;
    let field = read_at(&model, resolved.index, mutator.read_locks())?;
    Ok(FoundField { object_number: resolved.object_number, field })
}

/// `updateField`: the settings a patch names, each written only as the
/// field's rules leave them, and the calculation order kept in step with a
/// calculate script.
pub fn update_field(
    mutator: &FormMutator<'_>,
    reference: &FormFieldRef,
    patch: &FormFieldPatch,
    cancel: &CancelToken,
) -> Result<WrittenField, EngineError> {
    cancel.check()?;
    let document = mutator.document;
    let FoundField { object_number, field: before } = found_writable(mutator, reference)?;
    // Who fills the field in: `assignment`, or the `groupId` shorthand, from
    // any assignment.
    let assignment = assignment_after(
        &patch.group_id,
        &patch.assignment,
        before.base.family,
        &before.base.assignment,
    )?;
    let for_anyone = assignment.is_anyone();
    // The entry as stored, read before any write: one another tool left
    // beside a group counts for nothing, and goes once the field is taken
    // out of it.
    let stored_for_anyone = {
        let model = load_model(document)?;
        let resolved = resolve(&model, &FormFieldRef::ObjectNumber { field: object_number })?;
        let field = model.field(resolved.index).ok_or_else(|| {
            EngineError::with_message(EngineErrorCode::Unknown, "the field index did not resolve")
        })?;
        read_for_anyone_entry(&field)?
    };
    let purpose = match &patch.purpose {
        Patch::Keep => None,
        Patch::Clear => Some(None),
        Patch::Set(purpose) => Some(checked_purpose(Some(purpose))?),
    };
    let placeholder = match &patch.placeholder {
        Patch::Keep => None,
        Patch::Clear => Some(None),
        Patch::Set(placeholder) => Some(checked_placeholder(Some(placeholder))?),
    };
    let format = format_write_of(&patch.format, patch.actions.as_ref(), before.base.family)?;
    // Each widget's press, read before any write: `true` is refused while
    // one of them runs another action, or can't be reached.
    let takes_image = takes_image_write_of(&patch.takes_image, before.base.family)?;
    let button_widgets: Vec<FormWidgetRef> = before.widgets().copied().collect();
    let presses = match takes_image {
        None => Vec::new(),
        Some(_) => super::button_image::read_button_presses(
            document,
            &button_widgets,
            &mut super::snapshot::PageIndexLookup::default(),
        ),
    };
    if takes_image == Some(true) {
        assert_takes_image_read(&presses)?;
    }
    // Checked against the field as the patch leaves it, before anything is
    // written.
    let after = form_field_after(&before, patch)?;
    cancel.check()?;

    if let Some(name) = &patch.name
        && !document.set_field_name(object_number, name)
    {
        return Err(rejected(&format!(
            "cannot rename to \"{name}\" (sibling conflict or invalid)"
        )));
    }
    let (set, clear) = patch.flags.masks();
    if (set, clear) != (0, 0) && !document.set_field_flags(object_number, set, clear) {
        return Err(rejected("flag update rejected"));
    }
    let limit = match patch.max_length {
        Patch::Keep => None,
        Patch::Clear => Some(0),
        Patch::Set(limit) => Some(limit as i32),
    };
    if let Some(limit) = limit
        && !document.set_field_max_length(object_number, limit)
    {
        return Err(rejected("maxLength rejected (current value exceeds it)"));
    }
    for (value, alternate) in [(&patch.alternate_name, true), (&patch.mapping_name, false)] {
        let text = match value {
            Patch::Keep => continue,
            Patch::Clear => "",
            Patch::Set(text) => text.as_str(),
        };
        let ok = if alternate {
            document.set_field_alternate_name(object_number, text)
        } else {
            document.set_field_mapping_name(object_number, text)
        };
        if !ok {
            return Err(rejected(if alternate {
                "alternate name rejected"
            } else {
                "mapping name rejected"
            }));
        }
    }
    if assignment.group_id() != before.base.group_id.as_deref() {
        write_field_group(document, object_number, assignment.group_id())?;
    }
    if for_anyone != stored_for_anyone {
        write_field_for_anyone(document, object_number, for_anyone)?;
    }
    if let Some(purpose) = purpose
        && purpose != before.base.purpose
    {
        write_field_purpose(document, object_number, purpose.as_deref())?;
    }
    if let Some(placeholder) = placeholder
        && placeholder != before.base.placeholder
    {
        write_field_placeholder(document, object_number, placeholder.as_deref())?;
    }
    // A format replaces the field's format and keystroke scripts, and `null`
    // removes both. The format the field already has is no change, so its
    // scripts stay as they are, an older wording of the same format too.
    if let Some(format) = format
        && !formats_equal(format.as_ref(), field_format(&before))
    {
        write_field_scripts(
            document,
            object_number,
            before.base.actions.as_ref(),
            &scripts_of_format(format.as_ref()),
        )?;
    }
    // New options and a new default, and the selection that goes with
    // them, as the field's rules work them out.
    let new_options = patch.options.is_some();
    let new_default = !patch.default_value.is_keep();
    if new_options || new_default {
        if let Some(options) = &patch.options {
            write_options(document, object_number, options)?;
        }
        write_default(
            document,
            object_number,
            &before.base.default_value_entry,
            &after.base.default_value_entry,
        )?;
        if new_options {
            mutator.write_field_after(object_number, &before, &after, true)?;
        }
    }
    if let Some(actions) = &patch.actions {
        write_field_scripts(document, object_number, before.base.actions.as_ref(), actions)?;
    }
    // An image field is the import-icon script on each widget's press:
    // `true` writes it where the press is free, `false` takes it off where
    // the press is exactly it. A widget that has what the write asks is left
    // alone.
    if let Some(takes_image) = takes_image {
        let mut pages = super::snapshot::PageIndexLookup::default();
        for (widget, press) in button_widgets.iter().zip(&presses) {
            let Some(press) = press else { continue };
            let write = press_write_of(Some(press), takes_image)?;
            super::button_image::write_widget_press(document, &mut pages, widget, write)?;
        }
    }
    let calculation_order = follow_calculate_script(
        document,
        object_number,
        patch.actions.as_ref().map(|actions| &actions.calculate),
    )?;
    let field = read_back_field(mutator, object_number, cancel)?;
    Ok(WrittenField { field, calculation_order })
}

/// A text field's or a dropdown's format as read; `None` for any other.
pub fn field_format(field: &FormFieldDto) -> Option<&FormFieldFormat> {
    match &field.kind {
        FormFieldKind::Text { format, .. } | FormFieldKind::Combobox { format, .. } => {
            format.as_ref()
        }
        _ => None,
    }
}

/// `followCalculateScript`: keep the calculation order in step with a
/// field's calculate script, as a write left it: a script puts the field at
/// the end when it isn't in the order, removing the script takes it out.
/// Answers the order before and after, when it changed.
fn follow_calculate_script(
    document: &Document,
    object_number: u32,
    calculate: Option<&Patch<crate::features::actions::write::FieldScriptWrite>>,
) -> Result<Option<OrderChange>, EngineError> {
    let Some(calculate) = calculate.filter(|patch| !patch.is_keep()) else {
        return Ok(None);
    };
    let before = read_calculation_order(&load_model(document)?);
    let after: Vec<u32> = if calculate.is_clear() {
        before.iter().copied().filter(|n| *n != object_number).collect()
    } else if before.contains(&object_number) {
        before.clone()
    } else {
        before.iter().copied().chain(std::iter::once(object_number)).collect()
    };
    if same_order(&before, &after) {
        return Ok(None);
    }
    write_calculation_order(document, &after)?;
    Ok(Some(OrderChange { before, after }))
}

/// Where fields go in the calculation order (`FieldPosition`).
pub type FieldPosition = crate::mutation::list_position::ListPosition<FormFieldRef>;

/// `reorderCalculations`: the fields go together, in the order given, to
/// `position`. Every field named must be in the order. Answers the order
/// before and after, and the fields that moved.
pub fn reorder_calculations(
    document: &Document,
    fields: &[FormFieldRef],
    position: &FieldPosition,
    cancel: &CancelToken,
) -> Result<(OrderChange, Vec<u32>), EngineError> {
    use crate::mutation::list_position::{ListPosition, reordered_list};
    cancel.check()?;
    let model = load_model(document)?;
    let number_of = |reference: &FormFieldRef| resolve(&model, reference).map(|r| r.object_number);
    let before = read_calculation_order(&model);
    let moved = fields.iter().map(number_of).collect::<Result<Vec<u32>, _>>()?;
    let at: ListPosition<u32> = match position {
        ListPosition::End(end) => ListPosition::End(*end),
        ListPosition::Before { before } => ListPosition::Before { before: number_of(before)? },
        ListPosition::After { after } => ListPosition::After { after: number_of(after)? },
    };
    drop(model);
    let after = reordered_list(&before, &moved, &at, |n| *n)?;
    cancel.check()?;
    if !same_order(&before, &after) {
        write_calculation_order(document, &after)?;
    }
    Ok((OrderChange { before, after }, moved))
}

/// What a field delete removed (`deleteField`'s answer).
#[derive(Debug, Clone)]
pub struct DeletedField {
    pub deleted: FormFieldRef,
    pub removed_widgets: Vec<FormWidgetRef>,
    pub calculation_order: Option<OrderChange>,
}

/// `deleteField`: a terminal field and its widgets in one write. The native
/// write detaches kid widgets and unlinks the field from `/Fields` or its
/// parent's `/Kids`; the cascade then removes every placed widget from its
/// page. A merged field/widget has no kid to detach: its own dictionary
/// leaves its page in the same cascade.
pub fn delete_field(
    owned: &OwnedDocument,
    mutator: &FormMutator<'_>,
    reference: &FormFieldRef,
    cancel: &CancelToken,
) -> Result<DeletedField, EngineError> {
    cancel.check()?;
    let document = owned.document();
    let FoundField { object_number, field: before } = found_writable(mutator, reference)?;
    let removed_widgets: Vec<FormWidgetRef> = before.widgets().copied().collect();
    // Apply boundary: the native delete validates before it writes, so a
    // refusal leaves the document untouched.
    cancel.check()?;
    // A deleted field's calculate script runs no more: it leaves the
    // order first, while the order can still name it.
    let calculation_order = follow_calculate_script(document, object_number, Some(&Patch::Clear))?;
    if document.delete_field(object_number).is_none() {
        return Err(rejected("field cannot be deleted"));
    }
    for widget in &removed_widgets {
        // Direct or unplaced: no `/Annots` entry to remove.
        let Ok(page) = PageObjectNumber::new(widget.page_object_number) else { continue };
        if widget.annot_object_number == 0 {
            continue;
        }
        let reference = AnnotationRef::ObjectNumber { page, annot: widget.annot_object_number };
        crate::features::annotation::write::delete::delete_released_widget(
            document,
            owned.page_index(page)?,
            &reference,
            object_number,
        )?;
    }
    Ok(DeletedField { deleted: before.base.field_ref.clone(), removed_widgets, calculation_order })
}

/// What [`delete_fields`] removed: every widget of the fields, and the
/// calculation order before and after when it changed.
pub struct DeletedFields {
    pub removed_widgets: Vec<FormWidgetRef>,
    pub calculation_order: Option<OrderChange>,
}

/// `deleteFields`: several terminal fields and their widgets as one write,
/// each as [`delete_field`] deletes one. Every field is read and checked
/// before the first write, the calculation order is written once, and each
/// widget leaves its page by its own entry in the page's annotations, so
/// the form is read once however many fields go.
pub fn delete_fields(
    owned: &OwnedDocument,
    mutator: &FormMutator<'_>,
    references: &[FormFieldRef],
    cancel: &CancelToken,
) -> Result<DeletedFields, EngineError> {
    cancel.check()?;
    let document = owned.document();
    let mut targets = Vec::with_capacity(references.len());
    for reference in references {
        let FoundField { object_number, field } = found_writable(mutator, reference)?;
        targets.push((object_number, field.widgets().copied().collect::<Vec<FormWidgetRef>>()));
    }
    let going: Vec<u32> = targets.iter().map(|(number, _)| *number).collect();
    let order_before = calculation_order_now(document)?;
    let order_after: Vec<u32> =
        order_before.iter().copied().filter(|number| !going.contains(number)).collect();
    let calculation_order = (!same_order(&order_before, &order_after))
        .then(|| OrderChange { before: order_before, after: order_after.clone() });

    // Apply boundary: nothing after it may fail for caller input or
    // cancellation.
    cancel.check()?;
    // A deleted field's calculate script runs no more: the fields leave the
    // order first, while the order can still name them.
    if calculation_order.is_some() {
        super::calculation::write_calculation_order(document, &order_after)?;
    }
    for (object_number, _) in &targets {
        if document.delete_field(*object_number).is_none() {
            return Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "field cannot be deleted",
            ));
        }
    }
    // The fields are out of the tree; their widgets leave their pages, a
    // page at a time.
    let removed_widgets: Vec<FormWidgetRef> =
        targets.into_iter().flat_map(|(_, widgets)| widgets).collect();
    let mut by_page: Vec<(u32, Vec<u32>)> = Vec::new();
    for widget in &removed_widgets {
        // Direct or unplaced: no `/Annots` entry to remove.
        if widget.annot_object_number == 0 || widget.page_object_number == 0 {
            continue;
        }
        match by_page.iter_mut().find(|(page, _)| *page == widget.page_object_number) {
            Some((_, numbers)) => numbers.push(widget.annot_object_number),
            None => by_page.push((widget.page_object_number, vec![widget.annot_object_number])),
        }
    }
    for (page_object_number, numbers) in by_page {
        let page = PageObjectNumber::new(page_object_number).map_err(|_| {
            EngineError::with_message(EngineErrorCode::Unknown, "a widget names no page")
        })?;
        let page_index = owned.page_index(page)?;
        // Promotion keeps every position; the raw remove also deletes the
        // indirect object.
        crate::features::annotation::write::delete::promote_inline_annotations(
            document, page_index, page,
        )?;
        let mut indexes: Vec<u32> = numbers
            .iter()
            .filter_map(|number| {
                document.raw_annotation_index_by_object_number(page_index, *number)
            })
            .collect();
        // The highest position first, so the positions still to go hold.
        indexes.sort_unstable_by(|a, b| b.cmp(a));
        for index in indexes {
            if !document.remove_annotation_raw(page_index, index) {
                return Err(EngineError::with_message(
                    EngineErrorCode::Unknown,
                    format!("a widget could not leave page {page_object_number}"),
                ));
            }
        }
    }
    Ok(DeletedFields { removed_widgets, calculation_order })
}

/// One place an `addWidgets` puts a widget: where it goes and how it looks,
/// the flags its place names, and a new checkbox's or radio button's
/// on-state name (a repeat keeps its source's).
#[derive(Debug, Clone)]
pub struct WidgetPlace {
    pub placement: WidgetPlacement,
    pub flags: Option<[Option<bool>; 10]>,
    pub on_state: Option<String>,
}

/// An `addWidget` or `addWidgets` checked, ready to write.
#[derive(Debug, Clone)]
pub struct PlannedWidget {
    object_number: u32,
    /// The field as it was before the write.
    before: FormFieldDto,
    /// Each place resolved, with its page index, in the order given.
    placed: Vec<(PlacedWidget, u32)>,
    /// Each new widget's export value (a checkbox's or radio button's; `''`
    /// for other kinds) and its on-state name.
    values: Vec<String>,
    on_states: Vec<String>,
    flags: Vec<Option<[Option<bool>; 10]>>,
    /// The page of the field's own widget half, when the field is merged.
    merged_page: Option<PageObjectNumber>,
    /// A push button's image, the drawing its new places show (`imageOf`):
    /// read before a merged field splits, since the drawing is its own
    /// object and keeps its number.
    image: Option<u32>,
}

impl PlannedWidget {
    /// Whether adding the widgets splits a merged field (and so uses a
    /// split number).
    pub fn splits(&self) -> bool {
        self.merged_page.is_some()
    }

    /// The field they go in.
    pub fn field_object_number(&self) -> u32 {
        self.object_number
    }

    /// How many widgets the write adds.
    pub fn count(&self) -> usize {
        self.placed.len()
    }
}

/// `addWidget` up to the apply boundary: one place.
pub fn plan_add_widget(
    owned: &OwnedDocument,
    mutator: &FormMutator<'_>,
    reference: &FormFieldRef,
    placement: &WidgetPlacement,
) -> Result<PlannedWidget, EngineError> {
    let place = WidgetPlace { placement: placement.clone(), flags: None, on_state: None };
    plan_add_widgets(owned, mutator, reference, std::slice::from_ref(&place))
}

/// `addWidgets` up to the apply boundary: every place checked before the
/// first write. A new checkbox or radio button gets the value its placement
/// names and an on-state name by [`added_toggle_states`]: the one its place
/// gives, else that of the field's widgets of its value.
pub fn plan_add_widgets(
    owned: &OwnedDocument,
    mutator: &FormMutator<'_>,
    reference: &FormFieldRef,
    places: &[WidgetPlace],
) -> Result<PlannedWidget, EngineError> {
    let FoundField { object_number, field: before } = found_writable(mutator, reference)?;
    let takes_image = matches!(before.kind, FormFieldKind::Pushbutton { takes_image: true, .. });
    let mut fitted = Vec::with_capacity(places.len());
    for place in places {
        let mut placed = placed_widget_of(before.base.family, &place.placement)?;
        // An image field's new place gets the import-icon script as its
        // press too, so the field stays one.
        if takes_image {
            placed.actions = Some(image_field_widget_actions(placed.actions.take()));
        }
        fitted.push(placed);
    }
    let mut placed = Vec::with_capacity(fitted.len());
    for widget in fitted {
        let page_index = preflight_placement(owned, &widget)?;
        placed.push((widget, page_index));
    }
    // A checkbox's or radio button's value, and its on-state name; `''` for
    // other kinds.
    let values = placed
        .iter()
        .map(|(widget, _)| on_state_of(before.base.family, widget))
        .collect::<Result<Vec<_>, _>>()?;
    let toggle = matches!(before.base.family, FormFieldFamily::Checkbox | FormFieldFamily::Radio);
    let on_states = if toggle {
        let given: Vec<Option<String>> =
            places.iter().map(|place| place.on_state.clone()).collect();
        super::toggles::added_toggle_states(&before, &values, &given)
    } else {
        values.clone()
    };
    // A merged field/widget splits: its widget half becomes a new widget, at
    // a new number in the same place in that page's `/Annots`.
    let merged_page = before
        .widgets()
        .find(|widget| widget.annot_object_number == object_number)
        .and_then(|widget| PageObjectNumber::new(widget.page_object_number).ok());
    let image = match &before.kind {
        FormFieldKind::Pushbutton { has_image: true, widgets, .. } => {
            super::button_image::image_of(
                owned.document(),
                &mut super::snapshot::PageIndexLookup::default(),
                widgets,
            )?
        }
        _ => None,
    };
    Ok(PlannedWidget {
        object_number,
        before,
        placed,
        values,
        on_states,
        flags: places.iter().map(|place| place.flags).collect(),
        merged_page,
        image,
    })
}

/// `addWidget` from the apply boundary: the widget where the placement
/// says, styled by it, added to the field, as one write. Answers the field
/// read back and the new widget.
pub fn add_widget(
    writer: &FieldWriter<'_>,
    plan: &PlannedWidget,
    object_number: Option<u32>,
    split_object_number: Option<u32>,
    cancel: &CancelToken,
) -> Result<(FormFieldDto, FormWidgetRef), EngineError> {
    let numbers = object_number.map(|number| vec![number]);
    let (field, widgets) =
        add_widgets(writer, plan, numbers.as_deref(), split_object_number, false, cancel)?;
    Ok((field, widgets[0]))
}

/// `addWidgets` from the apply boundary: each widget as [`add_widget`]
/// makes one, in the order planned, with the flags its place names, at
/// `object_numbers` (the next free ones when absent). Only the first widget
/// splits a merged field, its half moving to `split_object_number`.
/// `radios_in_unison` tells a radio group to switch its buttons of one value
/// together. The field shows one value in every place: a new checkbox or
/// radio button is on where the ones of its value are. Answers the field
/// read back and the new widgets.
pub fn add_widgets(
    writer: &FieldWriter<'_>,
    plan: &PlannedWidget,
    object_numbers: Option<&[u32]>,
    split_object_number: Option<u32>,
    radios_in_unison: bool,
    cancel: &CancelToken,
) -> Result<(FormFieldDto, Vec<FormWidgetRef>), EngineError> {
    cancel.check()?;
    if let Some(numbers) = object_numbers
        && numbers.len() != plan.placed.len()
    {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!(
                "one widget object number per widget: {} for {}",
                numbers.len(),
                plan.placed.len()
            ),
        )
        .with_details(serde_json::json!({ "field": "objectNumbers" })));
    }
    let document = writer.owned.document();
    if let Some(page) = plan.merged_page {
        crate::features::annotation::write::delete::promote_inline_annotations(
            document,
            writer.owned.page_index(page)?,
            page,
        )?;
    }
    let field_number = plan.object_number;
    if radios_in_unison {
        let (set, clear) =
            FieldFlags { radios_in_unison: Some(true), ..FieldFlags::default() }.masks();
        // Upstream leaves this call's answer unread.
        let _ = document.set_field_flags(field_number, set, clear);
    }
    let toggle =
        matches!(plan.before.base.family, FormFieldFamily::Checkbox | FormFieldFamily::Radio);
    let mut widgets = Vec::with_capacity(plan.placed.len());
    for (at, (placed, page_index)) in plan.placed.iter().enumerate() {
        let number = object_numbers.map(|numbers| numbers[at]);
        let widget = create_unattached_widget(writer, *page_index, placed, number)?;
        // Only the first widget splits a merged field. 0: the next free one.
        let split = if at == 0 && plan.splits() { split_object_number.unwrap_or(0) } else { 0 };
        // The value goes in the field's list of values (`/Opt`) when it has
        // one.
        let value = toggle.then_some(plan.values[at].as_str());
        let adopted = document
            .attach_widget(field_number, widget, &plan.on_states[at], value, split)
            .map_err(|_| rejected("the export value is not a name a PDF can hold"))?;
        if !adopted {
            return Err(rejected("the widget could not join the field"));
        }
        let widget =
            FormWidgetRef { annot_object_number: widget, page_object_number: placed.page.get() };
        // A push button's new place gets the field's image, as a text field's
        // shows its value; its layout is the placement's, so a caption box
        // holds the image without showing it (7d5691a5a).
        if let Some(image) = plan.image {
            super::button_image::set_widget_icon(
                document,
                &mut super::snapshot::PageIndexLookup::default(),
                &widget,
                Some(image),
            )?;
        }
        if let Some(flags) = &plan.flags[at] {
            write_widget_flags(writer.owned, &widget, flags)?;
        }
        widgets.push(widget);
    }
    // The field shows one value in every place: a new checkbox or radio
    // button is on where the ones of its value are.
    let added: Vec<bool> = plan
        .values
        .iter()
        .map(|value| super::toggles::added_widget_checked(&plan.before, value, radios_in_unison))
        .collect();
    if added.iter().any(|on| *on) {
        let mut states: Vec<bool> = match &plan.before.kind {
            FormFieldKind::Checkbox { widgets, .. } | FormFieldKind::Radio { widgets, .. } => {
                widgets.iter().map(|widget| widget.checked).collect()
            }
            _ => Vec::new(),
        };
        states.extend(added);
        if document.set_field_widgets_checked(field_number, &states).is_none() {
            return Err(EngineError::with_message(
                EngineErrorCode::Unknown,
                "the new widgets could not take the field's value",
            ));
        }
    }
    let field = read_back_field(&writer.mutator, field_number, cancel)?;
    // Each new checkbox or radio button reads back the value it was given; a
    // write the form reads otherwise is taken back with the job.
    if let FormFieldKind::Checkbox { widgets: read, .. }
    | FormFieldKind::Radio { widgets: read, .. } = &field.kind
    {
        for (at, widget) in widgets.iter().enumerate() {
            let Some(row) = read
                .iter()
                .find(|row| row.widget.annot_object_number == widget.annot_object_number)
            else {
                continue;
            };
            if row.export_value != plan.values[at] {
                return Err(EngineError::with_message(
                    EngineErrorCode::Unknown,
                    format!(
                        "a new widget of '{}' reads '{}', not '{}'",
                        plan.before.base.name, row.export_value, plan.values[at]
                    ),
                ));
            }
        }
    }
    Ok((field, widgets))
}

/// A new widget's flags, as its source has them: a create writes none
/// (`writeWidgetFlags`). A widget on no page has none to write.
pub fn write_widget_flags(
    owned: &OwnedDocument,
    widget: &FormWidgetRef,
    flags: &[Option<bool>; 10],
) -> Result<(), EngineError> {
    let Ok(page) = PageObjectNumber::new(widget.page_object_number) else { return Ok(()) };
    let page_index = owned.page_index(page)?;
    let document = owned.document();
    let reference = AnnotationRef::ObjectNumber { page, annot: widget.annot_object_number };
    let index = crate::features::annotation::write::resolve::resolve_annotation_index_raw(
        document, page_index, &reference,
    )?;
    let annotation = document.raw_annotation(page_index, index).ok_or_else(|| {
        EngineError::with_message(EngineErrorCode::Unknown, "a created widget is not where it was")
    })?;
    crate::features::annotation::write::primitives::set_flags(&annotation, flags)
}

/// `detachWidget`: the widget leaves its field and stays on its page, an
/// inert annotation. A merged field/widget is refused: the widget is the
/// field's own dictionary. Answers the field read back and the widget.
pub fn detach_widget(
    mutator: &FormMutator<'_>,
    reference: &FormFieldRef,
    widget: &AnnotationRef,
    cancel: &CancelToken,
) -> Result<(FormFieldDto, FormWidgetRef), EngineError> {
    cancel.check()?;
    let document = mutator.document;
    let model = load_model(document)?;
    let resolved = resolve(&model, reference)?;
    mutator.assert_writable(&model, &resolved)?;
    drop(model);
    let AnnotationRef::ObjectNumber { annot: widget_number, page } = widget else {
        return Err(rejected("widget must be addressed by object number"));
    };
    if *widget_number == resolved.object_number {
        return Err(rejected(&format!(
            "widget {widget_number} is the field's own dictionary (a merged field/widget) and \
             cannot be removed from it - delete the field with doc.forms.delete"
        )));
    }
    if !document.detach_widget(resolved.object_number, *widget_number) {
        return Err(rejected("widget is not attached to this field"));
    }
    let field = read_back_field(mutator, resolved.object_number, cancel)?;
    Ok((
        field,
        FormWidgetRef { annot_object_number: *widget_number, page_object_number: page.get() },
    ))
}

/// The field a widget dictionary belongs to, by object number, as the form
/// model joins it; `None` for a widget in no field (or not a widget).
pub fn field_of_widget(document: &Document, widget_object_number: u32) -> Option<u32> {
    let model = document.form_model()?;
    let index = model.field_index_for_widget(widget_object_number)?;
    model.field(index).map(|field| field.object_number()).filter(|n| *n > 0)
}

/// The calculation order as the form reads it now.
pub fn calculation_order_now(document: &Document) -> Result<Vec<u32>, EngineError> {
    Ok(read_calculation_order(&load_model(document)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn a_patch_names_only_what_its_family_has() {
        let fits = |patch: Value, family| assert_patch_fits_family(&map(patch), family);
        fits(serde_json::json!({ "name": "x", "multiline": true }), FormFieldFamily::Text).unwrap();
        let refused =
            fits(serde_json::json!({ "multiline": true }), FormFieldFamily::Radio).unwrap_err();
        assert_eq!(refused.message, "'multiline' does not apply to a radio field");
        let wrong =
            fits(serde_json::json!({ "kind": "text" }), FormFieldFamily::Listbox).unwrap_err();
        assert_eq!(wrong.message, "patch family 'text' does not match field family 'listbox'");
        let list =
            fits(serde_json::json!({ "defaultValue": "a" }), FormFieldFamily::Listbox).unwrap_err();
        assert_eq!(list.message, "a list's defaultValue is a list of option values");
        let flags = fits(serde_json::json!({ "flags": {} }), FormFieldFamily::Listbox).unwrap_err();
        assert_eq!(flags.details, Some(serde_json::json!({ "field": "flags" })));
    }

    #[test]
    fn a_caption_goes_on_a_push_button_and_a_symbol_on_a_toggle() {
        let style = map(serde_json::json!({ "caption": null, "checkStyle": "star" }));
        let fitted = fit_widget_to_family(FormFieldFamily::Checkbox, style.clone()).unwrap();
        assert_eq!(fitted, map(serde_json::json!({ "checkStyle": "star" })));
        let refused = fit_widget_to_family(FormFieldFamily::Text, style).unwrap_err();
        assert_eq!(refused.details, Some(serde_json::json!({ "field": "checkStyle" })));
    }

    /// `pictureButton.test.ts` (7d5691a5a): a layout goes on a push button
    /// only, and a push button always has one.
    #[test]
    fn a_push_buttons_placement_takes_any_of_the_seven_layouts() {
        for layout in ["caption", "image", "caption-below", "caption-over"] {
            let style = map(serde_json::json!({ "layout": layout }));
            assert_eq!(
                fit_widget_to_family(FormFieldFamily::Pushbutton, style.clone()).unwrap(),
                style
            );
        }
    }

    #[test]
    fn another_widget_refuses_a_layout_and_drops_the_null_its_row_reads() {
        for family in [
            FormFieldFamily::Text,
            FormFieldFamily::Checkbox,
            FormFieldFamily::Signature,
            FormFieldFamily::Unknown,
        ] {
            let refused =
                fit_widget_to_family(family, map(serde_json::json!({ "layout": "image" })))
                    .unwrap_err();
            assert_eq!(refused.code, EngineErrorCode::InvalidArg, "{family:?}");
            let fitted = fit_widget_to_family(
                family,
                map(serde_json::json!({ "layout": null, "color": "#000000" })),
            )
            .unwrap();
            assert_eq!(fitted, map(serde_json::json!({ "color": "#000000" })), "{family:?}");
        }
    }

    #[test]
    fn a_push_button_always_has_a_layout_null_is_refused() {
        let refused = fit_widget_to_family(
            FormFieldFamily::Pushbutton,
            map(serde_json::json!({ "layout": null })),
        )
        .unwrap_err();
        assert_eq!(refused.code, EngineErrorCode::InvalidArg);
        assert_eq!(refused.details, Some(serde_json::json!({ "field": "layout" })));
    }

    #[test]
    fn a_toggle_widget_turns_on_with_its_export_value() {
        let placed = |export_value: Option<&str>| PlacedWidget {
            page: PageObjectNumber::new(3).unwrap(),
            rect: PdfRect { left: 0.0, bottom: 0.0, right: 10.0, top: 10.0 },
            rotation: None,
            export_value: export_value.map(str::to_owned),
            actions: None,
            style: WidgetStyle::default(),
        };
        assert_eq!(on_state_of(FormFieldFamily::Checkbox, &placed(None)).unwrap(), "Yes");
        assert_eq!(on_state_of(FormFieldFamily::Radio, &placed(Some("a"))).unwrap(), "a");
        assert!(on_state_of(FormFieldFamily::Radio, &placed(None)).is_err());
        assert!(on_state_of(FormFieldFamily::Checkbox, &placed(Some("Off"))).is_err());
        assert!(on_state_of(FormFieldFamily::Text, &placed(Some("a"))).is_err());
        assert_eq!(on_state_of(FormFieldFamily::Text, &placed(None)).unwrap(), "");
    }
}
