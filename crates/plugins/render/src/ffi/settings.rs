//! Live scalar settings; registration resources stay owned by Rust.

use super::*;

use crate::contract::{SnapshotBoxLook, SnapshotConfig, TilesSetting};
use crate::paint_plan::{PrefetchOptions, RenderFormat, TilesSettings};
use serde_json::json;
/// A format for encoded images. Native renders are raw pixels and don't use it.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum RenderEncodingFormat {
    /// PNG.
    Png,
    /// WebP.
    Webp,
    /// BMP.
    Bmp,
}
impl From<RenderEncodingFormat> for RenderFormat {
    fn from(format: RenderEncodingFormat) -> Self {
        match format {
            RenderEncodingFormat::Png => Self::Png,
            RenderEncodingFormat::Webp => Self::Webp,
            RenderEncodingFormat::Bmp => Self::Bmp,
        }
    }
}
impl From<RenderFormat> for RenderEncodingFormat {
    fn from(format: RenderFormat) -> Self {
        match format {
            RenderFormat::Png => Self::Png,
            RenderFormat::Webp => Self::Webp,
            RenderFormat::Bmp => Self::Bmp,
        }
    }
}
impl From<Quantize> for RenderQuantize {
    fn from(quantize: Quantize) -> Self {
        match quantize {
            Quantize::Exact => Self::Exact,
            Quantize::Ladder(widths) => Self::Ladder { widths },
        }
    }
}
impl From<RenderQuantize> for Quantize {
    fn from(quantize: RenderQuantize) -> Self {
        match quantize {
            RenderQuantize::Exact => Self::Exact,
            RenderQuantize::Ladder { widths } => Self::Ladder(widths),
        }
    }
}
/// The ring of tiles rendered ahead of time around the visible part of a page.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct RenderPrefetchOptions {
    /// Extra coverage on each side, as a fraction of the visible area. Absent means 0.5.
    #[uniffi(default = None)]
    pub margin: Option<f64>,
    /// Stretches the ring in the direction of scrolling. Absent means `true`.
    #[uniffi(default = None)]
    pub velocity_bias: Option<bool>,
}
/// How tiles render, as the settings hold it.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct RenderTilesSettings {
    /// The tile edge in device pixels. Absent means 512.
    #[uniffi(default = None)]
    pub size: Option<f64>,
    /// The tile levels. Absent means `Exact`: render the settled zoom precisely.
    #[uniffi(default = None)]
    pub quantize: Option<RenderQuantize>,
    /// The sharpest tile level, in device pixels per point. Past it, tiles stretch rather than
    /// render again. Absent means 128.
    #[uniffi(default = None)]
    pub max_scale: Option<f64>,
    /// How many device pixels neighboring tiles overlap, to hide seams. Absent means 1; 0 turns it
    /// off.
    #[uniffi(default = None)]
    pub bleed_px: Option<f64>,
    /// How much sharper the view must be than the whole-page picture before tiles take over. Absent
    /// means 1.25 whenever whole-page renders snap to fixed widths (a ladder or a server's render
    /// sizes), else 1.0.
    #[uniffi(default = None)]
    pub engage_ratio: Option<f64>,
    /// The prefetch ring. When absent, it uses the defaults.
    #[uniffi(default = None)]
    pub prefetch: Option<RenderPrefetchOptions>,
    /// How long in milliseconds a zoom in motion waits before rendering tiles at its new level.
    /// Absent means 150; 0 turns it off.
    #[uniffi(default = None)]
    pub settle_ms: Option<f64>,
}
/// Changes to how tiles render. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct RenderTilesOptions {
    /// The new tile edge in device pixels. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub size: Option<f64>,
    /// The new tile levels. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub quantize: Option<RenderQuantize>,
    /// The new sharpest tile level. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub max_scale: Option<f64>,
    /// The new overlap in device pixels. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub bleed_px: Option<f64>,
    /// The new engage ratio. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub engage_ratio: Option<f64>,
    /// Clear the optional ratio; omission preserves it.
    #[uniffi(default = false)]
    pub clear_engage_ratio: bool,
    /// The new prefetch ring. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub prefetch: Option<RenderPrefetchOptions>,
    /// The new settle time in milliseconds. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub settle_ms: Option<f64>,
}
/// Whether tiles render when zoomed in past the whole-page picture.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum RenderTilesSetting {
    /// No tiles: zoomed-in pages stretch the whole-page picture.
    Off,
    /// Tiles render, with these options.
    On { options: RenderTilesSettings },
}
/// Changes to the tile plane: disable it, or merge the named strategy fields.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum RenderTilesPatch {
    /// Turns tiles off.
    Off,
    /// Turns tiles on, changing the options named.
    On { options: RenderTilesOptions },
}
/// How the snapshot tool's box looks.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct RenderSnapshotBox {
    /// The box's fill, a CSS color. When absent, it uses the viewer's accent at 8%.
    #[uniffi(default = None)]
    pub fill: Option<String>,
    /// The box's edge, a CSS color. When absent, it uses the viewer's accent.
    #[uniffi(default = None)]
    pub stroke: Option<String>,
}
/// The snapshot settings.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RenderSnapshotSettings {
    /// A snapshot's pixels per point: 2 is 144 DPI. A picture past the pixel budget is made smaller
    /// to fit.
    pub scale: f64,
    /// How the snapshot tool's box looks.
    pub box_look: RenderSnapshotBox,
}
/// Changes to the snapshot settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct RenderSnapshotPatch {
    /// The new pixels per point. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub scale: Option<f64>,
    /// A whole value: omitted colors in a supplied box clear to the accent.
    #[uniffi(default = None)]
    pub box_look: Option<RenderSnapshotBox>,
}
/// The render settings, shared by every document.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct RenderSettings {
    /// The whole-page picture's pixel budget and render widths.
    pub full_page: RenderFullPageOptions,
    /// Whether tiles render, and how.
    pub tiles: RenderTilesSetting,
    /// Stored encoding preference. The native host returns raw pixels and does not encode this format.
    pub format: Option<RenderEncodingFormat>,
    /// Stored encoded-image quality. It does not change native raw pixels.
    pub quality: Option<f64>,
    /// How long in milliseconds a page waits for its first picture before it counts as slow: the
    /// moment to show a loading indicator. 0 counts it slow at once.
    pub slow_after_ms: f64,
    /// Whether tile scheduling is logged.
    pub debug: bool,
    /// The snapshot tool's settings.
    pub snapshot: RenderSnapshotSettings,
}
/// Changes to the render settings. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct RenderSettingsPatch {
    /// The new whole-page picture options. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub full_page: Option<RenderFullPageOptions>,
    /// Changes to the tiles. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub tiles: Option<RenderTilesPatch>,
    /// Stored encoding preference. The native host returns raw pixels and does not provide an encoder.
    #[uniffi(default = None)]
    pub format: Option<RenderEncodingFormat>,
    /// `true` clears the stored encoding format. Wins over `format`.
    #[uniffi(default = false)]
    pub clear_format: bool,
    /// The new stored encoding quality, from 0 to 1. Native renders are raw pixels and don't use
    /// it. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub quality: Option<f64>,
    /// `true` clears the stored encoding quality. Wins over `quality`.
    #[uniffi(default = false)]
    pub clear_quality: bool,
    /// The new slow threshold in milliseconds. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub slow_after_ms: Option<f64>,
    /// Whether to log tile scheduling. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub debug: Option<bool>,
    /// Changes to the snapshot settings. When absent, they stay as they are.
    #[uniffi(default = None)]
    pub snapshot: Option<RenderSnapshotPatch>,
}
impl From<RenderTilesOptions> for TilesSettings {
    fn from(options: RenderTilesOptions) -> Self {
        Self {
            size: options.size,
            quantize: options.quantize.map(Into::into),
            max_scale: options.max_scale,
            bleed_px: options.bleed_px,
            engage_ratio: options.engage_ratio,
            settle_ms: options.settle_ms,
            prefetch: options.prefetch.map(|prefetch| PrefetchOptions {
                margin: prefetch.margin,
                velocity_bias: prefetch.velocity_bias,
            }),
        }
    }
}
impl From<TilesSettings> for RenderTilesSettings {
    fn from(options: TilesSettings) -> Self {
        Self {
            size: options.size,
            quantize: options.quantize.map(Into::into),
            max_scale: options.max_scale,
            bleed_px: options.bleed_px,
            engage_ratio: options.engage_ratio,
            settle_ms: options.settle_ms,
            prefetch: options.prefetch.map(|prefetch| RenderPrefetchOptions {
                margin: prefetch.margin,
                velocity_bias: prefetch.velocity_bias,
            }),
        }
    }
}
impl RenderSettingsPatch {
    fn into_json(self) -> Value {
        let clear_engage_ratio = matches!(&self.tiles, Some(RenderTilesPatch::On { options }) if options.clear_engage_ratio);
        let config = crate::RenderConfig {
            full_page: self.full_page.map(|options| FullPageSettings {
                max_width: options.max_width,
                quantize: options.quantize.map(Into::into),
            }),
            tiles: self.tiles.map(|tiles| match tiles {
                RenderTilesPatch::Off => TilesSetting::Off,
                RenderTilesPatch::On { options } => TilesSetting::On(options.into()),
            }),
            format: if self.clear_format {
                Some(None)
            } else {
                self.format.map(|format| Some(format.into()))
            },
            quality: if self.clear_quality { Some(None) } else { self.quality.map(Some) },
            slow_after_ms: self.slow_after_ms,
            debug: self.debug,
            snapshot: self.snapshot.map(|snapshot| SnapshotConfig {
                scale: snapshot.scale,
                box_look: snapshot
                    .box_look
                    .map(|look| SnapshotBoxLook { fill: look.fill, stroke: look.stroke }),
            }),
        };
        let mut changes = json!(config);
        if clear_engage_ratio {
            changes["tiles"]["engageRatio"] = Value::Null;
        }
        changes
    }
}
fn required<T>(value: Option<T>, field: &str) -> Result<T, Error> {
    value.ok_or_else(|| {
        Error::named("InvalidState", format!("[render] missing setting {field}"))
            .with("code", "invalid-state")
    })
}
impl TryFrom<crate::RenderSettings> for RenderSettings {
    type Error = Error;
    fn try_from(settings: crate::RenderSettings) -> Result<Self, Error> {
        let full_page = required(settings.full_page, "fullPage")?;
        let snapshot = required(settings.snapshot, "snapshot")?;
        let look = required(snapshot.box_look, "snapshot.box")?;
        Ok(Self {
            full_page: RenderFullPageOptions {
                max_width: full_page.max_width,
                quantize: full_page.quantize.map(Into::into),
            },
            tiles: match required(settings.tiles, "tiles")? {
                TilesSetting::Off => RenderTilesSetting::Off,
                TilesSetting::On(options) => RenderTilesSetting::On { options: options.into() },
            },
            format: settings.format.flatten().map(Into::into),
            quality: settings.quality.flatten(),
            slow_after_ms: required(settings.slow_after_ms, "slowAfterMs")?,
            debug: required(settings.debug, "debug")?,
            snapshot: RenderSnapshotSettings {
                scale: required(snapshot.scale, "snapshot.scale")?,
                box_look: RenderSnapshotBox { fill: look.fill, stroke: look.stroke },
            },
        })
    }
}
#[uniffi::export]
impl RenderHandle {
    /// The render settings as they are now.
    pub async fn settings(&self) -> Result<RenderSettings, ViewerError> {
        self.bound.call(|bound| RenderSettings::try_from(open(bound)?.get_settings())).await
    }
    /// Changes the render settings for every document. Fields left out stay as they are.
    pub async fn update_settings(&self, patch: RenderSettingsPatch) -> Result<(), ViewerError> {
        self.bound
            .call(move |bound| {
                open(bound)?.update_settings_json(&patch.into_json());
                Ok(())
            })
            .await
    }
    /// Puts the render settings back to the values the viewer was created with.
    pub async fn reset_settings(&self) -> Result<(), ViewerError> {
        self.bound
            .call(|bound| {
                open(bound)?.reset_settings();
                Ok(())
            })
            .await
    }
}
