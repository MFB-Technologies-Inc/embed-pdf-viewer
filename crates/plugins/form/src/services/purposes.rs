//! `services/purposes.ts`: what a field is for, as the plugin reads it. A
//! field's `purpose` is a word in the PDF, and the engine reads nothing into
//! it; this is where the well-known words get their meaning: the name an
//! empty field shows while its author wrote it no placeholder (in the
//! viewer's language through the i18n plugin when it is there), and the
//! value the session already has for it (`prefill()`): the identity's name,
//! email address, organization and title, and today's date for the day of
//! signing. Any other word is kept and read back as it is: it has no name
//! here, and no value.

use std::rc::Rc;

use epdf_acrojs::{DatePartsInput, format_date};
use serde_json::{Value, json};

use crate::contract::WELL_KNOWN_PURPOSES;
use crate::value::{get, str_of};

/// `LABELS`: each well-known purpose's name in English, the fallback of
/// `form.purposes.<id>`.
fn english_label(purpose: &str) -> &'static str {
    match purpose {
        "name" => "Name",
        "email" => "Email",
        "organization" => "Organization",
        "organization-title" => "Title",
        "date-signed" => "Date signed",
        "signature" => "Signature",
        "initials" => "Initials",
        _ => "",
    }
}

/// `IDENTITY_VALUES`: the identity's member a purpose reads, for the four
/// the identity has.
fn identity_member(purpose: &str) -> Option<&'static str> {
    match purpose {
        "name" => Some("displayName"),
        "email" => Some("email"),
        "organization" => Some("organization"),
        "organization-title" => Some("title"),
        _ => None,
    }
}

/// `SIGNED_DATE_PATTERN`: how the day of signing is written in a field whose
/// format has no date pattern of its own.
const SIGNED_DATE_PATTERN: &str = "yyyy-mm-dd";

/// `SIGNING_DATE_HINT`: the day of signing's hint in English, the fallback
/// of `form.hints.date-signed`.
const SIGNING_DATE_HINT: &str = "Filled in when you sign";

/// `signedDatePatternOf(field)`: its own date format's pattern, else ISO's.
fn signed_date_pattern_of(field: &Value) -> String {
    let format = get(field, "format");
    match format {
        Some(format) if str_of(format, "kind") == Some("date") => {
            crate::value::string_of(get(format, "pattern"))
        }
        _ => SIGNED_DATE_PATTERN.to_string(),
    }
}

/// `PurposeValue`: what `prefill()` writes into a field.
#[derive(Clone, Debug, PartialEq)]
pub enum PurposeValue {
    /// The purpose has no source at all (`undefined`).
    NoSource,
    /// The source has nothing now (`null`).
    Nothing,
    Text(String),
}

impl crate::controller::Core {
    /// `purposes.list()`, `listPurposes()`: the well-known purposes, each
    /// with its label in the viewer's language. The same list while nothing
    /// changes.
    pub fn list_purposes(&self) -> Rc<Vec<Value>> {
        let list: Vec<Value> = WELL_KNOWN_PURPOSES
            .iter()
            .map(|id| {
                let label = self.translate(&format!("form.purposes.{id}"), english_label(id));
                json!({ "id": id, "label": label })
            })
            .collect();
        let mut memo = self.purposes_memo.borrow_mut();
        match &*memo {
            Some(held) if **held == list => held.clone(),
            _ => {
                let list = Rc::new(list);
                *memo = Some(list.clone());
                list
            }
        }
    }

    /// `purposes.labelOf(purpose)`: a purpose's label, or `None` for no
    /// purpose and for a word the plugin doesn't know.
    pub(crate) fn purpose_label_of(&self, purpose: Option<&str>) -> Option<String> {
        let purpose = purpose?;
        self.list_purposes()
            .iter()
            .find(|known| known["id"].as_str() == Some(purpose))
            .and_then(|known| known["label"].as_str().map(str::to_string))
    }

    /// `purposes.signingDateHint()`: what the day of signing tells the
    /// person whose date it is, in the viewer's language.
    pub(crate) fn signing_date_hint(&self) -> String {
        self.translate("form.hints.date-signed", SIGNING_DATE_HINT)
    }

    /// `purposes.valueFor(field)`: what `prefill()` writes into a field.
    pub(crate) fn purpose_value_for(&self, field: &Value) -> PurposeValue {
        let Some(purpose) = str_of(field, "purpose").filter(|p| WELL_KNOWN_PURPOSES.contains(p))
        else {
            return PurposeValue::NoSource;
        };
        // The day of signing is today where the person is, as the field writes a date.
        if purpose == "date-signed" {
            let today = self.cx.clock().today();
            let date = DatePartsInput {
                year: f64::from(today.year),
                month: f64::from(today.month),
                day: f64::from(today.day),
                hour: None,
                minute: None,
                second: None,
            };
            return PurposeValue::Text(format_date(&date, &signed_date_pattern_of(field)));
        }
        let Some(member) = identity_member(purpose) else { return PurposeValue::NoSource };
        let identity = self.doc().map(|doc| doc.security().identity()).unwrap_or(Value::Null);
        match get(&identity, member) {
            Some(Value::String(text)) => PurposeValue::Text(text.clone()),
            // `read(identity) ?? null`: a member that isn't there, or `null`.
            None | Some(Value::Null) => PurposeValue::Nothing,
            Some(other) if epdf_kernel::is_undefined(other) => PurposeValue::Nothing,
            Some(other) => PurposeValue::Text(crate::value::string_of(Some(other))),
        }
    }
}
