//! The document's form state at one instant.
//!
//! G8. Ports `services/src/features/forms/internal/readFormSnapshot.ts` and
//! the read half of `FormReader.ts`. Operation: `forms.list`.
//!
//! A snapshot is DETACHED: it is built from a model PDFium walked once, and
//! any mutation makes it stale. Nothing here caches, because deciding what
//! counts as a mutation belongs to whoever owns the session; a caller rebuilds
//! the model and this rebuilds the snapshot.
//!
//! # A field is document-scoped and a widget is page-scoped
//!
//! One logical field holds the value. Its widgets are where that value is
//! drawn, and a radio group is exactly this: one field, several widgets, one
//! of which is checked. So the value lives on the field and the toggle state
//! lives per widget, and the family DTOs differ mostly in which of the two
//! they lean on.
//!
//! # Every family keeps the raw `/V` alongside its convenience
//!
//! `value_entry` is the exact shape of the PDF object, including absent and
//! malformed. `value` and its siblings are derived from it, and they lose
//! information: a scalar reading of an array `/V` is its first element. A
//! write path has to see what was there, so the lossless form travels too.

use crate::features::forms::assignment::FieldAssignment;
use crate::features::forms::format::{FormFieldFormat, format_of_actions, is_field_purpose};
use crate::features::signature::types::{DocumentProtection, FieldSignatureLock};
use pdfium::{FieldActionEvent, FormField, FormModel};
use serde::{Deserialize, Serialize};

use crate::cancel::CancelToken;
use crate::clock::pdf_date_to_iso;
use crate::error::EngineError;
use crate::features::actions::destination::PdfDestination;
use crate::features::actions::reader::{ActionTree, read_action_model};
use crate::features::actions::vocabulary::ActionReadBudgetTracker;
use crate::features::annotation::read::record::WidgetAnnotation;
use crate::page_space::{Coordinates, PdfCoordinates};

/// What kind of interactive form the document declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormKind {
    /// No `/AcroForm` at all. Recovered fields may still exist.
    None,
    Acroform,
    /// The `/AcroForm` carries an `/XFA`. The shell is served read-only and
    /// the XFA is never executed.
    Xfa,
}

impl FormKind {
    fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Acroform,
            2 => Self::Xfa,
            _ => Self::None,
        }
    }
}

/// What kind of control a field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormFieldFamily {
    Text,
    Checkbox,
    Radio,
    Combobox,
    Listbox,
    Pushbutton,
    Signature,
    /// A field type this build does not model. The forward-compatibility
    /// hatch, like an annotation's `unsupported`.
    Unknown,
}

impl FormFieldFamily {
    /// Decode an `EPDF_FORMFIELD_FAMILY_*` code.
    pub fn from_code(code: i32) -> Self {
        match code {
            1 => Self::Pushbutton,
            2 => Self::Checkbox,
            3 => Self::Radio,
            4 => Self::Text,
            5 => Self::Combobox,
            6 => Self::Listbox,
            7 => Self::Signature,
            _ => Self::Unknown,
        }
    }
}

/// Where a field was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FormFieldOrigin {
    /// Reachable from `/AcroForm /Fields`, as the spec requires.
    Acroform,
    /// Reachable only through a page's `/Annots`, which is a common producer
    /// bug. Reconciled on every read so it behaves like any other field, and
    /// invisible to other PDF processors until a repair makes it durable.
    Recovered,
}

/// How a field is addressed (`FormFieldRef`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FormFieldRef {
    /// The field dictionary's object number (595bdc6c7 folded
    /// `fieldObjectNumber` into `objectNumber`).
    #[serde(rename = "objectNumber")]
    ObjectNumber {
        #[serde(rename = "objectNumber")]
        field: u32,
    },
    /// The fully qualified name, for a field the document stored as a direct
    /// object and which therefore has no object number.
    #[serde(rename = "fqn")]
    Fqn { name: String },
}

/// `/Ff` bit positions, ISO 32000 Tables 226, 228 and 230.
mod ff {
    pub const READ_ONLY: u32 = 1 << 0;
    pub const REQUIRED: u32 = 1 << 1;
    pub const NO_EXPORT: u32 = 1 << 2;
    pub const MULTILINE: u32 = 1 << 12;
    pub const PASSWORD: u32 = 1 << 13;
    pub const NO_TOGGLE_TO_OFF: u32 = 1 << 14;
    pub const EDIT: u32 = 1 << 18;
    pub const MULTI_SELECT: u32 = 1 << 21;
    pub const COMB: u32 = 1 << 24;
    pub const RADIOS_IN_UNISON: u32 = 1 << 25;
}

/// The exact shape of a field's `/V` or `/DV`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FormValueEntry {
    None,
    Scalar {
        value: String,
    },
    Array {
        values: Vec<String>,
    },
    /// Present, and neither a string nor an array of them.
    Unsupported,
}

impl FormValueEntry {
    /// The scalar reading, which is lossy by construction: an array answers
    /// its first element and anything else answers the empty string.
    fn scalar(&self) -> String {
        match self {
            Self::Scalar { value } => value.clone(),
            Self::Array { values } => values.first().cloned().unwrap_or_default(),
            _ => String::new(),
        }
    }

