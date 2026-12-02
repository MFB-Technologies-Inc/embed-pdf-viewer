//! Live scalar settings; registration resources stay owned by Rust.

use super::*;

/// How the label over a redacted area looks.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RedactionTextSettings {
    /// The label's color, a CSS hex color.
    pub color: String,
    /// The label's font family.
    pub font_family: String,
    /// The label's font size in points. 0 sizes it to fit the area.
    pub font_size: f64,
}
/// The redaction settings, shared by every document. Every new mark takes its look from them.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RedactionSettings {
    /// The color painted over a redacted area, a CSS hex color.
    pub fill: String,
    /// How the label over each area looks.
    pub overlay_text: RedactionTextSettings,
}
#[uniffi::export]
impl RedactionHandle {
    /// Current settings shared by this plugin registration.
    pub async fn settings(&self) -> Result<RedactionSettings, ViewerError> {
        self.cap
            .call(|c| {
                let settings = open(c)?.get_settings();
                Ok(RedactionSettings {
                    fill: settings.overlay.fill,
                    overlay_text: RedactionTextSettings {
                        color: settings.overlay.text.color,
                        font_family: settings.overlay.text.font_family,
                        font_size: settings.overlay.text.font_size,
                    },
                })
            })
            .await
    }
    /// Merge only the named fields, preserving registration resources.
    pub async fn update_settings(&self, patch: RedactionConfig) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.update_settings(&(crate::RedactionConfig::from(patch)));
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
