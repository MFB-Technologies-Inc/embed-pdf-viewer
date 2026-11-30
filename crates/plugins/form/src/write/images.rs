//! `write/images.ts`: an image field's picture: `setButtonImage()` puts one
//! in, or takes it out. It is filling in, gated by the right to fill the
//! field in, as `setValue()` is, and it goes through the form's change path
//! the way a value does: one change, one step to undo, the field's events,
//! and the plugin's own prediction of `hasImage` (the engine predicts none),
//! so the box says it holds a picture at once and shows it once the engine
//! has drawn it.
//!
//! Only an image field takes one (`isImageField`): any other push button is
//! refused, a button that only shows a picture among them. A call cancelled
//! while its picture loads stages nothing.

use epdf_kernel::changes::StagedChange;
use epdf_kernel::error::{code, to_plugin_error};
use epdf_kernel::rt::Promise;
use epdf_kernel::signal::AbortSignal;
use epdf_plugin_annotation::binary::resolve_binary_source;
use serde_json::{Value, json};

use crate::controller::CAPABILITY;
use crate::model::{field_by_ref, is_image_field};
use crate::value::{get, items, str_of};
use crate::write::cancelled::throw_if_cancelled;

impl crate::controller::Core {
    /// `setButtonImage(ref, image, options)`: put a picture into an image
    /// field (`{ source }`: a PNG, a JPEG or a one-page PDF), or `None` takes
    /// it out. Resolves `{ field }`, the field as it is now.
    pub fn set_button_image(
        &self,
        reference: Value,
        image: Option<Value>,
        signal: Option<AbortSignal>,
    ) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            if me.view().snapshot.is_none() {
                me.fields.settled().await?;
            }
            let index = me.view();
            let Some(field) = field_by_ref(&index, &reference).cloned() else {
                return Err(me.error(code::NOT_FOUND, "no form field has this ref"));
            };
            let name = crate::value::string_of(get(&field, "name"));
            if str_of(&field, "kind") != Some("pushbutton") {
                return Err(me.error(code::INVALID_INPUT, format!("'{name}' is no push button")));
            }
            if !is_image_field(&field) {
                return Err(me.error(
                    code::INVALID_INPUT,
                    format!(
                        "'{name}' is a push button that takes no image: only an image field does (`takesImage`)"
                    ),
                ));
            }
            me.assert_may_fill(&field, "form.setButtonImage")?;
            // The bytes are the call's: a copy the change owns, whatever the app passed.
            let bytes = match &image {
                None => Value::Null,
                Some(image) => {
                    let source =
                        image.get("source").cloned().unwrap_or_else(epdf_kernel::undefined);
                    let resolved = resolve_binary_source(&source).await?;
                    epdf_kernel::bytes::Bytes(resolved.bytes).to_json()
                }
            };
            // The picture may have taken a while to load: a call cancelled by now stages nothing.
            throw_if_cancelled(signal.as_ref())?;
            let field_ref = get(&field, "ref").cloned().unwrap_or(Value::Null);
            let op = json!({ "type": "forms.setButtonImage", "field": field_ref, "image": bytes });
            let undo = crate::sync::predict::undo_look_of(&me.view(), std::slice::from_ref(&op));
            let mut change = StagedChange::ops(json!({ "key": "form.setButtonImage" }), vec![op]);
            change.undo = undo;
            let change = me.cx.changes()?.stage(change)?;
            match me.cancellable(signal, change.result()).await {
                Ok(result) => {
                    let item = items(&result, "items").first().cloned().unwrap_or(Value::Null);
                    let answered = if str_of(&item, "type") == Some("forms.setButtonImage") {
                        get(&item, "field").cloned().unwrap_or(Value::Null)
                    } else {
                        field
                    };
                    Ok(json!({ "field": answered }))
                }
                Err(error) => Err(to_plugin_error(CAPABILITY, &error)),
            }
        })
    }
}