    /// The values the entry holds: a scalar is one, an array its members
    /// (`entryValues`).
    fn values(&self) -> Vec<String> {
        match self {
            Self::Scalar { value } => vec![value.clone()],
            Self::Array { values } => values.clone(),
            _ => Vec::new(),
        }
    }
}

/// A list box's top row: an option's position, the last one past the end
/// (`topRowOf`).
fn top_row_of(top_index: i32, option_count: usize) -> u32 {
    let last = i64::try_from(option_count).unwrap_or(i64::MAX) - 1;
    u32::try_from(i64::from(top_index).min(last).max(0)).unwrap_or(0)
}

/// Where a widget is.
///
/// The raw facts the form model reports, `0` for a direct widget or an
/// unplaced one. On the wire it is `FormWidget` (`formWidget()` in
/// `core/src/identity/FormFieldRef.ts`): `{ref, objectNumber, page}`, the
/// page a `PageRef` or `null`, and the widget's annotation address computed
/// beside them. Its place, look and state are its row in the snapshot's
/// `widgets`, joined by `ref`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormWidgetRef {
    pub annot_object_number: u32,
    pub page_object_number: u32,
}

impl Serialize for FormWidgetRef {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        crate::features::signature::types::FormWidget::new(
            self.annot_object_number,
            self.page_object_number,
        )
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for FormWidgetRef {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let widget = crate::features::signature::types::FormWidget::deserialize(d)?;
        Ok(Self {
            annot_object_number: widget.annot_object_number,
            page_object_number: widget.page.map_or(0, |page| page.object_number().get()),
        })
    }
}

/// A checkbox or radio widget, which always carries its appearance-state
/// machinery.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToggleFieldWidget {
    #[serde(flatten)]
    pub widget: FormWidgetRef,
    /// The non-`Off` key of the widget's `/AP /N`, which is the token a
    /// toggle write addresses this widget by.
    pub on_state: String,
    /// The `/Opt` entry when there is one, else the on-state. What FDF and
    /// XFDF carry.
    pub export_value: String,
    pub checked: bool,
}

/// One option of a combo or list box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormFieldOption {
    pub label: String,
    pub value: String,
    pub selected: bool,
}

/// A field's four JavaScript events (`PdfFieldActions<D>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound(deserialize = "D: Deserialize<'de>"))]
pub struct FieldActions<D = PdfDestination> {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keystroke: Option<ActionTree<D>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<ActionTree<D>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validate: Option<ActionTree<D>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calculate: Option<ActionTree<D>>,
}

impl<D> FieldActions<D> {
    fn is_empty(&self) -> bool {
        self.keystroke.is_none()
            && self.format.is_none()
            && self.validate.is_none()
            && self.calculate.is_none()
    }

    /// The actions with every destination in them converted
    /// (`mapFieldActions`).
    pub fn try_map_destinations<E, Err>(
        self,
        convert: &mut impl FnMut(D) -> Result<E, Err>,
    ) -> Result<FieldActions<E>, Err> {
        let mut map = |tree: Option<ActionTree<D>>| {
            tree.map(|tree| tree.try_map_destinations(&mut *convert)).transpose()
        };
        Ok(FieldActions {
            keystroke: map(self.keystroke)?,
            format: map(self.format)?,
            validate: map(self.validate)?,
            calculate: map(self.calculate)?,
        })
    }
}

/// The trunk every family shares (`FormFieldBase<C>`). Read through
/// [`FormFieldBaseRead`], so a field an older side wrote is made whole as
/// `FormFieldDTOSchema` makes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound = "", from = "FormFieldBaseRead<C>")]
pub struct FormFieldBase<C: Coordinates = PdfCoordinates> {
    /// The field dictionary's object number, or its full name when the
    /// dictionary is a direct object and has no number.
    #[serde(rename = "ref")]
    pub field_ref: FormFieldRef,
    /// The fully qualified name, such as `billing.name`.
    pub name: String,
    /// `kind` on the wire (c4b286a69); the Rust name stays `family` beside
    /// the payload enum [`FormFieldKind`].
    #[serde(rename = "kind")]
    pub family: FormFieldFamily,
    pub origin: FormFieldOrigin,
    /// The USER must not change the value. Programmatic writes are still
    /// accepted, because a calculated field is read-only and script-written;
    /// enforcing fill policy is the application's.
    pub read_only: bool,
    pub required: bool,
    pub no_export: bool,
    /// `/TU`, the tooltip.
    pub alternate_name: Option<String>,
    /// `/TM`, the name an export uses instead of the field's own.
    pub mapping_name: Option<String>,
    pub value_entry: FormValueEntry,
    pub default_value_entry: FormValueEntry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<FieldActions<C::Destination>>,
    /// The group the field belongs to (the buyer's fields), as `assignment`
    /// says: its id for a group's field, `None` for any other. `fields:`
    /// scopes grant filling in and signing by group.
    pub group_id: Option<String>,
    /// Who fills the field in (`FieldAssignment`, #1166): one group's
    /// signers, anyone, or no one in particular (the users who may fill in
    /// every field). Stored as `/EMBD_Metadata /GroupID` and `/ForAnyone`.
    /// An older side's field reads its group's (`withAssignment`).
    pub assignment: FieldAssignment,
    /// The signed signature whose lock covers the field, and by what (#1168);
    /// `None` for a field no signature locked, whatever the session's policy.
    /// An older side's field names none (`withLockedBy`).
    #[serde(default)]
    pub locked_by: Option<FieldSignatureLock>,
    /// What the field's value means (`email`, `date-signed`, a name an app
    /// made up), from `/EMBD_Metadata /Purpose`; `None` for none. An older
    /// side's field reads without one (`withPurposeAndFormat`).
    #[serde(default)]
    pub purpose: Option<String>,
    /// The text the form's author wrote to show in the field while it is
    /// empty (#1173), from `/EMBD_Metadata /Placeholder`; never its value.
    /// `None` for none. An older side's field reads without one
    /// (`withPlaceholder`).
    #[serde(default)]
    pub placeholder: Option<String>,
    #[serde(flatten)]
    pub attribution: FieldAttribution,
}

