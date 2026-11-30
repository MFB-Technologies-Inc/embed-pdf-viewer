//! `write/own-format.ts`: a date or a time field's own check, where its
//! scripts don't run. A format is two scripts in the file: one that refuses
//! text that is no date, one that writes the date the way the pattern says.
//! Without JavaScript neither runs, so the plugin does both itself, with the
//! code those scripts run (`parseDate`, `formatDate`). A format only its
//! script knows (`other`) is left to that script.
//!
//! With JavaScript on, one of the two still doesn't run: a dropdown's
//! keystroke script ([`stands_in_for_keystroke`]). The check stands in for
//! it there too.

use epdf_acrojs::{
    DatePartsInput, ScriptDiagnostic, ScriptDiagnosticCode, Today, format_date, parse_date,
};
use serde_json::{Value, json};

use crate::engine::format::{is_keystroke_of_format, is_writable_format, kind_takes_format};
use crate::value::{get, items, str_of};

/// `OwnFormatOutcome`: the ops that show a value formatted, or why it is
/// refused.
#[derive(Clone, Debug, PartialEq)]
pub enum OwnFormatOutcome {
    Accepted { ops: Vec<Value> },
    Rejected { message: String, diagnostic: ScriptDiagnostic },
}

/// `datedFormatOf(field)`: a field's format when it is a date or a time.
fn dated_format_of(field: &Value) -> Option<&Value> {
    if !kind_takes_format(str_of(field, "kind").unwrap_or("")) {
        return None;
    }
    get(field, "format").filter(|f| f.is_object() && str_of(f, "kind") != Some("other"))
}

/// `standsInForKeystroke(field)`: a dropdown whose keystroke script is the
/// one its date or time format goes with.
pub fn stands_in_for_keystroke(field: &Value) -> bool {
    if str_of(field, "kind") != Some("combobox") || !is_writable_format(get(field, "format")) {
        return false;
    }
    let keystroke = get(field, "actions").and_then(|a| get(a, "keystroke"));
    is_keystroke_of_format(get(field, "format").unwrap_or(&Value::Null), keystroke)
}

/// `ownFormatOf(field, value, today)`: check `value` for `field` against the
/// field's date or time format, as its keystroke script does, and format it
/// as its format script does. `None` for a field with no such format, and
/// for a value that is no text. An empty text is no mistake. A dropdown is
/// checked, and shown, by what it shows for the value.
pub fn own_format_of(field: &Value, value: &Value, today: &Today) -> Option<OwnFormatOutcome> {
    let format = dated_format_of(field)?;
    let stored = match value.get("value") {
        None => return None,
        Some(Value::Null) => String::new(),
        Some(other) if epdf_kernel::is_undefined(other) => String::new(),
        Some(other) => crate::value::string_of(Some(other)),
    };
    let text = if str_of(field, "kind") == Some("combobox") {
        crate::model::shown_text_of(items(field, "options"), &stored)
    } else {
        stored
    };
    if text.is_empty() {
        return Some(OwnFormatOutcome::Accepted { ops: Vec::new() });
    }
    let pattern = str_of(format, "pattern").unwrap_or("");
    let Some(date) = parse_date(&text, pattern, today) else {
        // The keystroke script's own words (`AFDate_KeystrokeEx`), so an app shows one message.
        let name = crate::value::string_of(get(field, "name"));
        let message = format!(
            "Invalid date/time: please ensure that the date/time exists. Field [ {name} ] should match format {pattern}"
        );
        let diagnostic = ScriptDiagnostic {
            code: ScriptDiagnosticCode::InvalidFieldValue,
            message: message.clone(),
        };
        return Some(OwnFormatOutcome::Rejected { message, diagnostic });
    };
    let parts = DatePartsInput {
        year: date.year,
        month: date.month,
        day: date.day,
        hour: Some(date.hour),
        minute: Some(date.minute),
        second: Some(date.second),
    };
    Some(OwnFormatOutcome::Accepted {
        ops: vec![json!({
            "type": "forms.setAppearanceText",
            "field": get(field, "ref").cloned().unwrap_or(Value::Null),
            "text": format_date(&parts, pattern),
        })],
    })
}

/// `ctx.clock.today()` as the scripts' own today reads it.
pub(crate) fn today_of(day: epdf_kernel::clock::CalendarDay) -> Today {
    Today { year: f64::from(day.year), month: f64::from(day.month), day: f64::from(day.day) }
}
