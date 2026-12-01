//! Whether a form field holds a value: `forms/holdsValue.ts` of
//! `@embedpdf/engine-core` (`FieldValueFacts`, `fieldHoldsValue`,
//! `fieldValueFactsOf`) and `readFieldValueFacts` of `readFormSnapshot.ts`.
//! The engine asks it when a signing with no lock of its own locks the
//! fields anyone fills in (`filledAnyoneFields`), reading the facts alone
//! ([`read_field_value_facts`]) rather than the whole field.
//!
//! The plugins' copy, over a field as the wire answers it, is
//! `epdf_signature_core::holds_value`: the signature plugin depends on no
//! engine. `tests/signing_flow.rs` holds that one to the TypeScript rule.

use pdfium::FormField;

use crate::error::EngineError;
use crate::features::forms::snapshot::{
    FormFieldDto, FormFieldFamily, FormFieldKind, FormWidgetRef, PageIndexLookup,
    read_button_has_image, read_value_scalar,
};

/// `FieldValueFacts`: a field's kind, and the one fact that kind is judged by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldValueFacts {
    /// A text field: its text.
    Text {
        value: String,
    },
    /// A dropdown: the value its chosen option exports, or typed text.
    Combobox {
        value: String,
    },
    /// Whether one of its widgets is on, whatever that widget exports.
    Checkbox {
        checked: bool,
    },
    /// Whether one of its buttons is on, whatever that button exports.
    Radio {
        checked: bool,
    },
    /// Whether one of its options is selected.
    Listbox {
        selected: bool,
    },
    /// Whether it holds a picture, whether or not it takes one.
    Pushbutton {
        has_image: bool,
    },
    Signature,
    Unknown,
}

/// `fieldHoldsValue`: text that isn't empty (a text field, a dropdown), a
/// checkbox or a radio button that is on, a selected option (a list), a
/// picture (a push button). A signature field holds none, signed or with a
/// mark drawn in it, and neither does a field of a kind the engine doesn't
/// model.
pub fn field_holds_value(facts: &FieldValueFacts) -> bool {
    match facts {
        FieldValueFacts::Text { value } | FieldValueFacts::Combobox { value } => !value.is_empty(),
        FieldValueFacts::Checkbox { checked } | FieldValueFacts::Radio { checked } => *checked,
        FieldValueFacts::Listbox { selected } => *selected,
        FieldValueFacts::Pushbutton { has_image } => *has_image,
        FieldValueFacts::Signature | FieldValueFacts::Unknown => false,
    }
}

/// `fieldValueFactsOf`: the facts of a field as a whole read gives it. A
/// radio group is judged by its widgets, not by its `value`.
pub fn field_value_facts_of(field: &FormFieldDto) -> FieldValueFacts {
    match &field.kind {
        FormFieldKind::Text { value, .. } => FieldValueFacts::Text { value: value.clone() },
        FormFieldKind::Combobox { value, .. } => FieldValueFacts::Combobox { value: value.clone() },
        FormFieldKind::Checkbox { widgets, .. } => {
            FieldValueFacts::Checkbox { checked: widgets.iter().any(|w| w.checked) }
        }
        FormFieldKind::Radio { widgets, .. } => {
            FieldValueFacts::Radio { checked: widgets.iter().any(|w| w.checked) }
        }
        FormFieldKind::Listbox { selected_values, .. } => {
            FieldValueFacts::Listbox { selected: !selected_values.is_empty() }
        }
        FormFieldKind::Pushbutton { has_image, .. } => {
            FieldValueFacts::Pushbutton { has_image: *has_image }
        }
        FormFieldKind::Signature { .. } => FieldValueFacts::Signature,
        FormFieldKind::Unknown { .. } => FieldValueFacts::Unknown,
    }
}

/// `readFieldValueFacts`: what [`field_holds_value`] reads of `field`, read
/// here and nothing more. No page is loaded: a push button's picture is
/// found through its widgets.
pub fn read_field_value_facts(
    document: &pdfium::Document,
    field: &FormField<'_>,
    pages: &mut PageIndexLookup,
) -> Result<FieldValueFacts, EngineError> {
    Ok(match FormFieldFamily::from_code(field.family_code()) {
        FormFieldFamily::Pushbutton => {
            let widgets: Vec<FormWidgetRef> = (0..field.widget_count())
                .map(|index| FormWidgetRef {
                    annot_object_number: field.widget_object_number(index),
                    page_object_number: field.widget_page_object_number(index),
                })
                .collect();
            FieldValueFacts::Pushbutton {
                has_image: read_button_has_image(document, &widgets, pages),
            }
        }
        FormFieldFamily::Text => FieldValueFacts::Text { value: read_value_scalar(field)? },
        FormFieldFamily::Combobox => FieldValueFacts::Combobox { value: read_value_scalar(field)? },
        FormFieldFamily::Checkbox => FieldValueFacts::Checkbox {
            checked: (0..field.widget_count()).any(|w| field.widget_is_checked(w)),
        },
        FormFieldFamily::Radio => FieldValueFacts::Radio {
            checked: (0..field.widget_count()).any(|w| field.widget_is_checked(w)),
        },
        FormFieldFamily::Listbox => FieldValueFacts::Listbox {
            selected: (0..field.option_count()).any(|o| field.option_is_selected(o)),
        },
        FormFieldFamily::Signature => FieldValueFacts::Signature,
        FormFieldFamily::Unknown => FieldValueFacts::Unknown,
    })
}