/// [`FormFieldBase`] as it is read: a field without `assignment`, from a
/// side older than it, reads its group's (`withAssignment`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", bound = "")]
pub struct FormFieldBaseRead<C: Coordinates = PdfCoordinates> {
    #[serde(rename = "ref")]
    field_ref: FormFieldRef,
    name: String,
    #[serde(rename = "kind")]
    family: FormFieldFamily,
    origin: FormFieldOrigin,
    read_only: bool,
    required: bool,
    no_export: bool,
    alternate_name: Option<String>,
    mapping_name: Option<String>,
    value_entry: FormValueEntry,
    default_value_entry: FormValueEntry,
    #[serde(default)]
    actions: Option<FieldActions<C::Destination>>,
    group_id: Option<String>,
    #[serde(default)]
    assignment: Option<FieldAssignment>,
    #[serde(default)]
    locked_by: Option<FieldSignatureLock>,
    #[serde(default)]
    purpose: Option<String>,
    #[serde(default)]
    placeholder: Option<String>,
    #[serde(flatten)]
    attribution: FieldAttribution,
}

impl<C: Coordinates> From<FormFieldBaseRead<C>> for FormFieldBase<C> {
    fn from(read: FormFieldBaseRead<C>) -> Self {
        let assignment =
            read.assignment.unwrap_or_else(|| FieldAssignment::of_group(read.group_id.as_deref()));
        Self {
            field_ref: read.field_ref,
            name: read.name,
            family: read.family,
            origin: read.origin,
            read_only: read.read_only,
            required: read.required,
            no_export: read.no_export,
            alternate_name: read.alternate_name,
            mapping_name: read.mapping_name,
            value_entry: read.value_entry,
            default_value_entry: read.default_value_entry,
            actions: read.actions,
            group_id: read.group_id,
            assignment,
            locked_by: read.locked_by,
            purpose: read.purpose,
            placeholder: read.placeholder,
            attribution: read.attribution,
        }
    }
}

impl<C: Coordinates> FormFieldBase<C> {
    /// The field dictionary's object number; zero for a direct,
    /// spec-violating field dictionary, which only a name addresses.
    pub fn field_object_number(&self) -> u32 {
        match self.field_ref {
            FormFieldRef::ObjectNumber { field } => field,
            FormFieldRef::Fqn { .. } => 0,
        }
    }
}

/// Who made a field, from the field's own `/EMBD_Metadata`
/// (`FieldAttribution`, `fieldAttribution.ts`). Each is `None` when nobody
/// recorded it. `filled_by`, `filled_by_name` and `filled_at` are always
/// `None` (445e34a69): a fill records nobody, so it never changes what an
/// earlier signature sealed, and what an older version wrote is not read.
/// Deprecated upstream, they go in 4.0.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldAttribution {
    pub created_by: Option<String>,
    /// ISO 8601.
    pub created_at: Option<String>,
    pub filled_by: Option<String>,
    pub filled_by_name: Option<String>,
    /// ISO 8601.
    pub filled_at: Option<String>,
    pub imported_by: Option<String>,
}

