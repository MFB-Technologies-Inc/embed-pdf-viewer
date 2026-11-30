//! `read/settings.ts`: a field's settings, described for a settings panel
//! the way an annotation kind describes its look: which settings the
//! field's family has, how each is edited, and its value. `update()`
//! writes them. While the document has groups, a field's group is one of
//! them: the choices are the groups the user may put a field in, and the
//! one the field is in. So are what the field is for (its purpose: the ones
//! the plugin knows, and the field's own) and, for a text field and a
//! dropdown, the shape of its value (its format: a date or a time with a
//! pattern). A field whose box shows a placeholder has that too, beside its
//! tooltip: the text its author wants shown while it is empty.

use serde_json::{Map, Value, json};

use crate::model::{canonical_key, field_by_key};
use crate::value::{get, items, str_of};

fn setting(key: &str, control: &str, label: &str, label_key: &str) -> Value {
    json!({ "key": key, "control": control, "label": label, "labelKey": label_key })
}

/// `FIELD_PLACEHOLDER_MAX_LENGTH`: the most characters the engine keeps in
/// a placeholder.
const FIELD_PLACEHOLDER_MAX_LENGTH: u32 = 256;

/// What every field has (`COMMON`), and for a field whose box shows a
/// placeholder, that too, next to its tooltip (`COMMON_WITH_PLACEHOLDER`).
/// `update()` refuses text with white space at an end, an empty one, and
/// one longer than the engine keeps, so the setting says how a panel writes
/// what was typed (`trimmed`) and where its input stops (`maxLength`).
fn common(placeholder: bool) -> Vec<Value> {
    let mut settings = vec![
        setting("name", "text", "Name", "form.settings.name"),
        setting("alternateName", "text", "Tooltip", "form.settings.tooltip"),
    ];
    if placeholder {
        settings.push(json!({
            "key": "placeholder", "control": "text", "label": "Placeholder",
            "labelKey": "form.settings.placeholder", "trimmed": true,
            "maxLength": FIELD_PLACEHOLDER_MAX_LENGTH,
        }));
    }
    settings.extend([
        setting("required", "flag", "Required", "form.settings.required"),
        setting("readOnly", "flag", "Read-only", "form.settings.readOnly"),
        setting("noExport", "flag", "Don't export", "form.settings.noExport"),
    ]);
    settings
}

/// `assignmentSetting(field, groups, mayAssign)`: who fills the field in,
/// whole: nobody, each of the document's groups, and anyone, those the user
/// may give it, and the field's own; anyone never on a field that can't be
/// anyone's. Nothing while there is no other to choose.
fn assignment_setting(
    field: &Value,
    groups: &[Value],
    may_assign: &dyn Fn(&Value) -> bool,
) -> Vec<Value> {
    let own = get(field, "assignment").cloned().unwrap_or(Value::Null);
    let kind = str_of(field, "kind").unwrap_or("");
    let mut candidates = vec![crate::model::unassigned()];
    candidates
        .extend(groups.iter().map(|group| json!({ "kind": "group", "groupId": group["id"] })));
    if crate::model::takes_anyone(kind, str_of(field, "purpose")) {
        candidates.push(crate::model::anyone());
    }
    let mut options: Vec<Value> = candidates
        .into_iter()
        .filter(|a| crate::model::assignments_equal(a, &own) || may_assign(a))
        .collect();
    if !options.iter().any(|a| crate::model::assignments_equal(a, &own)) {
        options.push(own);
    }
    if options.len() < 2 {
        return Vec::new();
    }
    vec![json!({
        "key": "assignment", "control": "assignment", "label": "Filled in by",
        "labelKey": "form.settings.assignment", "options": options,
    })]
}

/// `purposeSetting(field, purposes)`: what the field is for, among the
/// purposes the plugin knows, and the field's own when it is another word.
/// A field anyone fills in isn't offered the day of signing.
fn purpose_setting(field: &Value, purposes: &[Value]) -> Vec<Value> {
    let anyone = get(field, "assignment").and_then(|a| str_of(a, "kind")) == Some("anyone");
    let kind = str_of(field, "kind").unwrap_or("");
    let mut options: Vec<Value> = purposes
        .iter()
        .filter_map(|p| p["id"].as_str())
        .filter(|id| !anyone || crate::model::takes_anyone(kind, Some(id)))
        .map(|id| json!(id))
        .collect();
    if let Some(own) =
        get(field, "purpose").filter(|p| !p.is_null() && !epdf_kernel::is_undefined(p))
        && !options.contains(own)
    {
        options.push(own.clone());
    }
    vec![json!({
        "key": "purpose", "control": "choice", "label": "Purpose",
        "labelKey": "form.settings.purpose", "options": options, "free": false,
    })]
}

