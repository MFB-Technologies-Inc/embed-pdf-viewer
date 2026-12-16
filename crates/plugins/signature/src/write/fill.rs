//! `write/fill.ts`: visual fills. The mark becomes the widget's appearance;
//! nothing is sealed; a clear takes it out. Each is one change on the
//! document's change queue (the op `forms.setSignatureAppearance`), so it is
//! one step of the history: an undo takes a placed mark out again, or brings
//! back the one a clear or another mark replaced. An image field (a push button
//! that takes an image) takes the mark as its picture, through the form
//! plugin's `setButtonImage()`: filling in, with the right to fill it in,
//! and one step to undo. That write refuses any other push button.

use epdf_kernel::bytes::Bytes;
use epdf_kernel::changes::StagedChange;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::Promise;
use serde_json::{Value, json};

use crate::contract::{Mark, OperationOptions, SignatureClearedEvent, SignatureFilledEvent};
use crate::controller::SignatureCapability;
use crate::js::truthy;
use crate::promise::{adopt, in_later_turn};
use crate::services::errors::verb;

impl SignatureCapability {
    /// `setAppearance(field, mark, options)`: draw `mark` into the field, or
    /// take the field's mark out (`None`). `unsupported` without the engine
    /// door, `conflict` on a signed field.
    fn set_appearance(
        &self,
        field: Value,
        mark: Option<Vec<u8>>,
        options: OperationOptions,
    ) -> Promise<()> {
        let this = self.clone();
        Promise::spawn(async move {
            let doc = this.cx().doc()?;
            if !doc.has("forms.setSignatureAppearance") {
                return Err(plugin_error(
                    code::UNSUPPORTED,
                    "signature",
                    "this engine cannot draw into a signature field",
                    None,
                    None,
                ));
            }
            if let Some(signature) = this.find_signature(&field)
                && signature.get("signed").is_some_and(truthy)
            {
                return Err(plugin_error(
                    code::CONFLICT,
                    "signature",
                    format!("'{}' is signed", crate::js::template(signature.get("fieldName"))),
                    None,
                    None,
                ));
            }
            // A call cancelled while its mark was read stages nothing.
            if let Some(signal) = options.signal.as_ref().filter(|s| s.aborted()) {
                return Err(plugin_error(
                    code::OPERATION_CANCELLED,
                    "signature",
                    "cancelled",
                    signal.reason_value(),
                    None,
                ));
            }
            let key = if mark.is_some() { "signature.fillField" } else { "signature.clearField" };
            let op = json!({
                "type": "forms.setSignatureAppearance",
                "field": field,
                "appearance": mark.map_or(Value::Null, |bytes| Bytes(bytes).to_json()),
            });
            let change =
                this.cx().changes()?.stage(StagedChange::ops(json!({ "key": key }), vec![op]))?;
            this.cancellable(options.signal, change.result()).await?;
            Ok(())
        })
    }

    /// `fillField(field, mark, options)`, unwrapped: the placement rule
    /// calls it as it is.
    pub(crate) fn fill_field_raw(
        &self,
        field: Value,
        mark: Mark,
        options: OperationOptions,
    ) -> Promise<()> {
        let this = self.clone();
        Promise::spawn(async move {
            this.assert_allowed_field("sign", &field, "signature.fillField")?;
            let busy = this.clone();
            adopt(this.with_busy(move || {
                Promise::spawn(async move {
                    let bytes =
                        in_later_turn(options.signal.as_ref(), busy.mark_bytes(&mark)).await?;
                    busy.set_appearance(field.clone(), Some(bytes), options).await?;
                    busy.clear_if_target(&field);
                    busy.0.events.filled.emit(&SignatureFilledEvent { field });
                    Ok(())
                })
            }))
            .await
        })
    }

    /// `fillImageField(field, mark, options)`: put a mark into an image field
    /// as its picture: the form plugin's write, so the form's right
    /// (`canFill`) gates it and the app's undo takes it back.
    pub(crate) fn fill_image_field(
        &self,
        field: Value,
        mark: Mark,
        options: OperationOptions,
    ) -> Promise<()> {
        let this = self.clone();
        let busy = self.with_busy(move || {
            Promise::spawn(async move {
                let bytes = in_later_turn(options.signal.as_ref(), this.mark_bytes(&mark)).await?;
                let image = serde_json::json!({ "source": Bytes(bytes).to_json() });
                this.form().set_button_image(field.clone(), Some(image), options.signal).await?;
                this.clear_if_target(&field);
                this.0.events.filled.emit(&SignatureFilledEvent { field });
                Ok(())
            })
        });
        Promise::spawn(async move { adopt(busy).await })
    }

    /// `fillField(field, mark, options)`: draw a mark into a field without
    /// signing. Fires `onFilled`. Rejects `permission-denied` for a field
    /// you may not fill in, `conflict` on a signed field.
    pub fn fill_field(&self, field: Value, mark: Mark, options: OperationOptions) -> Promise<()> {
        verb(self.fill_field_raw(field, mark, options))
    }

    /// `clearField(field, options)`: take a drawn mark out of a field.
    /// Fires `onCleared`.
    pub fn clear_field(&self, field: Value, options: OperationOptions) -> Promise<()> {
        let this = self.clone();
        verb(Promise::spawn(async move {
            this.assert_allowed_field("sign", &field, "signature.clearField")?;
            let busy = this.clone();
            adopt(this.with_busy(move || {
                Promise::spawn(async move {
                    busy.set_appearance(field.clone(), None, options).await?;
                    busy.0.events.cleared.emit(&SignatureClearedEvent { field });
                    Ok(())
                })
            }))
            .await
        }))
    }
}
