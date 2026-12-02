use super::*;

fn cancellable_operation<T: Clone + 'static>(
    run: impl FnOnce(epdf_kernel::signal::AbortSignal) -> Result<epdf_kernel::Promise<T>, Error>,
) -> Result<epdf_kernel::Promise<T>, Error> {
    let signal = epdf_kernel::signal::AbortSignal::new();
    let task = run(signal.clone())?;
    Ok(epdf_kernel::cancellable::cancellable("form", Some(signal.clone()), task)
        .with_abort_member(move |reason| signal.abort(Error::abort(reason))))
}

/// The form owner's settings-panel control vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FormSettingControl {
    /// A line of text.
    Text,
    /// An on/off switch.
    Flag,
    /// A number.
    Number,
    /// An editable list of options.
    Options,
    /// One choice from `options`.
    Choice,
    /// Several choices from `options`.
    Choices,
    /// Who fills the field in: one of `assignments` (#1171).
    Assignment,
    /// A date or a time format: one of `format_kinds`, with its patterns
    /// (#1167).
    Format,
}

/// One control of a field's settings panel (`FormFieldSetting`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormSettingProperty {
    /// The setting's key in `values_json`.
    pub key: String,
    /// The control a panel shows.
    pub control: FormSettingControl,
    /// The label, in English.
    pub label: String,
    /// The translation key for the label.
    pub label_key: String,
    /// The lowest number a `Number` control takes. `None` for no minimum.
    pub min: Option<f64>,
    /// Whether a choice control also takes a value of its own. `None` when it doesn't apply.
    pub free: Option<bool>,
    /// A choice's or a list's options.
    pub options: Option<Vec<String>>,
    /// A text control whose value is trimmed (the placeholder).
    pub trimmed: Option<bool>,
    /// The longest a text control's value may be, in characters.
    pub max_length: Option<u32>,
    /// An `Assignment` control's choices, in order.
    pub assignments: Option<Vec<FormFieldAssignment>>,
    /// A `Format` control's kinds (`date`, `time`).
    pub format_kinds: Option<Vec<String>>,
    /// A `Format` control's standard date patterns.
    pub date_patterns: Option<Vec<String>>,
    /// A `Format` control's standard time patterns.
    pub time_patterns: Option<Vec<String>>,
}

impl FormSettingProperty {
    fn from_json(value: &Value) -> Result<Self, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Head {
            key: String,
            control: FormSettingControl,
            label: String,
            label_key: String,
            #[serde(default)]
            min: Option<f64>,
            #[serde(default)]
            free: Option<bool>,
            #[serde(default)]
            trimmed: Option<bool>,
        }
        let head: Head = decode_ref(value)?;
        let strings = |v: Option<&Value>| -> Result<Option<Vec<String>>, Error> {
            v.filter(|v| !v.is_null()).map(decode_ref).transpose()
        };
        let assignment_control = head.control == FormSettingControl::Assignment;
        Ok(FormSettingProperty {
            options: if assignment_control { None } else { strings(value.get("options"))? },
            assignments: assignment_control.then(|| {
                value
                    .get("options")
                    .and_then(Value::as_array)
                    .map_or(&[][..], Vec::as_slice)
                    .iter()
                    .map(|a| FormFieldAssignment::from_json(Some(a)))
                    .collect()
            }),
            max_length: whole(value.get("maxLength")),
            format_kinds: strings(value.get("kinds"))?,
            date_patterns: strings(value.get("patterns").and_then(|p| p.get("date")))?,
            time_patterns: strings(value.get("patterns").and_then(|p| p.get("time")))?,
            key: head.key,
            control: head.control,
            label: head.label,
            label_key: head.label_key,
            min: head.min,
            free: head.free,
            trimmed: head.trimmed,
        })
    }
}

/// Family-specific descriptors and their open engine values.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormFieldPanelSettings {
    /// The controls, in panel order.
    pub properties: Vec<FormSettingProperty>,
    /// The field's current values, as a JSON object keyed by setting.
    pub values_json: String,
}

fn object_payload(source: &str, kind: &str) -> Result<Value, Error> {
    let value: Value = serde_json::from_str(source).map_err(|error| {
        plugin_error(
            code::INVALID_INPUT,
            "form",
            format!("{kind} is not JSON: {error}"),
            None,
            None,
        )
    })?;
    if !value.is_object() {
        return Err(plugin_error(
            code::INVALID_INPUT,
            "form",
            format!("{kind} must be an object"),
            None,
            None,
        ));
    }
    Ok(value)
}

/// A widget's annotation row, including its typed identity and page-space bounds.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormWidgetRecord {
    /// The widget annotation.
    pub annotation_ref: AnnotationRef,
    /// The page it's on.
    pub page: PageRef,
    /// Its box in page space.
    pub bounds: Rect,
    /// A push button's layout of its caption and picture; `None` for every
    /// other widget.
    pub layout: Option<FormWidgetLayout>,
    /// The engine's widget row, as JSON.
    pub fields_json: String,
}

