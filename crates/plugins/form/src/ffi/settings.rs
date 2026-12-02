//! Live scalar settings; registration resources stay owned by Rust.

use super::*;

/// Which fields people may fill in by hand. A field left out draws as a read-only one does. Your
/// code can still fill it in.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormFillable {
    /// Every field.
    All,
    /// No field.
    None,
    /// Only fields of these kinds.
    Kinds { families: Vec<FormFieldFamily> },
}
impl FormFillable {
    fn from_json(value: &Value) -> Result<Self, Error> {
        match value {
            Value::Bool(true) => Ok(Self::All),
            Value::Bool(false) => Ok(Self::None),
            Value::Array(kinds) => kinds
                .iter()
                .map(|kind| {
                    kind.as_str()
                        .map(FormFieldFamily::parse)
                        .ok_or_else(|| invalid_state("invalid fillable kind".into()))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|families| Self::Kinds { families }),
            _ => Err(invalid_state("invalid fillable setting".into())),
        }
    }
    fn to_json(&self) -> Value {
        match self {
            Self::All => json!(true),
            Self::None => json!(false),
            Self::Kinds { families } => {
                json!(families.iter().map(|family| family.as_str()).collect::<Vec<_>>())
            }
        }
    }
}
/// How the field being filled in is marked.
#[derive(Clone, Debug, PartialEq, Deserialize, uniffi::Record)]
pub struct FormFocusSettings {
    /// The ring around it, as a CSS color. Absent for the viewer's accent.
    pub color: Option<String>,
}
/// How fields look.
#[derive(Clone, Debug, PartialEq, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FormFieldSettings {
    /// The edge of a field with no border of its own and no tint, as a CSS color. Absent for the
    /// accent at 55%.
    pub border: Option<String>,
    /// The background of a field with none of its own while it's being filled in, as a CSS color.
    pub background: String,
    /// The text color of a field with none of its own, as a CSS color.
    pub color: String,
    /// How strongly a field shows its tint (its group's color,
    /// `anyone_tint_color` or `tint_color`), from 0 (not at all) to 1
    /// (`fields.tint`).
    pub tint: f64,
    /// The tint of a field in no group, a CSS color; `None` leaves such a
    /// field untinted (`fields.tintColor`).
    pub tint_color: Option<String>,
    /// The tint of a field anyone fills in; `None` gives it `tint_color`
    /// (`fields.anyoneTintColor`).
    pub anyone_tint_color: Option<String>,
    /// The color of what an empty field shows, a CSS color
    /// (`fields.placeholder`).
    pub placeholder: String,
    /// The edge of a required field of the user's that is still empty, a
    /// CSS color; `None` shows no such edge (`fields.required`).
    pub required: Option<String>,
}
/// The form plugin's current settings.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormSettings {
    /// How the form checks values.
    pub validation: FormValidation,
    /// How the focused field is marked.
    pub focus: FormFocusSettings,
    /// How fields look.
    pub fields: FormFieldSettings,
    /// Which fields people may fill in by hand.
    pub fillable: FormFillable,
    /// The field tools as the app changed or added them, entry by entry
    /// (`tools`, `FormToolInput[]`), as JSON. Read when a document opens.
    pub tools_json: String,
}
/// Changes to the focus settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormFocusSettingsPatch {
    /// The new ring color. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub color: Option<String>,
    /// `true` puts the ring back to the accent. Wins over `color`.
    #[uniffi(default = false)]
    pub clear_color: bool,
}
/// Changes to the field look. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormFieldSettingsPatch {
    /// The new edge color. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub border: Option<String>,
    /// `true` puts the edge back to the accent. Wins over `border`.
    #[uniffi(default = false)]
    pub clear_border: bool,
    /// The new background color. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub background: Option<String>,
    /// The new text color. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub color: Option<String>,
    /// From 0 to 1. A NaN or an infinity is `invalid-input`: JSON would
    /// carry it as `null`.
    #[uniffi(default = None)]
    pub tint: Option<f64>,
    /// The new tint for fields in no group. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub tint_color: Option<String>,
    /// `true` leaves fields in no group untinted. Wins over `tint_color`.
    #[uniffi(default = false)]
    pub clear_tint_color: bool,
    /// The new tint for fields anyone fills in. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub anyone_tint_color: Option<String>,
    /// `true` gives fields anyone fills in `tint_color`. Wins over `anyone_tint_color`.
    #[uniffi(default = false)]
    pub clear_anyone_tint_color: bool,
    /// The new placeholder text color. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub placeholder: Option<String>,
    /// The new edge for empty required fields. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub required: Option<String>,
    /// `true` removes that edge. Wins over `required`.
    #[uniffi(default = false)]
    pub clear_required: bool,
}
/// Changes to the form settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct FormSettingsPatch {
    /// The new validation. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub validation: Option<FormValidation>,
    /// Changes to the focus marking. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub focus: Option<FormFocusSettingsPatch>,
    /// Changes to the field look. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub fields: Option<FormFieldSettingsPatch>,
    /// Which fields people may fill in by hand. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub fillable: Option<FormFillable>,
    /// The whole `tools` list, as JSON (`FormToolInput[]`); read when a
    /// document opens. Refused with `invalid-input` for what is no list.
    #[uniffi(default = None)]
    pub tools_json: Option<String>,
}

