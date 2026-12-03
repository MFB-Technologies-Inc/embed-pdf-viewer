//! Live scalar settings; registration resources stay owned by Rust.

use super::*;

pub use crate::{ActionTriggers, OpenSequence, TriggerGates};
/// Who scripts think the user is. A field left out uses the document's own value.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct ActionsScriptIdentity {
    /// The user's name. Absent for the document's own.
    #[uniffi(default = None)]
    pub name: Option<String>,
    /// The login name. Absent for the document's own.
    #[uniffi(default = None)]
    pub login_name: Option<String>,
    /// The company. Absent for the document's own.
    #[uniffi(default = None)]
    pub corporation: Option<String>,
    /// The email address. Absent for the document's own.
    #[uniffi(default = None)]
    pub email: Option<String>,
}
impl From<epdf_acrojs::PartialScriptIdentity> for ActionsScriptIdentity {
    fn from(identity: epdf_acrojs::PartialScriptIdentity) -> Self {
        Self {
            name: identity.name,
            login_name: identity.login_name,
            corporation: identity.corporation,
            email: identity.email,
        }
    }
}
impl From<ActionsScriptIdentity> for epdf_acrojs::PartialScriptIdentity {
    fn from(identity: ActionsScriptIdentity) -> Self {
        Self {
            name: identity.name,
            login_name: identity.login_name,
            corporation: identity.corporation,
            email: identity.email,
        }
    }
}
/// A value override or a provider kept at the registration boundary.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ActionsScriptIdentitySetting {
    /// These values.
    Value {
        /// The identity.
        identity: ActionsScriptIdentity,
    },
    /// Reading settings never executes the provider.
    RegisteredProvider,
}
/// The JavaScript settings.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionsJavaScriptSettings {
    /// Whether documents run JavaScript.
    pub enabled: bool,
    /// The scalar overrides, or a marker for a registered dynamic provider.
    pub identity: Option<ActionsScriptIdentitySetting>,
}
/// The actions plugin's current settings.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionsSettings {
    /// The policy per action type and origin.
    pub policy: ActionPolicy,
    /// Which trigger families run.
    pub triggers: ActionTriggers,
    /// When the document-open sequence runs.
    pub open_sequence: OpenSequence,
    /// The JavaScript settings.
    pub javascript: ActionsJavaScriptSettings,
}
/// Changes to the JavaScript settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct ActionsJavaScriptSettingsPatch {
    /// Applies to documents opened after the update, as in the Rust contract.
    #[uniffi(default = None)]
    pub enabled: Option<bool>,
    /// The new identity. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub identity: Option<ActionsScriptIdentity>,
    /// `true` clears the identity. Wins over `identity`.
    #[uniffi(default = false)]
    pub clear_identity: bool,
}
/// Changes to the actions settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct ActionsSettingsPatch {
    /// Changes to the policy. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub policy: Option<ActionPolicyPatch>,
    /// Which trigger families to turn on or off. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub triggers: Option<TriggerGates>,
    /// When the open sequence runs. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub open_sequence: Option<OpenSequence>,
    /// Changes to the JavaScript settings. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub javascript: Option<ActionsJavaScriptSettingsPatch>,
}
impl From<ActionsSettingsPatch> for crate::ActionsSettingsPatch {
    fn from(patch: ActionsSettingsPatch) -> Self {
        Self {
            policy: patch.policy,
            triggers: patch.triggers,
            open_sequence: patch.open_sequence,
            javascript: patch.javascript.map(|javascript| crate::JavaScriptSettingsPatch {
                enabled: javascript.enabled,
                identity: if javascript.clear_identity {
                    Some(None)
                } else {
                    javascript
                        .identity
                        .map(|identity| Some(crate::ActionsScriptIdentity::Value(identity.into())))
                },
            }),
        }
    }
}
#[uniffi::export]
impl ActionsHandle {
    /// Current settings shared by this plugin registration.
    pub async fn settings(&self) -> Result<ActionsSettings, ViewerError> {
        self.cap
            .call(|c| {
                let settings = open(c)?.get_settings();
                Ok(ActionsSettings {
                    policy: settings.policy,
                    triggers: settings.triggers,
                    open_sequence: settings.open_sequence,
                    javascript: ActionsJavaScriptSettings {
                        enabled: settings.javascript.enabled,
                        identity: settings.javascript.identity.map(|identity| match identity {
                            crate::ActionsScriptIdentity::Value(value) => {
                                ActionsScriptIdentitySetting::Value { identity: value.into() }
                            }
                            crate::ActionsScriptIdentity::Function(_) => {
                                ActionsScriptIdentitySetting::RegisteredProvider
                            }
                        }),
                    },
                })
            })
            .await
    }
    /// Merge only the named fields, preserving registration resources.
    pub async fn update_settings(&self, patch: ActionsSettingsPatch) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.update_settings(&(crate::ActionsSettingsPatch::from(patch)));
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