/// The family-specific half.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[serde(rename_all_fields = "camelCase")]
pub enum FormFieldKind {
    Text {
        value: String,
        default_value: String,
        /// `/MaxLen`. `None` is unlimited, and a write longer than it is
        /// truncated rather than refused.
        max_length: Option<i32>,
        multiline: bool,
        password: bool,
        /// Fixed character cells. Meaningful only with a `max_length`.
        comb: bool,
        /// The shape the value has, read from the format script as Acrobat
        /// decides it; `None` without one.
        #[serde(default)]
        format: Option<FormFieldFormat>,
        widgets: Vec<FormWidgetRef>,
    },
    Checkbox {
        checked: bool,
        /// What is exported while checked. `Off` is never exported.
        export_value: String,
        /// Whether the field names its widgets' values in a list (`/Opt`):
        /// each widget's export value is then the list's entry at its
        /// place, and its on-state only a key. An older side's answer reads
        /// `false` (`withValuesList`).
        #[serde(default)]
        has_values_list: bool,
        widgets: Vec<ToggleFieldWidget>,
    },
    Radio {
        /// The checked widget's export value, or `Off` when the group is
        /// clear.
        value: String,
        /// Widgets sharing an export value check together.
        radios_in_unison: bool,
        /// The group cannot be cleared once a choice is made.
        no_toggle_to_off: bool,
        /// Whether the field names its widgets' values in a list (`/Opt`):
        /// each widget's export value is then the list's entry at its
        /// place, and its on-state only a key. An older side's answer reads
        /// `false` (`withValuesList`).
        #[serde(default)]
        has_values_list: bool,
        widgets: Vec<ToggleFieldWidget>,
    },
    Combobox {
        /// An option's export value, or free text when `edit` is set.
        value: String,
        default_value: String,
        edit: bool,
        options: Vec<FormFieldOption>,
        /// The shape the value has, as a text field's.
        #[serde(default)]
        format: Option<FormFieldFormat>,
        widgets: Vec<FormWidgetRef>,
    },
    Listbox {
        /// The selected options' export values, in option order.
        selected_values: Vec<String>,
        /// `/DV`, the option values a reset selects.
        default_value: Vec<String>,
        multi_select: bool,
        options: Vec<FormFieldOption>,
        /// `/TI`, the option shown in the box's top row: its position in
        /// `options`.
        top_index: u32,
        widgets: Vec<FormWidgetRef>,
    },
    Pushbutton {
        /// Whether it holds an image: one of its widgets has an icon
        /// (`/MK /I`). An older side's push button reads `false`
        /// (`withButtonImage`).
        #[serde(default)]
        has_image: bool,
        /// Whether it is an image field, which a person fills with a
        /// picture (#1177): it has a widget, and every widget's press runs
        /// Acrobat's import-icon script and nothing else. Read from those
        /// scripts, as Acrobat decides it. An older side's push button reads
        /// `false`.
        #[serde(default)]
        takes_image: bool,
        widgets: Vec<FormWidgetRef>,
    },
    Signature {
        widgets: Vec<FormWidgetRef>,
    },
    Unknown {
        /// The raw `/V` as text, for diagnosis. An array is joined with
        /// commas, which is not a round trip and is not meant to be: the
        /// lossless form is on the base.
        raw_value: String,
        widgets: Vec<FormWidgetRef>,
    },
}

/// One field (`FormFieldDTO<C>`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(bound = "")]
pub struct FormFieldDto<C: Coordinates = PdfCoordinates> {
    #[serde(flatten)]
    pub base: FormFieldBase<C>,
    #[serde(flatten)]
    pub kind: FormFieldKind,
}

/// The form's fields as the model holds them, without the widget rows
/// (`Omit<FormSnapshot, 'widgets'>`, what `readFormFields` answers).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormFields {
    pub form_kind: FormKind,
    /// `/NeedAppearances`, which asks a viewer to draw the widgets itself.
    pub needs_appearances: bool,
    pub fields: Vec<FormFieldDto>,
    /// `/AcroForm /CO`. A `None` preserves a slot naming a field the model
    /// does not have, rather than dropping it and shifting the rest.
    pub calculation_order: Vec<Option<FormFieldRef>>,
}

/// The whole form (`FormSnapshot<C>`): the fields, and every widget the
/// pages show with its place, look and state (1233d1349).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", bound = "")]
pub struct FormSnapshot<C: Coordinates = PdfCoordinates> {
    pub form_kind: FormKind,
    pub needs_appearances: bool,
    pub fields: Vec<FormFieldDto<C>>,
    /// Every widget the document's pages show, in page order and `/Annots`
    /// order within a page, each with its `field`. Join a field's widgets to
    /// their rows by `ref`.
    pub widgets: Vec<WidgetAnnotation<C>>,
    pub calculation_order: Vec<Option<FormFieldRef>>,
}

/// Read a whole model's fields (`readFormFields`). `locks` says which
/// signature locked each (`fieldLocksOf`), `None` where none is known.
pub fn read_form_fields(
    model: &FormModel<'_>,
    locks: Option<&DocumentProtection>,
    cancel: &CancelToken,
) -> Result<FormFields, EngineError> {
    cancel.check()?;
    // One budget across the document, for the reason `pages.list` uses one:
    // PDFium's limits are per action model and a form with a script on every
    // field could otherwise build an unbounded snapshot out of individually
    // reasonable ones.
    let mut budget = ActionReadBudgetTracker::default();
    let mut pages = PageIndexLookup::default();
    let mut fields = Vec::with_capacity(model.field_count() as usize);

    for index in 0..model.field_count() {
        cancel.check()?;
        let field = model.field(index).expect("the index came from the count");
        fields.push(read_field_with(model, &field, index, locks, &mut budget, &mut pages)?);
    }

    let mut calculation_order = Vec::new();
    for order_index in 0..model.calculation_order_count() {
        let field_index = model.calculation_order_field(order_index);
        calculation_order.push(
            u32::try_from(field_index)
                .ok()
                .and_then(|i| fields.get(i as usize))
                .map(|field| field.base.field_ref.clone()),
        );
    }

    Ok(FormFields {
        form_kind: FormKind::from_code(model.form_kind()),
        needs_appearances: model.need_appearances(),
        fields,
        calculation_order,
    })
}

