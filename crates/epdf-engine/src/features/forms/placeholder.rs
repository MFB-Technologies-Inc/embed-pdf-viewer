//! A field's placeholder (`core/src/forms/placeholder.ts`, `fieldText.ts`,
//! #1173): the text the form's author wrote to show in the field while it is
//! empty, such as an example of what to type. It is never the field's
//! value. The engine keeps it in `/EMBD_Metadata /Placeholder` and reads
//! nothing into it; which fields show one, and how, is its reader's to
//! decide. It follows the rule a purpose follows (`isFieldText`).

use serde_json::{Map, Value};

use crate::error::{EngineError, EngineErrorCode};
use crate::features::forms::format::is_field_purpose;

/// The most characters (UTF-16 code units) a placeholder has
/// (`FIELD_PLACEHOLDER_MAX_LENGTH`).
pub const FIELD_PLACEHOLDER_MAX_LENGTH: usize = super::format::FIELD_PURPOSE_MAX_LENGTH;

/// `isFieldPlaceholder`: 1 to 256 characters, with no white space at its
/// start or its end and no NUL. The runtime takes a string up to its first
/// NUL, so a placeholder with one would be stored cut short.
pub fn is_field_placeholder(placeholder: &str) -> bool {
    is_field_purpose(placeholder)
}

/// `checkedPlaceholder`: the placeholder a write names, `None` for none
/// (left out or `null`). One that isn't a placeholder is refused with
/// `InvalidArg`, not trimmed.
pub fn checked_placeholder(placeholder: Option<&Value>) -> Result<Option<String>, EngineError> {
    match placeholder {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) if is_field_placeholder(text) => Ok(Some(text.clone())),
        Some(_) => Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a field's placeholder is 1 to 256 characters with no space at its start or end and \
             no NUL character, or null for none",
        )
        .with_details(serde_json::json!({ "field": "placeholder" }))),
    }
}

/// `withPlaceholder`: a field as something older than `placeholder` wrote
/// it (an older server's answer, a bundle kept from an earlier version),
/// made whole: no placeholder, since nothing older kept one. A field that
/// says comes back as it is.
pub fn with_placeholder(field: &mut Map<String, Value>) {
    field.entry("placeholder").or_insert(Value::Null);
}

/// `withLockedBy`: a field as something older than `lockedBy` wrote it, made
/// whole: it names no lock, since nothing older read one.
pub fn with_locked_by(field: &mut Map<String, Value>) {
    field.entry("lockedBy").or_insert(Value::Null);
}

#[cfg(test)]
mod tests {
    //! `placeholder.test.ts`.
    use super::*;
    use serde_json::json;

    const HEBREW: &str = "\u{5e9}\u{5dd} \u{5de}\u{5dc}\u{5d0}";
    const EMOJI: &str = "\u{1f642}";

    #[test]
    fn a_placeholder_is_1_to_256_characters_with_no_space_at_either_end_and_no_nul() {
        assert_eq!(FIELD_PLACEHOLDER_MAX_LENGTH, 256);
        let longest = format!("{EMOJI}{HEBREW}").repeat(32);
        assert_eq!(longest.encode_utf16().count(), 256);
        for placeholder in [
            "e.g. NL12 ABCD 0123 4567 89",
            "name@example.com",
            "x",
            &"p".repeat(256),
            HEBREW,
            &longest,
        ] {
            assert!(is_field_placeholder(placeholder), "{placeholder}");
            assert_eq!(
                checked_placeholder(Some(&json!(placeholder))).unwrap().as_deref(),
                Some(placeholder)
            );
        }
        for placeholder in
            ["", " ", " hint", "hint ", "\thint", "hint\n", &"p".repeat(257), "first\0second"]
        {
            assert!(!is_field_placeholder(placeholder), "{placeholder:?}");
        }
        for value in [json!(""), json!(" hint"), json!(7), json!({}), json!("p".repeat(257))] {
            let error = checked_placeholder(Some(&value)).unwrap_err();
            assert_eq!(error.code, EngineErrorCode::InvalidArg);
            assert_eq!(error.details, Some(json!({ "field": "placeholder" })));
        }
        assert_eq!(checked_placeholder(None).unwrap(), None);
        assert_eq!(checked_placeholder(Some(&Value::Null)).unwrap(), None);
    }

    #[test]
    fn an_older_field_has_none_and_names_no_lock() {
        let mut older = json!({ "name": "a" }).as_object().unwrap().clone();
        with_placeholder(&mut older);
        with_locked_by(&mut older);
        assert_eq!(
            Value::Object(older),
            json!({ "name": "a", "placeholder": null, "lockedBy": null })
        );
        let mut whole =
            json!({ "placeholder": "x", "lockedBy": { "signatureIndex": 0, "source": "lock" } })
                .as_object()
                .unwrap()
                .clone();
        let before = whole.clone();
        with_placeholder(&mut whole);
        with_locked_by(&mut whole);
        assert_eq!(whole, before);
    }
}
