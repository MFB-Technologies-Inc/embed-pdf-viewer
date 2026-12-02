//! Live scalar settings; registration resources stay owned by Rust.

use super::*;

/// The grips at the ends of a selection, on touch screens.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SelectionHandleSettings {
    /// The grips' color, a CSS color. `None` uses the viewer's accent color.
    pub color: Option<String>,
    /// The grips' shadow, a CSS `box-shadow` value.
    pub shadow: String,
}
/// The selection settings, shared by every document.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SelectionSettings {
    /// How far in screen points the pointer travels before a press becomes a drag that selects.
    pub drag_threshold_px: f64,
    /// The color of selected text, a CSS color. `None` uses the viewer's accent color at 35%.
    pub color: Option<String>,
    /// How the selection grips look.
    pub handles: SelectionHandleSettings,
}
/// Changes to the grip settings. A `None` field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SelectionHandleSettingsPatch {
    /// The new grip color, a CSS color. `None` leaves it as it is.
    #[uniffi(default = None)]
    pub color: Option<String>,
    /// Clear overrides the supplied value; omission keeps the current color.
    #[uniffi(default = false)]
    pub clear_color: bool,
    /// The new grip shadow, a CSS `box-shadow` value. `None` leaves it as it is.
    #[uniffi(default = None)]
    pub shadow: Option<String>,
}
/// Changes to the selection settings. A `None` field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SelectionSettingsPatch {
    /// The new drag threshold in screen points. `None` leaves it as it is.
    #[uniffi(default = None)]
    pub drag_threshold_px: Option<f64>,
    /// The new selection color, a CSS color. `None` leaves it as it is.
    #[uniffi(default = None)]
    pub color: Option<String>,
    /// `true` sets the selection color back to the accent color. Wins over `color`.
    #[uniffi(default = false)]
    pub clear_color: bool,
    /// Changes to the grip settings. `None` leaves them as they are.
    #[uniffi(default = None)]
    pub handles: Option<SelectionHandleSettingsPatch>,
}
impl From<SelectionSettingsPatch> for crate::SelectionConfig {
    fn from(patch: SelectionSettingsPatch) -> Self {
        Self {
            drag_threshold_px: patch.drag_threshold_px,
            color: if patch.clear_color { Some(None) } else { patch.color.map(Some) },
            handles: patch.handles.map(|handles| crate::SelectionHandleConfig {
                color: if handles.clear_color { Some(None) } else { handles.color.map(Some) },
                shadow: handles.shadow,
            }),
        }
    }
}
#[uniffi::export]
impl SelectionHandle {
    /// Current settings shared by this plugin registration.
    pub async fn settings(&self) -> Result<SelectionSettings, ViewerError> {
        self.cap
            .call(|c| {
                let settings = open(c)?.get_settings();
                Ok(SelectionSettings {
                    drag_threshold_px: settings.drag_threshold_px,
                    color: settings.color,
                    handles: SelectionHandleSettings {
                        color: settings.handles.color,
                        shadow: settings.handles.shadow,
                    },
                })
            })
            .await
    }
    /// Merge only the named fields, preserving registration resources.
    pub async fn update_settings(&self, patch: SelectionSettingsPatch) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.update_settings(&(crate::SelectionConfig::from(patch)));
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