/// Page indexes by page object number, for reading widgets raw from a field
/// read (`PageIndexLookup`): the page list is read once, on the first
/// lookup, and only then. One lookup serves a whole read of the form.
#[derive(Default)]
pub struct PageIndexLookup {
    indexes: Option<std::collections::HashMap<u32, u32>>,
}

impl PageIndexLookup {
    /// The index of the page whose object number this is.
    pub fn index_of(
        &mut self,
        document: &pdfium::Document,
        page_object_number: u32,
    ) -> Option<u32> {
        let indexes = self.indexes.get_or_insert_with(|| {
            let mut indexes = std::collections::HashMap::new();
            for index in 0..document.page_count() {
                let object_number = document.page_object_number_by_index(index);
                if object_number > 0 {
                    indexes.entry(object_number).or_insert(index);
                }
            }
            indexes
        });
        indexes.get(&page_object_number).copied()
    }
}

/// Whether a push button holds an image (`readButtonHasImage`): one of its
/// widgets has an icon (`/MK /I`, a form XObject of the document), whoever
/// put it there. Each widget is opened from its page's `/Annots` without
/// loading the page; a widget on no page shows nothing, so it holds none.
pub fn read_button_has_image(
    document: &pdfium::Document,
    widgets: &[FormWidgetRef],
    pages: &mut PageIndexLookup,
) -> bool {
    widgets.iter().any(|widget| {
        if widget.page_object_number == 0 || widget.annot_object_number == 0 {
            return false;
        }
        let Some(page_index) = pages.index_of(document, widget.page_object_number) else {
            return false;
        };
        document
            .raw_annotation_index_by_object_number(page_index, widget.annot_object_number)
            .and_then(|index| document.raw_annotation(page_index, index))
            .is_some_and(|annotation| annotation.mk_icon(pdfium::MkIcon::Normal).is_some())
    })
}

/// Read one field into its family's shape (`readFieldAt`). `locks` says
/// which signature locked it (`fieldLocksOf`), `None` where none is known.
pub fn read_field(
    model: &FormModel<'_>,
    field: &FormField<'_>,
    index: u32,
    locks: Option<&DocumentProtection>,
    budget: &mut ActionReadBudgetTracker,
) -> Result<FormFieldDto, EngineError> {
    read_field_with(model, field, index, locks, budget, &mut PageIndexLookup::default())
}

