//! Scalar signature settings; signer and trust ports remain registered resources.
use super::*;
/// The signature plugin's current settings.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SignatureSettings {
    /// What a mark does in a signature field. Absent means `Sign` while a key is set, else
    /// `Visual`.
    pub mode: Option<SignatureMode>,
    /// Whether a first signature may be a certification. It still needs the right to certify.
    pub allow_certify: bool,
    /// A timestamp authority is set.
    pub has_timestamp_authority: bool,
    /// A revocation source is set.
    pub has_revocation: bool,
    /// Whether adding validation data also adds a document timestamp, as proof the data was in the
    /// file by then.
    pub document_timestamp: bool,
    /// A revocation source for checking signatures is set.
    pub has_validation_revocation: bool,
    /// Trust for the timestamp authorities of what this plugin seals is set apart from the trust
    /// anchors (`ViewerHost::set_signature_timestamp_trust`).
    pub has_timestamp_trust: bool,
}
/// Changes to the signature settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SignatureSettingsPatch {
    /// The new mode. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub mode: Option<SignatureMode>,
    /// `true` clears the mode back to its default. Wins over `mode`.
    #[uniffi(default = false)]
    pub clear_mode: bool,
    /// Whether a first signature may be a certification. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub allow_certify: Option<bool>,
    /// A new timestamp authority, through the host's transport.
    #[uniffi(default = None)]
    pub timestamp_authority: Option<SignatureTimestampAuthority>,
    /// `true` removes the timestamp authority. Wins over `timestampAuthority`.
    #[uniffi(default = false)]
    pub clear_timestamp_authority: bool,
    /// A new revocation route, through the host's transport.
    #[uniffi(default = None)]
    pub revocation: Option<SignatureRevocationRoute>,
    /// `true` removes the revocation route. Wins over `revocation`.
    #[uniffi(default = false)]
    pub clear_revocation: bool,
    /// Whether adding validation data also adds a document timestamp. When absent, it stays as it
    /// is.
    #[uniffi(default = None)]
    pub document_timestamp: Option<bool>,
    /// A new route to ask for missing issuer certificates and revocation answers when checking
    /// signatures, through the host's transport. Requires trust anchors. Answers are used for
    /// that check only. Off by default.
    #[uniffi(default = None)]
    pub validation_revocation: Option<SignatureRevocationRoute>,
    /// `true` removes the route for checking. Wins over `validationRevocation`.
    #[uniffi(default = false)]
    pub clear_validation_revocation: bool,
}
#[uniffi::export]
impl SignatureHandle {
    /// Current settings shared by this plugin registration.
    pub async fn settings(&self) -> Result<SignatureSettings, ViewerError> {
        self.cap
            .call(|c| {
                // A host's empty trust slot is no setting.
                let settings = open(c)?.settings();
                Ok(SignatureSettings {
                    mode: settings.mode.map(Into::into),
                    allow_certify: settings.allow_certify,
                    has_timestamp_authority: settings.timestamp_authority.is_some(),
                    has_revocation: settings.revocation.is_some(),
                    document_timestamp: settings.document_timestamp,
                    has_validation_revocation: settings.validation_revocation.is_some(),
                    has_timestamp_trust: settings.timestamp_trust.is_some(),
                })
            })
            .await
    }
    /// Merge only the named fields, preserving registration resources.
    pub async fn update_settings(&self, patch: SignatureSettingsPatch) -> Result<(), ViewerError> {
        let (slot, post) = (self.transport.clone(), self.post.clone());
        self.cap
            .call(move |c| {
                let http: std::rc::Rc<dyn epdf_signature_core::transport::HttpTransport> =
                    std::rc::Rc::new(SlotTransport { slot, post });
                open(c)?.update_settings(
                    &(crate::SignatureConfig {
                        mode: if patch.clear_mode {
                            Some(None)
                        } else {
                            patch.mode.map(|mode| Some(mode.into()))
                        },
                        allow_certify: patch.allow_certify,
                        timestamp_authority: if patch.clear_timestamp_authority {
                            Some(None)
                        } else {
                            patch.timestamp_authority.map(|a| Some(a.signer(http.clone())))
                        },
                        revocation: if patch.clear_revocation {
                            Some(None)
                        } else {
                            patch.revocation.map(|r| Some(r.source(http.clone())))
                        },
                        validation_revocation: if patch.clear_validation_revocation {
                            Some(None)
                        } else {
                            patch.validation_revocation.map(|r| Some(r.source(http)))
                        },
                        document_timestamp: patch.document_timestamp,
                        ..Default::default()
                    }),
                );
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
