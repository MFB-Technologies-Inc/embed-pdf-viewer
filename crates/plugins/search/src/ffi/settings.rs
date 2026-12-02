//! Live scalar settings; registration resources stay owned by Rust.

use super::*;

pub use crate::SearchBlendMode;
/// How search hits are highlighted.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SearchHighlightSettings {
    /// The color of every hit but the active one, a CSS color.
    pub color: String,
    /// The color of the active hit, a CSS color.
    pub active_color: String,
    /// How the highlight blends with the page.
    pub blend_mode: SearchBlendMode,
}
/// How a hit arrives in view when you move to it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SearchRevealSettings {
    /// Where the hit lands. When absent, it leaves both axes still.
    pub anchor: Option<SearchRevealAnchor>,
    /// How the view moves.
    pub behavior: SearchScrollBehavior,
}
/// The search settings, shared by every document.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SearchSettings {
    /// How a hit arrives in view.
    pub reveal: SearchRevealSettings,
    /// How hits are highlighted.
    pub highlight: SearchHighlightSettings,
}
/// Changes to the highlight settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SearchHighlightPatch {
    /// The new hit color, a CSS color. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub color: Option<String>,
    /// The new active hit color, a CSS color. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub active_color: Option<String>,
    /// The new blend mode. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub blend_mode: Option<SearchBlendMode>,
}
/// Changes to the reveal settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SearchRevealPatch {
    /// The new landing place. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub anchor: Option<SearchRevealAnchor>,
    /// `true` clears the landing place, so neither axis moves. Wins over `anchor`.
    #[uniffi(default = false)]
    pub clear_anchor: bool,
    /// The new scroll behavior. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub behavior: Option<SearchScrollBehavior>,
}
/// Changes to the search settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct SearchSettingsPatch {
    /// Changes to how hits arrive. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub reveal: Option<SearchRevealPatch>,
    /// Changes to how hits are highlighted. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub highlight: Option<SearchHighlightPatch>,
}
impl From<SearchSettingsPatch> for crate::SearchConfig {
    fn from(patch: SearchSettingsPatch) -> Self {
        Self {
            reveal: patch.reveal.map(|reveal| crate::SearchRevealConfig {
                align: if reveal.clear_anchor {
                    Some(None)
                } else {
                    reveal.anchor.map(|anchor| Some(anchor.into()))
                },
                behavior: reveal.behavior.map(Into::into),
            }),
            highlight: patch.highlight.map(|highlight| crate::SearchHighlightConfig {
                color: highlight.color,
                active_color: highlight.active_color,
                blend_mode: highlight.blend_mode,
            }),
        }
    }
}
impl From<RevealAnchorValue> for SearchRevealAxis {
    fn from(axis: RevealAnchorValue) -> Self {
        match axis {
            RevealAnchorValue::Word(RevealWord::Keep) => Self::Keep,
            RevealAnchorValue::Word(RevealWord::Start) => Self::Start,
            RevealAnchorValue::Word(RevealWord::Center) => Self::Center,
            RevealAnchorValue::Word(RevealWord::End) => Self::End,
            RevealAnchorValue::Fraction(value) => Self::Fraction { value },
        }
    }
}
impl From<ScrollBehaviorKind> for SearchScrollBehavior {
    fn from(behavior: ScrollBehaviorKind) -> Self {
        match behavior {
            ScrollBehaviorKind::Smooth => Self::Smooth,
            ScrollBehaviorKind::Instant => Self::Instant,
        }
    }
}
#[uniffi::export]
impl SearchHandle {
    /// Current settings shared by this plugin registration.
    pub async fn settings(&self) -> Result<SearchSettings, ViewerError> {
        self.cap
            .call(|c| {
                let settings = open(c)?.get_settings();
                Ok(SearchSettings {
                    reveal: SearchRevealSettings {
                        anchor: settings.reveal.align.map(|align| SearchRevealAnchor {
                            x: align.x.map(Into::into),
                            y: align.y.map(Into::into),
                        }),
                        behavior: settings.reveal.behavior.into(),
                    },
                    highlight: SearchHighlightSettings {
                        color: settings.highlight.color,
                        active_color: settings.highlight.active_color,
                        blend_mode: settings.highlight.blend_mode,
                    },
                })
            })
            .await
    }
    /// Merge only the named fields, preserving registration resources.
    pub async fn update_settings(&self, patch: SearchSettingsPatch) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.update_settings(&(crate::SearchConfig::from(patch)));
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