/// [`read_field`] with a page lookup shared across a read of the form.
pub fn read_field_with(
    model: &FormModel<'_>,
    field: &FormField<'_>,
    index: u32,
    locks: Option<&DocumentProtection>,
    budget: &mut ActionReadBudgetTracker,
    pages: &mut PageIndexLookup,
) -> Result<FormFieldDto, EngineError> {
    let object_number = field.object_number();
    let name = text(field.name())?.unwrap_or_default();
    let raw_flags = field.flags();
    let family = FormFieldFamily::from_code(field.family_code());
    let value_entry = read_value_entry(field, false)?;
    let default_value_entry = read_value_entry(field, true)?;
    let assignment = read_field_assignment(field)?;
    let locked_by = locks
        .and_then(|protection| {
            crate::features::signature::protection::field_lock_for(protection, &name)
        })
        .map(FieldSignatureLock::of);

    let base = FormFieldBase {
        field_ref: if object_number > 0 {
            FormFieldRef::ObjectNumber { field: object_number }
        } else {
            FormFieldRef::Fqn { name: name.clone() }
        },
        name,
        family,
        origin: if field.origin_code() == 1 {
            FormFieldOrigin::Recovered
        } else {
            FormFieldOrigin::Acroform
        },
        read_only: raw_flags & ff::READ_ONLY != 0,
        required: raw_flags & ff::REQUIRED != 0,
        no_export: raw_flags & ff::NO_EXPORT != 0,
        alternate_name: text(field.alternate_name())?,
        mapping_name: text(field.mapping_name())?,
        value_entry,
        default_value_entry,
        actions: read_field_actions(model, index, budget)?,
        group_id: assignment.group_id().map(str::to_owned),
        assignment,
        locked_by,
        purpose: read_field_purpose(field)?,
        placeholder: read_field_placeholder(field)?,
        attribution: read_field_attribution(field)?,
    };

    let max_length = field.max_length();
    let kind = match family {
        FormFieldFamily::Text => FormFieldKind::Text {
            value: base.value_entry.scalar(),
            default_value: base.default_value_entry.scalar(),
            max_length: (max_length > 0).then_some(max_length),
            multiline: raw_flags & ff::MULTILINE != 0,
            password: raw_flags & ff::PASSWORD != 0,
            comb: raw_flags & ff::COMB != 0,
            // The format script decides, as in Acrobat; the field's name and
            // a keystroke script on its own say nothing.
            format: format_of_actions(base.actions.as_ref()),
            widgets: read_plain_widgets(field),
        },
        FormFieldFamily::Checkbox => {
            let widgets = read_toggle_widgets(field)?;
            FormFieldKind::Checkbox {
                checked: widgets.iter().any(|w| w.checked),
                // `Yes` is §12.7.4.2.3's conventional on-state, and it is the
                // answer for a checkbox with no widgets at all, which is a
                // field nobody placed rather than a field that is off.
                export_value: widgets
                    .first()
                    .map_or_else(|| "Yes".to_owned(), |w| w.export_value.clone()),
                has_values_list: field.has_values_list(),
                widgets,
            }
        }
        FormFieldFamily::Radio => {
            let widgets = read_toggle_widgets(field)?;
            FormFieldKind::Radio {
                value: widgets
                    .iter()
                    .find(|w| w.checked)
                    .map_or_else(|| "Off".to_owned(), |w| w.export_value.clone()),
                radios_in_unison: raw_flags & ff::RADIOS_IN_UNISON != 0,
                no_toggle_to_off: raw_flags & ff::NO_TOGGLE_TO_OFF != 0,
                has_values_list: field.has_values_list(),
                widgets,
            }
        }
        FormFieldFamily::Combobox => FormFieldKind::Combobox {
            value: base.value_entry.scalar(),
            default_value: base.default_value_entry.scalar(),
            edit: raw_flags & ff::EDIT != 0,
            options: read_options(field)?,
            format: format_of_actions(base.actions.as_ref()),
            widgets: read_plain_widgets(field),
        },
        FormFieldFamily::Listbox => {
            let options = read_options(field)?;
            FormFieldKind::Listbox {
                selected_values: options
                    .iter()
                    .filter(|o| o.selected)
                    .map(|o| o.value.clone())
                    .collect(),
                default_value: base.default_value_entry.values(),
                multi_select: raw_flags & ff::MULTI_SELECT != 0,
                top_index: top_row_of(field.top_index(), options.len()),
                options,
                widgets: read_plain_widgets(field),
            }
        }
        FormFieldFamily::Pushbutton => {
            let widgets = read_plain_widgets(field);
            FormFieldKind::Pushbutton {
                has_image: read_button_has_image(model.document(), &widgets, pages),
                // Each widget's press decides, as in Acrobat; the button's
                // name, its layout and whether it holds an image say nothing.
                takes_image: super::button_image::read_button_takes_image(
                    model.document(),
                    &widgets,
                    pages,
                ),
                widgets,
            }
        }
        FormFieldFamily::Signature => {
            FormFieldKind::Signature { widgets: read_plain_widgets(field) }
        }
        FormFieldFamily::Unknown => FormFieldKind::Unknown {
            raw_value: match &base.value_entry {
                FormValueEntry::Array { values } => values.join(","),
                other => other.scalar(),
            },
            widgets: read_plain_widgets(field),
        },
    };

    Ok(FormFieldDto { base, kind })
}

/// A field's `/V` as one string (`entryScalar(readValueEntry(…))`): an
/// array's first member, an absent or unreadable one empty.
pub(crate) fn read_value_scalar(field: &FormField<'_>) -> Result<String, EngineError> {
    Ok(read_value_entry(field, false)?.scalar())
}

fn read_value_entry(
    field: &FormField<'_>,
    is_default: bool,
) -> Result<FormValueEntry, EngineError> {
    let kind = if is_default { field.default_value_kind() } else { field.value_kind() };
    // 0 is absent, 3 is a `/V` that is neither a string nor an array of them,
    // and anything else this build has no name for is treated the same way:
    // present and unreadable, which is different from absent.
    if kind == 0 {
        return Ok(FormValueEntry::None);
    }
    if kind != 1 && kind != 2 {
        return Ok(FormValueEntry::Unsupported);
    }

    let count = if is_default { field.default_value_count() } else { field.value_count() };
    let mut values = Vec::with_capacity(count as usize);
    for index in 0..count {
        let raw = if is_default { field.default_value_at(index) } else { field.value_at(index) };
        values.push(text(raw)?.unwrap_or_default());
    }

    Ok(if kind == 1 {
        FormValueEntry::Scalar { value: values.into_iter().next().unwrap_or_default() }
    } else {
        FormValueEntry::Array { values }
    })
}

fn read_plain_widgets(field: &FormField<'_>) -> Vec<FormWidgetRef> {
    (0..field.widget_count())
        .map(|index| FormWidgetRef {
            annot_object_number: field.widget_object_number(index),
            page_object_number: field.widget_page_object_number(index),
        })
        .collect()
}

fn read_toggle_widgets(field: &FormField<'_>) -> Result<Vec<ToggleFieldWidget>, EngineError> {
    let mut widgets = Vec::with_capacity(field.widget_count() as usize);
    for index in 0..field.widget_count() {
        widgets.push(ToggleFieldWidget {
            widget: FormWidgetRef {
                annot_object_number: field.widget_object_number(index),
                page_object_number: field.widget_page_object_number(index),
            },
            on_state: text(field.widget_on_state(index))?.unwrap_or_default(),
            export_value: text(field.widget_export_value(index))?.unwrap_or_default(),
            checked: field.widget_is_checked(index),
        });
    }
    Ok(widgets)
}