/// `formatSetting(field)`: the shape of a text field's or a dropdown's
/// value: a date or a time, with the patterns Acrobat offers for each.
fn format_setting(field: &Value) -> Vec<Value> {
    if !crate::engine::format::kind_takes_format(str_of(field, "kind").unwrap_or("")) {
        return Vec::new();
    }
    vec![json!({
        "key": "format", "control": "format", "label": "Format",
        "labelKey": "form.settings.format", "kinds": ["date", "time"],
        "patterns": {
            "date": crate::engine::format::STANDARD_DATE_PATTERNS,
            "time": crate::engine::format::STANDARD_TIME_PATTERNS,
        },
    })]
}

fn options_setting() -> Value {
    setting("options", "options", "Options", "form.settings.options")
}

fn option_values(field: &Value) -> Vec<Value> {
    items(field, "options")
        .iter()
        .map(|o| get(o, "value").cloned().unwrap_or(Value::Null))
        .collect()
}

/// What each family adds.
fn family_settings(field: &Value) -> Vec<Value> {
    match str_of(field, "kind") {
        Some("text") => vec![
            setting("defaultValue", "text", "Default value", "form.settings.defaultValue"),
            json!({
                "key": "maxLength", "control": "number", "label": "Maximum length",
                "labelKey": "form.settings.maxLength", "min": 1,
            }),
            setting("multiline", "flag", "Several lines", "form.settings.multiline"),
            setting("password", "flag", "Password", "form.settings.password"),
            setting("comb", "flag", "One character per box", "form.settings.comb"),
        ],
        Some("radio") => vec![
            setting(
                "radiosInUnison",
                "flag",
                "Buttons with one value turn on together",
                "form.settings.radiosInUnison",
            ),
            setting("noToggleToOff", "flag", "Keep one on", "form.settings.keepOneOn"),
        ],
        Some("combobox") => vec![
            options_setting(),
            setting("edit", "flag", "Allow typing", "form.settings.allowTyping"),
            json!({
                "key": "defaultValue", "control": "choice", "label": "Default value",
                "labelKey": "form.settings.defaultValue", "options": option_values(field),
                "free": get(field, "edit").cloned().unwrap_or(Value::Null),
            }),
        ],
        Some("listbox") => vec![
            options_setting(),
            setting("multiSelect", "flag", "Several choices", "form.settings.multiSelect"),
            json!({
                "key": "defaultValue", "control": "choices", "label": "Default value",
                "labelKey": "form.settings.defaultValue", "options": option_values(field),
            }),
        ],
        _ => Vec::new(),
    }
}

/// `groupSetting(field, groups, maySet)`: who fills the field in, among the
/// document's groups: the ones the user may put a field in, and the field's
/// own. Nothing while the document has no groups.
fn group_setting(field: &Value, groups: &[Value], may_set: &dyn Fn(&str) -> bool) -> Vec<Value> {
    if groups.is_empty() {
        return Vec::new();
    }
    let own = get(field, "groupId");
    let options: Vec<Value> = groups
        .iter()
        .filter(|group| Some(&group["id"]) == own || group["id"].as_str().is_some_and(may_set))
        .map(|group| group["id"].clone())
        .collect();
    vec![json!({
        "key": "groupId", "control": "choice", "label": "Filled in by",
        "labelKey": "form.settings.group", "options": options, "free": false,
    })]
}

/// `valuesOf(field, settings)`: each setting's value, as the field holds it.
fn values_of(field: &Value, settings: &[Value]) -> Value {
    let mut values = Map::new();
    for setting in settings {
        let key = str_of(setting, "key").unwrap_or("").to_string();
        let value = match key.as_str() {
            "name" => {
                let name = crate::value::string_of(get(field, "name"));
                json!(name.rsplit('.').next().unwrap_or(&name))
            }
            "alternateName" => match get(field, "alternateName") {
                Some(v) if !v.is_null() => v.clone(),
                _ => json!(""),
            },
            other => match get(field, other) {
                Some(v) if !v.is_null() => v.clone(),
                _ => Value::Null,
            },
        };
        values.insert(key, value);
    }
    Value::Object(values)
}

impl crate::controller::Core {
    /// `getFieldSettings(ref)`: a field's settings for a settings panel, or
    /// `None` for a field the form doesn't have.
    pub fn get_field_settings(&self, reference: &Value) -> Option<Value> {
        let index = self.view();
        let field = field_by_key(&index, &canonical_key(&index, reference))?;
        let groups = self.list_groups();
        let mut properties = common(crate::read::fill_items::shows_placeholder(field));
        properties.extend(group_setting(field, &groups, &|id| self.can_set_group(id)));
        properties.extend(assignment_setting(field, &groups, &|a| self.can_assign(a)));
        properties.extend(purpose_setting(field, &self.list_purposes()));
        properties.extend(family_settings(field));
        properties.extend(format_setting(field));
        let values = values_of(field, &properties);
        Some(json!({ "properties": properties, "values": values }))
    }
}