fn widget_out(value: &Value) -> Result<FormWidgetRecord, Error> {
    Ok(FormWidgetRecord {
        annotation_ref: AnnotationRef::from_json(&value["ref"])?,
        page: page_of(&value["page"])?,
        bounds: rect_of(&value["rect"]),
        layout: FormWidgetLayout::from_json(value.get("layout")),
        fields_json: value.to_string(),
    })
}

/// What `set_button_image` wrote (`FormFieldUpdateResult`): the field as it
/// is now, and the rows of the widgets it drew again.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct FormFieldUpdateResult {
    /// The field as it is now.
    pub field: FormField,
    /// The widgets it drew again.
    pub widgets: Vec<FormWidgetRecord>,
}

/// The op `forms.setButtonImage`, with the picture as a payload.
fn button_image_op(field_ref: &FormFieldRef, image: Option<&[u8]>) -> Value {
    let image =
        image.map_or(Value::Null, |bytes| epdf_kernel::bytes::Bytes(bytes.to_vec()).to_json());
    json!({ "type": "forms.setButtonImage", "field": field_ref_json(field_ref), "image": image })
}

/// The one item of a one-op change, read as `FormFieldUpdateResult`.
fn button_image_result(answer: &Value) -> Result<FormFieldUpdateResult, Error> {
    let item = answer["items"].get(0).filter(|item| item["type"] == "forms.setButtonImage");
    let Some(item) = item else {
        let wrote = answer["items"].get(0).map_or("nothing".into(), |i| i["type"].to_string());
        return Err(Error::engine("Unknown", format!("forms.setButtonImage wrote {wrote}")));
    };
    Ok(FormFieldUpdateResult {
        field: FormField::from_json(&item["field"])?,
        widgets: item["widgets"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .map(widget_out)
            .collect::<Result<_, Error>>()?,
    })
}

/// A position in the calculation order names a neighbour, never a transient index.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum FormCalculationPosition {
    /// First.
    Start,
    /// Last.
    End,
    /// Just before `field`.
    Before { field: FormFieldRef },
    /// Just after `field`.
    After { field: FormFieldRef },
}

impl FormCalculationPosition {
    fn to_json(&self) -> Value {
        match self {
            Self::Start => json!("start"),
            Self::End => json!("end"),
            Self::Before { field } => json!({"before": field_ref_json(field)}),
            Self::After { field } => json!({"after": field_ref_json(field)}),
        }
    }
}

#[uniffi::export]
impl FormHandle {
    /// The settings panel for a field: its controls and their values. `None` for a field the form
    /// doesn't have.
    pub async fn field_settings(
        &self,
        field_ref: FormFieldRef,
    ) -> Result<Option<FormFieldPanelSettings>, ViewerError> {
        self.cap
            .call(move |capability| {
                open(capability)?
                    .get_field_settings(&field_ref_json(&field_ref))
                    .map(|settings| {
                        Ok(FormFieldPanelSettings {
                            properties: settings["properties"]
                                .as_array()
                                .map_or(&[][..], Vec::as_slice)
                                .iter()
                                .map(FormSettingProperty::from_json)
                                .collect::<Result<_, Error>>()?,
                            values_json: settings["values"].to_string(),
                        })
                    })
                    .transpose()
            })
            .await
    }