fn read_options(field: &FormField<'_>) -> Result<Vec<FormFieldOption>, EngineError> {
    let mut options = Vec::with_capacity(field.option_count() as usize);
    for index in 0..field.option_count() {
        options.push(FormFieldOption {
            label: text(field.option_label(index))?.unwrap_or_default(),
            value: text(field.option_value(index))?.unwrap_or_default(),
            selected: field.option_is_selected(index),
        });
    }
    Ok(options)
}

/// `/EMBD_Metadata` keys a field's attribution and group live under
/// (`fieldAttribution.ts`).
const KEY_GROUP_ID: &str = "GroupID";
pub(crate) const KEY_FOR_ANYONE: &str = "ForAnyone";
const KEY_PURPOSE: &str = "Purpose";
const KEY_PLACEHOLDER: &str = "Placeholder";
const KEY_CREATED_BY: &str = "CreatedBy";
const KEY_CREATED_AT: &str = "CreatedAt";
const KEY_IMPORTED_BY: &str = "ImportedBy";

/// One `/EMBD_Metadata` string of a field: an empty entry names nobody, as a
/// missing one does.
fn field_metadata(field: &FormField<'_>, key: &str) -> Result<Option<String>, EngineError> {
    Ok(text(field.embed_metadata_string(key))?.filter(|value| !value.is_empty()))
}

/// The group a field belongs to; `None` in no group (`readFieldGroup`).
fn read_field_group(field: &FormField<'_>) -> Result<Option<String>, EngineError> {
    if !field.has_embed_metadata() {
        return Ok(None);
    }
    field_metadata(field, KEY_GROUP_ID)
}

/// Who fills the field in (`readFieldAssignment`): its group, else anyone
/// when its `ForAnyone` entry says so, else no one in particular. An entry
/// another tool left beside a group or on a signature field counts for
/// nothing: the field is that group's, or its signer's.
pub fn read_field_assignment(field: &FormField<'_>) -> Result<FieldAssignment, EngineError> {
    if let Some(group_id) = read_field_group(field)? {
        return Ok(FieldAssignment::Group { group_id });
    }
    let signature = FormFieldFamily::from_code(field.family_code()) == FormFieldFamily::Signature;
    if !signature && read_for_anyone_entry(field)? {
        return Ok(FieldAssignment::Anyone);
    }
    Ok(FieldAssignment::Unassigned)
}

/// The field's `ForAnyone` entry as it is stored, beside a group or on a
/// signature field too (`readForAnyoneEntry`): what a write compares with
/// what the field should hold, so an entry that reads as `false` never comes
/// back.
pub fn read_for_anyone_entry(field: &FormField<'_>) -> Result<bool, EngineError> {
    if !field.has_embed_metadata() {
        return Ok(false);
    }
    let entry = field.embed_metadata_boolean(KEY_FOR_ANYONE).map_err(|e| {
        EngineError::with_message(
            crate::error::EngineErrorCode::RuntimeUnavailable,
            format!("reading a form field entry failed: {e}"),
        )
    })?;
    Ok(entry == Some(true))
}

/// The purpose of a field (`readFieldPurpose`); `None` with none. An entry
/// that is no purpose a write takes (another tool's, or one with space
/// around it) reads as none, so every purpose read can be written back.
fn read_field_purpose(field: &FormField<'_>) -> Result<Option<String>, EngineError> {
    if !field.has_embed_metadata() {
        return Ok(None);
    }
    Ok(field_metadata(field, KEY_PURPOSE)?.filter(|purpose| is_field_purpose(purpose)))
}

/// The placeholder of a field (`readFieldPlaceholder`); `None` with none. An
/// entry that is no placeholder a write takes (another tool's, or one with
/// space around it) reads as none, so every placeholder read can be written
/// back.
fn read_field_placeholder(field: &FormField<'_>) -> Result<Option<String>, EngineError> {
    if !field.has_embed_metadata() {
        return Ok(None);
    }
    Ok(field_metadata(field, KEY_PLACEHOLDER)?.filter(|placeholder| {
        crate::features::forms::placeholder::is_field_placeholder(placeholder)
    }))
}

/// Who made the field (`readFieldAttribution`), the dates as ISO 8601. The
/// deprecated `filled_*` members are `None` whatever the file holds.
fn read_field_attribution(field: &FormField<'_>) -> Result<FieldAttribution, EngineError> {
    if !field.has_embed_metadata() {
        return Ok(FieldAttribution::default());
    }
    let date = |key: &str| -> Result<Option<String>, EngineError> {
        Ok(field_metadata(field, key)?.as_deref().and_then(pdf_date_to_iso))
    };
    Ok(FieldAttribution {
        created_by: field_metadata(field, KEY_CREATED_BY)?,
        created_at: date(KEY_CREATED_AT)?,
        filled_by: None,
        filled_by_name: None,
        filled_at: None,
        imported_by: field_metadata(field, KEY_IMPORTED_BY)?,
    })
}

