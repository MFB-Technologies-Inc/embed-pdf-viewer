//! History submission and confirmation across the kernel-thread boundary.
use crate::{HistoryCapability, HistoryConfig};
use epdf_ffi::{KernelBound, KernelPost, PluginErrorInfo, Subscription, ViewerError};
use epdf_kernel::{Error, Unsubscribe};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// A value a change label fills into its translated text.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum HistoryLabelValue {
    /// A text value.
    Text { value: String },
    /// A number value.
    Number { value: f64 },
}
/// What a change is called in the undo history: a translation key and the values its text fills in.
/// Translate it with the i18n plugin to show "Undo Delete page" and the like.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct HistoryChangeLabel {
    /// The translation key.
    pub key: String,
    /// The values the translated text fills in, by name.
    pub values: HashMap<String, HistoryLabelValue>,
}
impl HistoryChangeLabel {
    pub fn from_json(value: &Value) -> Result<Self, Error> {
        let invalid = || {
            Error::named(
                "InvalidState",
                "history label must contain a key and string/number values",
            )
            .with("code", "invalid-state")
        };
        let object = value.as_object().ok_or_else(invalid)?;
        let key = object.get("key").and_then(Value::as_str).ok_or_else(invalid)?.to_owned();
        let values = object
            .iter()
            .filter(|(key, _)| key.as_str() != "key")
            .map(|(key, value)| {
                let value = match value {
                    Value::String(value) => HistoryLabelValue::Text { value: value.clone() },
                    Value::Number(value) => {
                        HistoryLabelValue::Number { value: value.as_f64().ok_or_else(invalid)? }
                    }
                    _ => return Err(invalid()),
                };
                Ok((key.clone(), value))
            })
            .collect::<Result<_, Error>>()?;
        Ok(Self { key, values })
    }
}
/// The history settings, shared by every document.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct HistorySettings {
    /// How many steps undo can go back. The oldest go first once the limit is reached. Defaults to
    /// 100.
    pub limit: f64,
}
/// Changes to the history settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct HistorySettingsPatch {
    /// The new step limit. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub limit: Option<f64>,
}
/// Why an undo or a redo was refused.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum HistoryUndoFailure {
    /// The change can't be undone any more, and the history dropped it and everything before it.
    Unavailable,
    /// The engine refused it for another reason (`error` says which). The history kept it, so you
    /// can try again.
    Refused,
}
/// Something the history plugin reports.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum HistoryEvent {
    /// An undo or a redo went through.
    Undone {
        /// What was undone or redone.
        label: HistoryChangeLabel,
        /// `true` for a redo.
        redo: bool,
        /// How many of the change's parts were left alone, in whole or in part, because someone
        /// changed them since. 0 when everything was undone.
        skipped: u64,
    },
    /// An undo or a redo was refused.
    UndoFailed {
        /// What the undo or redo was for.
        label: HistoryChangeLabel,
        /// `true` for a redo.
        redo: bool,
        /// Why it was refused.
        reason: HistoryUndoFailure,
        /// The error it was refused with.
        error: PluginErrorInfo,
    },
    /// The history settings changed.
    SettingsChanged {
        /// The settings as they are now.
        settings: HistorySettings,
        /// The names of the settings that changed.
        changed: Vec<String>,
    },
}
/// Receives the history plugin's events for one document. Called on the viewer's thread: return
/// quickly.
#[uniffi::export(with_foreign)]
pub trait HistoryEventListener: Send + Sync {
    /// One event happened.
    fn on_event(&self, event: HistoryEvent);
    /// The document closed, so no more events will come. Not called after you cancel the
    /// subscription yourself.
    fn on_end(&self);
}
fn open(cap: &HistoryCapability) -> Result<&HistoryCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(epdf_kernel::error::plugin_error(
            "instance-closed",
            "history",
            "the document is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}
/// Undo and redo for one document. Calls fail with `instance-closed` once the document is closed.
#[derive(uniffi::Object)]
pub struct HistoryHandle {
    cap: KernelBound<HistoryCapability>,
    post: KernelPost,
}
impl HistoryHandle {
    pub fn new(cap: HistoryCapability, post: KernelPost) -> Arc<Self> {
        Arc::new(Self { cap: KernelBound::new(cap, post.clone()), post })
    }
}
#[uniffi::export]
impl HistoryHandle {
    /// Whether there's a change to undo.
    pub async fn can_undo(&self) -> Result<bool, ViewerError> {
        self.cap.call(|cap| Ok(open(cap)?.can_undo())).await
    }
    /// Whether there's an undone change to redo.
    pub async fn can_redo(&self) -> Result<bool, ViewerError> {
        self.cap.call(|cap| Ok(open(cap)?.can_redo())).await
    }
    /// What the next undo would undo. Absent when there's nothing to undo.
    pub async fn undo_label(&self) -> Result<Option<HistoryChangeLabel>, ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?.get_undo_label().as_ref().map(HistoryChangeLabel::from_json).transpose()
            })
            .await
    }
    /// What the next redo would redo. Absent when there's nothing to redo.
    pub async fn redo_label(&self) -> Result<Option<HistoryChangeLabel>, ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?.get_redo_label().as_ref().map(HistoryChangeLabel::from_json).transpose()
            })
            .await
    }
    /// Submits undo; confirmation or refusal follows through events. Empty history is a no-op.
    pub async fn undo(&self) -> Result<(), ViewerError> {
        self.cap.call(|cap| open(cap)?.undo()).await
    }
    /// Submits a redo; the outcome arrives as an `Undone` or `UndoFailed` event. Does nothing when
    /// there's nothing to redo.
    pub async fn redo(&self) -> Result<(), ViewerError> {
        self.cap.call(|cap| open(cap)?.redo()).await
    }
    /// Forgets every step, so there's nothing left to undo or redo.
    pub async fn clear(&self) -> Result<(), ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?.clear();
                Ok(())
            })
            .await
    }
    /// The history settings as they are now.
    pub async fn settings(&self) -> Result<HistorySettings, ViewerError> {
        self.cap.call(|cap| Ok(HistorySettings { limit: open(cap)?.get_settings().limit })).await
    }
    /// Changes the history settings for every document. Fields left out stay as they are.
    pub async fn update_settings(&self, patch: HistorySettingsPatch) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.update_settings(&HistoryConfig { limit: patch.limit });
                Ok(())
            })
            .await
    }
    /// Puts the history settings back to the values the viewer was created with.
    pub async fn reset_settings(&self) -> Result<(), ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?.reset_settings();
                Ok(())
            })
            .await
    }
    /// Listens to this document's history events until you cancel the returned subscription or the
    /// document closes.
    pub fn subscribe(&self, listener: Arc<dyn HistoryEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |cap| {
            let ending = listener.clone();
            slot.fill_until_end(
                cap.lifetime(),
                || {
                    let to = listener.clone();
                    let undone = cap.on_undone(move |event| {
                        to.on_event(HistoryEvent::Undone {
                            label: HistoryChangeLabel::from_json(&event.label)?,
                            redo: event.redo,
                            skipped: event.skipped,
                        });
                        Ok(())
                    });
                    let to = listener.clone();
                    let failed = cap.on_undo_failed(move |event| {
                        to.on_event(HistoryEvent::UndoFailed {
                            label: HistoryChangeLabel::from_json(&event.label)?,
                            redo: event.redo,
                            reason: match event.reason {
                                crate::UndoFailure::Unavailable => HistoryUndoFailure::Unavailable,
                                crate::UndoFailure::Refused => HistoryUndoFailure::Refused,
                            },
                            error: PluginErrorInfo::of("history", &event.error),
                        });
                        Ok(())
                    });
                    let settings = cap.on_settings_changed(move |event| {
                        listener.on_event(HistoryEvent::SettingsChanged {
                            settings: HistorySettings { limit: event.settings.limit },
                            changed: event.changed_keys.clone(),
                        });
                        Ok(())
                    });
                    Unsubscribe::new(move || {
                        for off in [undone, failed, settings] {
                            off.call();
                        }
                    })
                },
                move || ending.on_end(),
            );
        });
        subscription
    }
}