    /// The engine's FormFieldDraft, including family options and action/script data.
    /// Cancellation ends the wait; admitted changes remain kernel-owned.
    pub async fn create_draft(
        &self,
        draft_json: String,
        cancel: Arc<CancelToken>,
    ) -> Result<FormField, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |capability| {
                    let draft = object_payload(&draft_json, "a form draft")?;
                    cancellable_operation(
                        |signal| Ok(open(capability)?.create(draft, Some(signal))),
                    )
                },
                |result| field_result(&result),
            )
            .await?
    }

    /// The engine's FormFieldPatch: omission preserves a value; null clears it.
    pub async fn update_patch(
        &self,
        field_ref: FormFieldRef,
        patch_json: String,
        cancel: Arc<CancelToken>,
    ) -> Result<FormField, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |capability| {
                    let patch = object_payload(&patch_json, "a form patch")?;
                    cancellable_operation(|signal| {
                        Ok(open(capability)?.update(
                            field_ref_json(&field_ref),
                            patch,
                            Some(signal),
                        ))
                    })
                },
                |result| field_result(&result),
            )
            .await?
    }

    /// The engine's WidgetPlacement, including appearance and action data.
    pub async fn add_widget_placement(
        &self,
        field_ref: FormFieldRef,
        placement_json: String,
        cancel: Arc<CancelToken>,
    ) -> Result<FormWidgetAdded, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |capability| {
                    let placement = object_payload(&placement_json, "a widget placement")?;
                    cancellable_operation(|signal| {
                        Ok(open(capability)?.add_widget(
                            field_ref_json(&field_ref),
                            placement,
                            Some(signal),
                        ))
                    })
                },
                |result| {
                    Ok::<_, ViewerError>(FormWidgetAdded {
                        field: field_result(&result)?,
                        widget_json: result["widget"].to_string(),
                    })
                },
            )
            .await?
    }

    /// A widget's row. `None` for a widget that isn't there.
    pub async fn widget(
        &self,
        widget: AnnotationRef,
    ) -> Result<Option<FormWidgetRecord>, ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?
                    .get_widget(&annotation_ref_json(&widget))
                    .as_deref()
                    .map(widget_out)
                    .transpose()
            })
            .await
    }

    /// Every widget annotation of this field in its own order.
    pub async fn field_widgets(
        &self,
        field_ref: FormFieldRef,
    ) -> Result<Vec<FormWidgetRecord>, ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?
                    .get_widgets(&field_ref_json(&field_ref))
                    .iter()
                    .map(|w| widget_out(w))
                    .collect()
            })
            .await
    }

    /// The field whose widget is selected in design mode. `None` when there's none.
    pub async fn selected_field(&self) -> Result<Option<FormField>, ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.get_selected_field().as_deref().map(FormField::from_json).transpose()
            })
            .await
    }

    /// Reorder calculated fields. Cancellation ends the wait while an admitted change remains kernel-owned.
    pub async fn reorder_calculations(
        &self,
        fields: Vec<FormFieldRef>,
        position: FormCalculationPosition,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<Option<FormFieldRef>>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let fields = fields.iter().map(field_ref_json).collect();
                    cancellable_operation(|signal| {
                        Ok(open(c)?.reorder_calculations(
                            Value::Array(fields),
                            position.to_json(),
                            Some(signal),
                        ))
                    })
                },
                |result| {
                    let refs = result["calculationOrder"]
                        .as_array()
                        .ok_or_else(|| invalid_state("a calculation order is not a list".into()))?;
                    refs.iter()
                        .map(|r| if r.is_null() { Ok(None) } else { field_ref_of(r).map(Some) })
                        .collect::<Result<_, Error>>()
                        .map_err(ViewerError::from)
                },
            )
            .await?
    }

    /// The engine's open FormWidgetPatch payload. Cancellation ends the wait;
    /// the kernel still reconciles a change it has already admitted.
    pub async fn update_widget(
        &self,
        widget: AnnotationRef,
        patch_json: String,
        cancel: Arc<CancelToken>,
    ) -> Result<FormWidgetRecord, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let patch: Value = serde_json::from_str(&patch_json).map_err(|e| {
                        plugin_error(
                            code::INVALID_INPUT,
                            "form",
                            format!("a widget patch is not JSON: {e}"),
                            None,
                            None,
                        )
                    })?;
                    if !patch.is_object() {
                        return Err(plugin_error(
                            code::INVALID_INPUT,
                            "form",
                            "a widget patch must be an object",
                            None,
                            None,
                        ));
                    }
                    cancellable_operation(|signal| {
                        Ok(open(c)?.update_widget(
                            annotation_ref_json(&widget),
                            patch,
                            Some(signal),
                        ))
                    })
                },
                |result| widget_out(&result["widget"]).map_err(ViewerError::from),
            )
            .await?
    }

    /// Put a picture in every widget of a push button, or with `None` take
    /// it out (`doc.forms.setButtonImage`): a PNG, a JPEG or a one-page PDF,
    /// fitted whole inside each widget's border and shown as each widget's
    /// `layout` says. The engine's own verb: it goes straight to the engine
    /// as one change, outside the history's undo (`HistoryHandle::undo`), so
    /// an undo after it steps back over the change before it, not the
    /// picture. The form hears it as an update. It is filling in, gated by
    /// `doc.forms.fill` or the field's group. Refused with
    /// `invalid-input` for a field of another family, `permission-denied`
    /// for one a signature locked or the session may not fill, `not-found`
    /// for a field the document doesn't have.
    pub async fn set_button_image(
        &self,
        field_ref: FormFieldRef,
        image: Option<Vec<u8>>,
        cancel: Arc<CancelToken>,
    ) -> Result<FormFieldUpdateResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let doc = open(c)?.doc_or_throw()?;
                    let op = button_image_op(&field_ref, image.as_deref());
                    Ok(doc.call("apply", None, vec![json!({ "ops": [op] })]))
                },
                |answer| button_image_result(&answer).map_err(ViewerError::from),
            )
            .await?
    }

    /// Delete the widget from its page and field. A detached widget has no remaining field.
    /// Cancellation ends the wait while an admitted change remains kernel-owned.
    pub async fn delete_widget(
        &self,
        widget: AnnotationRef,
        cancel: Arc<CancelToken>,
    ) -> Result<Option<FormField>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    cancellable_operation(|signal| {
                        Ok(open(c)?.delete_widget(annotation_ref_json(&widget), Some(signal)))
                    })
                },
                |result| {
                    if result["field"].is_null() {
                        Ok(None)
                    } else {
                        FormField::from_json(&result["field"]).map(Some).map_err(ViewerError::from)
                    }
                },
            )
            .await?
    }
}