fn read_field_actions(
    model: &FormModel<'_>,
    index: u32,
    budget: &mut ActionReadBudgetTracker,
) -> Result<Option<FieldActions>, EngineError> {
    let mut read = |event: FieldActionEvent| -> Result<Option<ActionTree>, EngineError> {
        match model.field_action_model(index, event) {
            Some(action) => read_action_model(&action, budget).map(Some),
            None => Ok(None),
        }
    };
    let actions = FieldActions {
        keystroke: read(FieldActionEvent::Keystroke)?,
        format: read(FieldActionEvent::Format)?,
        validate: read(FieldActionEvent::Validate)?,
        calculate: read(FieldActionEvent::Calculate)?,
    };
    Ok((!actions.is_empty()).then_some(actions))
}

/// A string read PDFium refused.
///
/// Every string on a field is optional in the file, so an absent one is
/// `Ok(None)` rather than an error; this is for the runtime declining to
/// answer, which is not a fact about the document.
pub(crate) fn text(
    result: Result<Option<String>, pdfium::PdfiumError>,
) -> Result<Option<String>, EngineError> {
    result.map_err(|e| {
        EngineError::with_message(
            crate::error::EngineErrorCode::RuntimeUnavailable,
            format!("reading a form field string failed: {e}"),
        )
    })
}

impl<C: Coordinates> FormFieldDto<C> {
    /// Every widget the field has, whatever its family.
    ///
    /// The families store them in two shapes: a toggle's widgets carry an
    /// appearance state and the rest do not. A caller matching object
    /// numbers does not care which, so this flattens the distinction rather
    /// than making every such caller repeat the match.
    pub fn widgets(&self) -> impl Iterator<Item = &FormWidgetRef> {
        use FormFieldKind as K;
        let plain: &[FormWidgetRef] = match &self.kind {
            K::Text { widgets, .. }
            | K::Combobox { widgets, .. }
            | K::Listbox { widgets, .. }
            | K::Pushbutton { widgets, .. }
            | K::Signature { widgets }
            | K::Unknown { widgets, .. } => widgets,
            K::Checkbox { .. } | K::Radio { .. } => &[],
        };
        let toggles: &[ToggleFieldWidget] = match &self.kind {
            K::Checkbox { widgets, .. } | K::Radio { widgets, .. } => widgets,
            _ => &[],
        };
        plain.iter().chain(toggles.iter().map(|toggle| &toggle.widget))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_boxs_top_row_is_an_options_position_and_the_last_one_past_the_end() {
        assert_eq!(top_row_of(0, 3), 0);
        assert_eq!(top_row_of(2, 3), 2);
        assert_eq!(top_row_of(7, 3), 2);
        assert_eq!(top_row_of(-1, 3), 0);
        assert_eq!(top_row_of(4, 0), 0);
    }

    #[test]
    fn an_entry_holds_one_value_a_member_each_or_none() {
        assert_eq!(FormValueEntry::Scalar { value: "a".into() }.values(), ["a"]);
        assert_eq!(
            FormValueEntry::Array { values: vec!["a".into(), "b".into()] }.values(),
            ["a", "b"]
        );
        assert!(FormValueEntry::None.values().is_empty());
        assert!(FormValueEntry::Unsupported.values().is_empty());
    }

    /// `pictureButton.test.ts` (7d5691a5a): a push button an older side
    /// wrote, without `hasImage`, holds no image (`withButtonImage`); one
    /// that says comes back as it is.
    #[test]
    fn a_push_button_without_has_image_holds_none() {
        let button = serde_json::json!({
            "ref": { "kind": "objectNumber", "objectNumber": 20 }, "name": "initials",
            "kind": "pushbutton", "origin": "acroform", "readOnly": false, "required": false,
            "noExport": false, "alternateName": null, "mappingName": null,
            "valueEntry": { "kind": "none" }, "defaultValueEntry": { "kind": "none" },
            "groupId": null, "assignment": { "kind": "unassigned" }, "lockedBy": null,
            "purpose": null, "placeholder": null, "createdBy": null,
            "createdAt": null, "filledBy": null, "filledByName": null, "filledAt": null,
            "importedBy": null, "widgets": [] });
        let older: FormFieldDto = serde_json::from_value(button.clone()).unwrap();
        assert!(matches!(older.kind, FormFieldKind::Pushbutton { has_image: false, .. }));
        let mut current = button;
        current["hasImage"] = serde_json::json!(true);
        let current: FormFieldDto = serde_json::from_value(current).unwrap();
        assert!(matches!(current.kind, FormFieldKind::Pushbutton { has_image: true, .. }));
        assert_eq!(serde_json::to_value(&current).unwrap()["hasImage"], true);
    }

    #[test]
    fn a_field_ref_is_an_object_number_or_a_full_name() {
        assert_eq!(
            serde_json::to_value(FormFieldRef::ObjectNumber { field: 4 }).unwrap(),
            serde_json::json!({ "kind": "objectNumber", "objectNumber": 4 })
        );
        assert_eq!(
            serde_json::to_value(FormFieldRef::Fqn { name: "a.b".into() }).unwrap(),
            serde_json::json!({ "kind": "fqn", "name": "a.b" })
        );
    }
}
