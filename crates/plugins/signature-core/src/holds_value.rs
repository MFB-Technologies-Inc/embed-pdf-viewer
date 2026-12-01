//! `forms/holdsValue.ts` of `@embedpdf/engine-core`: whether a form field
//! holds a value, the one rule for it. The engine asks it when a signing
//! with no lock of its own locks the fields anyone fills in; a viewer asks
//! it when it works a lock out itself (the signature plugin's `finish()`),
//! from a field as a read answers it ([`field_value_facts_of`]).
//!
//! It is not "is there something left to do here": a signature field holds
//! no value however it looks, and a push button holds one only as a picture.

use serde_json::Value;

/// `FieldValueFacts`: what [`field_holds_value`] reads of a field, its kind
/// and the one fact that kind is judged by.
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
    /// Whether it holds a picture, whether or not it takes one from the
    /// person filling in.
    Pushbutton {
        has_image: bool,
    },
    Signature,
    /// A field of a kind the engine doesn't model.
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

/// `fieldValueFactsOf`: the facts [`field_holds_value`] reads, from a field
/// as a read answers it (`forms.list`, `forms.get`). A radio group is judged
/// by its widgets, not by its `value`: a button that is on counts even when
/// it exports nothing.
///
/// A read always carries the member its kind is judged by. One that lacks
/// it is read as holding nothing: no text, no widget on, no selection, no
/// picture. A kind other than the six the engine models is `Unknown`.
pub fn field_value_facts_of(field: &Value) -> FieldValueFacts {
    let text = || field.get("value").and_then(Value::as_str).unwrap_or_default().to_owned();
    let any_checked = || {
        field.get("widgets").and_then(Value::as_array).is_some_and(|widgets| {
            widgets.iter().any(|widget| widget.get("checked") == Some(&Value::Bool(true)))
        })
    };
    match field.get("kind").and_then(Value::as_str) {
        Some("text") => FieldValueFacts::Text { value: text() },
        Some("combobox") => FieldValueFacts::Combobox { value: text() },
        Some("checkbox") => FieldValueFacts::Checkbox { checked: any_checked() },
        Some("radio") => FieldValueFacts::Radio { checked: any_checked() },
        Some("listbox") => FieldValueFacts::Listbox {
            selected: field
                .get("selectedValues")
                .and_then(Value::as_array)
                .is_some_and(|values| !values.is_empty()),
        },
        Some("pushbutton") => FieldValueFacts::Pushbutton {
            has_image: field.get("hasImage") == Some(&Value::Bool(true)),
        },
        Some("signature") => FieldValueFacts::Signature,
        _ => FieldValueFacts::Unknown,
    }
}

#[cfg(test)]
mod tests {
    //! `packages/engine/core/test/forms/holdsValue.test.ts`.

    use super::*;
    use serde_json::json;

    #[test]
    fn each_kind_is_judged_by_its_one_fact() {
        let text = |value: &str| FieldValueFacts::Text { value: value.into() };
        let combobox = |value: &str| FieldValueFacts::Combobox { value: value.into() };
        let cases = [
            (text("hello"), true),
            (text(""), false),
            // White space is text: the rule reads no meaning into a value.
            (text(" "), true),
            (combobox("two"), true),
            (combobox(""), false),
            (FieldValueFacts::Checkbox { checked: true }, true),
            (FieldValueFacts::Checkbox { checked: false }, false),
            (FieldValueFacts::Radio { checked: true }, true),
            (FieldValueFacts::Radio { checked: false }, false),
            (FieldValueFacts::Listbox { selected: true }, true),
            (FieldValueFacts::Listbox { selected: false }, false),
            (FieldValueFacts::Pushbutton { has_image: true }, true),
            (FieldValueFacts::Pushbutton { has_image: false }, false),
            (FieldValueFacts::Signature, false),
            (FieldValueFacts::Unknown, false),
        ];
        for (facts, holds) in cases {
            assert_eq!((field_holds_value(&facts), &facts), (holds, &facts));
        }
    }

    #[test]
    fn a_read_of_a_field_gives_the_facts() {
        assert_eq!(
            field_value_facts_of(&json!({ "kind": "text", "value": "hello" })),
            FieldValueFacts::Text { value: "hello".into() }
        );
        assert_eq!(
            field_value_facts_of(&json!({ "kind": "combobox", "value": "" })),
            FieldValueFacts::Combobox { value: String::new() }
        );
        assert_eq!(
            field_value_facts_of(
                &json!({ "kind": "checkbox", "checked": true, "widgets": [{ "checked": true }] })
            ),
            FieldValueFacts::Checkbox { checked: true }
        );
        assert_eq!(
            field_value_facts_of(&json!({ "kind": "listbox", "selectedValues": ["one"] })),
            FieldValueFacts::Listbox { selected: true }
        );
        assert_eq!(
            field_value_facts_of(&json!({ "kind": "listbox", "selectedValues": [] })),
            FieldValueFacts::Listbox { selected: false }
        );
        assert_eq!(
            field_value_facts_of(&json!({ "kind": "pushbutton", "hasImage": true })),
            FieldValueFacts::Pushbutton { has_image: true }
        );
    }

    #[test]
    fn a_radio_group_is_judged_by_its_buttons_not_by_the_value_it_exports() {
        let off = json!([{ "checked": false }, { "checked": false }]);
        let on = json!([{ "checked": false }, { "checked": true }]);
        assert_eq!(
            field_value_facts_of(&json!({ "kind": "radio", "value": "Off", "widgets": off })),
            FieldValueFacts::Radio { checked: false }
        );
        assert_eq!(
            field_value_facts_of(&json!({ "kind": "radio", "value": "b", "widgets": on })),
            FieldValueFacts::Radio { checked: true }
        );
        // A button that is on counts whatever the group's value reads.
        assert!(field_holds_value(&field_value_facts_of(
            &json!({ "kind": "radio", "value": "", "widgets": on })
        )));
    }

    #[test]
    fn a_signature_field_holds_none_signed_or_not_and_neither_does_an_unknown_kind() {
        let signed = json!({ "kind": "signature", "valueEntry": { "kind": "dictionary" } });
        let open = json!({ "kind": "signature", "valueEntry": { "kind": "none" } });
        assert_eq!(field_value_facts_of(&signed), FieldValueFacts::Signature);
        assert!(!field_holds_value(&field_value_facts_of(&signed)));
        assert!(!field_holds_value(&field_value_facts_of(&open)));
        assert!(!field_holds_value(&field_value_facts_of(&json!({ "kind": "unknown" }))));
    }

    #[test]
    fn a_read_without_its_fact_holds_nothing() {
        for field in [
            json!({ "kind": "text" }),
            json!({ "kind": "combobox", "value": null }),
            json!({ "kind": "checkbox" }),
            json!({ "kind": "radio", "widgets": [{}] }),
            json!({ "kind": "listbox" }),
            json!({ "kind": "pushbutton" }),
            json!({}),
        ] {
            assert!(!field_holds_value(&field_value_facts_of(&field)), "{field}");
        }
    }
}