/// A nullable color in a settings patch: a clear wins over a value.
fn put_color(group: &mut Map<String, Value>, key: &str, clear: bool, value: Option<String>) {
    if clear {
        group.insert(key.into(), Value::Null);
    } else if let Some(value) = value {
        group.insert(key.into(), json!(value));
    }
}

impl FormSettingsPatch {
    fn into_json(self) -> Result<Value, Error> {
        let mut out = Map::new();
        if let Some(validation) = self.validation {
            out.insert(
                "validation".into(),
                json!(match validation {
                    FormValidation::Scripts => "scripts",
                    FormValidation::None => "none",
                }),
            );
        }
        if let Some(focus) = self.focus {
            let mut group = Map::new();
            if focus.clear_color {
                group.insert("color".into(), Value::Null);
            } else if let Some(color) = focus.color {
                group.insert("color".into(), json!(color));
            }
            out.insert("focus".into(), Value::Object(group));
        }
        if let Some(fields) = self.fields {
            let mut group = Map::new();
            if fields.clear_border {
                group.insert("border".into(), Value::Null);
            } else if let Some(border) = fields.border {
                group.insert("border".into(), json!(border));
            }
            if let Some(background) = fields.background {
                group.insert("background".into(), json!(background));
            }
            if let Some(color) = fields.color {
                group.insert("color".into(), json!(color));
            }
            if let Some(tint) = fields.tint {
                if !tint.is_finite() {
                    return Err(plugin_error(
                        code::INVALID_INPUT,
                        "form",
                        format!("fields.tint is not finite: {tint}"),
                        None,
                        None,
                    ));
                }
                group.insert("tint".into(), json!(tint));
            }
            put_color(&mut group, "tintColor", fields.clear_tint_color, fields.tint_color);
            put_color(
                &mut group,
                "anyoneTintColor",
                fields.clear_anyone_tint_color,
                fields.anyone_tint_color,
            );
            put_color(&mut group, "placeholder", false, fields.placeholder);
            put_color(&mut group, "required", fields.clear_required, fields.required);
            out.insert("fields".into(), Value::Object(group));
        }
        if let Some(fillable) = self.fillable {
            out.insert("fillable".into(), fillable.to_json());
        }
        if let Some(tools) = self.tools_json {
            let tools: Value = serde_json::from_str(&tools).map_err(|e| {
                plugin_error(
                    code::INVALID_INPUT,
                    "form",
                    format!("tools is not JSON: {e}"),
                    None,
                    None,
                )
            })?;
            if !tools.is_array() {
                return Err(plugin_error(
                    code::INVALID_INPUT,
                    "form",
                    "tools must be a list",
                    None,
                    None,
                ));
            }
            out.insert("tools".into(), tools);
        }
        Ok(Value::Object(out))
    }
}
#[uniffi::export]
impl FormHandle {
    /// Current settings shared by this plugin registration.
    pub async fn settings(&self) -> Result<FormSettings, ViewerError> {
        self.cap
            .call(|c| {
                let settings = open(c)?.get_settings();
                let get = |key: &str| {
                    settings
                        .get(key)
                        .cloned()
                        .ok_or_else(|| invalid_state(format!("missing form setting {key}")))
                };
                let validation = match get("validation")?.as_str() {
                    Some("scripts") => FormValidation::Scripts,
                    Some("none") => FormValidation::None,
                    _ => return Err(invalid_state("invalid form validation setting".into())),
                };
                Ok(FormSettings {
                    validation,
                    focus: decode(get("focus")?)?,
                    fields: decode(get("fields")?)?,
                    fillable: FormFillable::from_json(&get("fillable")?)?,
                    tools_json: settings.get("tools").cloned().unwrap_or(json!([])).to_string(),
                })
            })
            .await
    }
    /// Merge only the named fields, preserving registration resources.
    pub async fn update_settings(&self, patch: FormSettingsPatch) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                let patch = patch.into_json()?;
                open(c)?.update_settings(&patch);
                Ok(())
            })
            .await
    }
    /// Restore the values supplied when the plugin was registered.
    pub async fn reset_settings(&self) -> Result<(), ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.reset_settings();
                Ok(())
            })
            .await
    }
}
