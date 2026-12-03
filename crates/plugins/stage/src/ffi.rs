//! The stage plugin through uniffi: the viewport lens as one handle.
//!
//! Stage-core types shared with other plugins (the camera, the zoom spec,
//! the anchor, alignment) are `epdf-ffi`'s. Stage's own types are mirrored
//! here with a `Stage` prefix: most carry an `epdf-geometry` or
//! `epdf-stage-core` field, a `usize` index, or a JSON page row, none of
//! which uniffi can carry. A value that does not fit its record (a column
//! count that is not whole, an index past `u32`, a page row without its
//! size) is an `invalid-state` error, never a guess.
//!
//! A page argument is a `PageRef`; the `_index` twins take a display index
//! (the TypeScript's `PageRef | number`). Motion runs on the kernel's host
//! clock: a host that paints gives the kernel frames, and without them every
//! navigation jumps.
//!
//! Every method hops to the kernel thread. `set_camera`, `pan_by`,
//! `scroll_by` and `zoom_around` fire without a reply; their errors go to
//! the kernel's report sink.

use std::rc::Rc;
use std::sync::Arc;

use epdf_ffi::{
    Camera, HostError, KernelBound, KernelPost, PageFrameInsets, PageInfo, PageRef, Point, Rect,
    RegistrationHandle, Size, StageAlignValue, StageAlignment, StageAlignmentValue, StageDirection,
    StageScrollMetrics, StageSizingMode, StageSpreadMode, Subscription, ViewAnchor, ViewerError,
    ZoomMode, ZoomSpec, mirror_enum, to_u32,
};
use epdf_geometry::PageRotation;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::{Error, Unsubscribe};
use epdf_plugin_interaction::{InteractionCapability, RegisterHandlerOptions};
use serde::Deserialize;
use serde_json::Value;

use crate::settings::SettingKey;
use crate::{
    ArrivalAlignValue, ArrivalAlignment, BoxQuery, ColumnsPolicy, FlowMode, Gap, GestureOptions,
    GoToDestinationOptions, GoToOptions, GridColumns, Keep, LayoutKind, Orientation,
    PageDestination, PageHit, PageTarget, PartialArrivalAlignment, PartialPageFrame,
    ResponsiveRule, RevealAlignment, RevealAnchorValue, RevealOptions, RevealWord, RevealZoom,
    RevealZoomWord, RuleWhen, ScrollBehaviorKind, ScrollHandlerOptions, StageCapability,
    StageZoomMode as CoreZoomMode, Viewpoint, VisiblePage, ZoomTarget, ZoomToOptions,
    create_scroll_handler,
};

/// A page argument by its ref.
fn page_target(page: PageRef) -> PageTarget {
    PageTarget::Ref(page.into())
}

fn invalid(what: String) -> Error {
    Error::named("InvalidState", format!("[stage] {what}")).with("code", "invalid-state")
}

/// How the view moves through the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageFlow {
    /// One continuous scroll through every page.
    Continuous,
    /// One item (a page or a spread) at a time.
    Paged,
}
mirror_enum!(StageFlow <=> FlowMode { Continuous, Paged });

/// How items are arranged.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageLayout {
    /// In a column, top to bottom.
    Vertical,
    /// In a row, in reading direction.
    Horizontal,
    /// In a grid of rows.
    Grid,
}
mirror_enum!(StageLayout <=> LayoutKind { Vertical, Horizontal, Grid });

/// How a navigation moves the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageScrollBehavior {
    /// Animated.
    Smooth,
    /// At once.
    Instant,
}
mirror_enum!(StageScrollBehavior <=> ScrollBehaviorKind { Smooth, Instant });

/// The shape of the viewport, for a responsive rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageOrientation {
    /// Taller than wide.
    Portrait,
    /// Wider than tall.
    Landscape,
}
mirror_enum!(StageOrientation <=> Orientation { Portrait, Landscape });

/// Where a reveal puts its target on one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageRevealWord {
    /// This axis doesn't move at all.
    Keep,
    /// The target's edge at the viewport's start, plus padding. On x, the start is the right edge
    /// in right-to-left.
    Start,
    /// The target centered.
    Center,
    /// The target's edge at the viewport's end, minus padding.
    End,
}
mirror_enum!(StageRevealWord <=> RevealWord { Keep, Start, Center, End });

/// A stage setting, as `StageSettingsChangedEvent` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageSettingKey {
    /// Continuous scroll, or one item at a time.
    Flow,
    /// How items are arranged.
    Layout,
    /// Whether pages sit alone or in spreads.
    Spread,
    /// Whether pages keep their true sizes or match across.
    Sizing,
    /// The column policy for the grid layout.
    Columns,
    /// Whether the camera stays on the content.
    Bounded,
    /// Room around the content, in screen points.
    Padding,
    /// Space between items, and between the halves of a spread.
    Gap,
    /// Room around each page for your own chrome, in screen points.
    PageFrame,
    /// Reading direction.
    Direction,
    /// Where content rests on an axis the camera can't travel.
    FitAlign,
    /// Where navigation lands the target page.
    ArrivalAlign,
    /// The point a zoom without a pointer holds still.
    ZoomAlign,
    /// The viewport point that holds still when the view reframes.
    AnchorAlign,
    /// The display-only rotation of every page in the view, in degrees clockwise.
    ViewRotation,
    /// The fit mode or fixed zoom level.
    Zoom,
    /// The lowest zoom the view allows (1 is 100%).
    MinZoom,
    /// The highest zoom the view allows (1 is 100%).
    MaxZoom,
    /// How navigation moves by default.
    ScrollBehavior,
    /// Whether the view's pointer input reaches the interaction plugin.
    Interaction,
    /// Whether a drag between pages pans whatever the tool.
    PanFallback,
    /// Whether a pinch or a zoom wheel zooms the view.
    ZoomGestures,
    /// Whether scrolling past a page's edge turns the page, in paged flow.
    TurnGestures,
    /// Whether a scroll the view can't take further goes to whatever is around it.
    ScrollChaining,
    /// The look of the box the zoom tool drags.
    ZoomBox,
    /// View points per PDF point: the platform's unit factor.
    ViewUnitsPerPoint,
}
mirror_enum!(StageSettingKey <=> SettingKey {
    Flow, Layout, Spread, Sizing, Columns, Bounded, Padding, Gap, PageFrame, Direction,
    FitAlign, ArrivalAlign, ZoomAlign, AnchorAlign, ViewRotation, Zoom, MinZoom, MaxZoom,
    ScrollBehavior, Interaction, PanFallback, ZoomGestures, TurnGestures, ScrollChaining, ZoomBox,
    ViewUnitsPerPoint,
});

/// Grid columns: about the square root of the item count, as many as fit,
/// or a fixed count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageGridColumns {
    /// About the square root of the item count.
    Square,
    /// As many as fit across the view.
    Auto,
    /// Exactly `count` columns.
    Count { count: u32 },
}

impl TryFrom<GridColumns> for StageGridColumns {
    type Error = Error;
    fn try_from(c: GridColumns) -> Result<Self, Error> {
        Ok(match c {
            GridColumns::Policy(ColumnsPolicy::Square) => StageGridColumns::Square,
            GridColumns::Policy(ColumnsPolicy::Auto) => StageGridColumns::Auto,
            GridColumns::Count(n) if n >= 0.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX) => {
                StageGridColumns::Count { count: n as u32 }
            }
            GridColumns::Count(n) => return Err(invalid(format!("a column count of {n}"))),
        })
    }
}

impl From<StageGridColumns> for GridColumns {
    fn from(c: StageGridColumns) -> Self {
        match c {
            StageGridColumns::Square => GridColumns::Policy(ColumnsPolicy::Square),
            StageGridColumns::Auto => GridColumns::Policy(ColumnsPolicy::Auto),
            StageGridColumns::Count { count } => GridColumns::Count(f64::from(count)),
        }
    }
}

/// Space between items: world units (scale with zoom) or screen points.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StageGap {
    /// World units, which scale with zoom.
    World { units: f64 },
    /// Screen points, which stay the same at every zoom.
    Px { px: f64 },
}

impl From<Gap> for StageGap {
    fn from(g: Gap) -> Self {
        match g {
            Gap::World(units) => StageGap::World { units },
            Gap::Px { px } => StageGap::Px { px },
        }
    }
}

impl From<StageGap> for Gap {
    fn from(g: StageGap) -> Self {
        match g {
            StageGap::World { units } => Gap::World(units),
            StageGap::Px { px } => Gap::Px { px },
        }
    }
}

/// One axis of the arrival policy: an alignment, or keep this axis still.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StageArrivalAlignValue {
    /// Leave this axis where it is.
    Keep,
    /// Align this axis to `value`.
    Align { value: StageAlignValue },
}

impl From<ArrivalAlignValue> for StageArrivalAlignValue {
    fn from(v: ArrivalAlignValue) -> Self {
        match v {
            ArrivalAlignValue::Keep(Keep::Keep) => StageArrivalAlignValue::Keep,
            ArrivalAlignValue::Align(value) => {
                StageArrivalAlignValue::Align { value: value.into() }
            }
        }
    }
}

impl From<StageArrivalAlignValue> for ArrivalAlignValue {
    fn from(v: StageArrivalAlignValue) -> Self {
        match v {
            StageArrivalAlignValue::Keep => ArrivalAlignValue::KEEP,
            StageArrivalAlignValue::Align { value } => ArrivalAlignValue::Align(value.into()),
        }
    }
}

/// Where navigation lands the target page, per axis: the same at every zoom.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageArrivalAlignment {
    /// The horizontal landing.
    pub x: StageArrivalAlignValue,
    /// The vertical landing.
    pub y: StageArrivalAlignValue,
}

impl From<ArrivalAlignment> for StageArrivalAlignment {
    fn from(a: ArrivalAlignment) -> Self {
        StageArrivalAlignment { x: a.x.into(), y: a.y.into() }
    }
}

impl From<StageArrivalAlignment> for ArrivalAlignment {
    fn from(a: StageArrivalAlignment) -> Self {
        ArrivalAlignment { x: a.x.into(), y: a.y.into() }
    }
}

/// An arrival alignment for one navigation. An absent axis uses the `arrivalAlign` setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct StagePartialArrivalAlignment {
    /// The horizontal landing. When absent, it uses the setting.
    #[uniffi(default = None)]
    pub x: Option<StageArrivalAlignValue>,
    /// The vertical landing. When absent, it uses the setting.
    #[uniffi(default = None)]
    pub y: Option<StageArrivalAlignValue>,
}

impl From<StagePartialArrivalAlignment> for PartialArrivalAlignment {
    fn from(a: StagePartialArrivalAlignment) -> Self {
        PartialArrivalAlignment { x: a.x.map(Into::into), y: a.y.map(Into::into) }
    }
}

/// The colors of the zoom tool's box; a color left `None` follows the
/// viewer's accent.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageZoomBoxLook {
    /// The box's fill color, as a CSS color. When absent, it follows the accent.
    #[uniffi(default = None)]
    pub fill: Option<String>,
    /// The box's outline color, as a CSS color. When absent, it follows the accent.
    #[uniffi(default = None)]
    pub stroke: Option<String>,
}

/// Every stage setting. `view_rotation` is degrees clockwise.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StageSettings {
    /// Continuous scroll, or one item at a time.
    pub flow: StageFlow,
    /// How items are arranged.
    pub layout: StageLayout,
    /// Whether pages sit alone or in spreads.
    pub spread: StageSpreadMode,
    /// Pages at their true sizes, or matched across so they sit flush.
    pub sizing: StageSizingMode,
    /// The column policy, for the grid layout only.
    pub columns: StageGridColumns,
    /// `true` keeps the camera on the content; `false` lets it pan freely.
    pub bounded: bool,
    /// Room around the content, in screen points. Fit modes inset by it, and arrivals leave it as a
    /// gutter.
    pub padding: f64,
    /// Space between items, and between the halves of a spread.
    pub gap: StageGap,
    /// Room around each page for your own chrome, in screen points per side. The page content is
    /// inset by it.
    pub page_frame: PageFrameInsets,
    /// Reading direction. Right-to-left advances horizontal items leftward and binds spreads on the
    /// right.
    pub direction: StageDirection,
    /// Where content rests on an axis the camera can't travel.
    pub fit_align: StageAlignment,
    /// Where navigation lands the target page.
    pub arrival_align: StageArrivalAlignment,
    /// The point a zoom without a pointer holds still, such as a zoom button or a fit-mode switch.
    pub zoom_align: StageAlignmentValue,
    /// The viewport point that holds still when the view reframes, such as on a resize or a page
    /// rotation.
    pub anchor_align: StageAlignmentValue,
    /// A display-only quarter-turn applied to every page in this view, on top of each page's own
    /// rotation. Never written to the document.
    pub view_rotation: f64,
    /// A fit mode or a fixed zoom level.
    pub zoom: ZoomSpec,
    /// The zoom range this view allows (1 is 100%).
    pub min_zoom: f64,
    /// The highest zoom this view allows (1 is 100%).
    pub max_zoom: f64,
    /// How `goToPage`, `nextPage` and `previousPage` move by default.
    pub scroll_behavior: StageScrollBehavior,
    /// Whether this view's pointer input reaches the interaction hub.
    pub interaction: bool,
    /// With `interaction`: a drag between pages pans whatever the tool.
    pub pan_fallback: bool,
    /// Whether a pinch or a zoom wheel zooms this view.
    pub zoom_gestures: bool,
    /// With `flow` paged: scrolling or swiping past a page's edge turns the page. Off, only calls
    /// and navigation turn pages.
    pub turn_gestures: bool,
    /// Whether a wheel that begins where the view can't scroll further is
    /// left to the page around the viewer.
    pub scroll_chaining: bool,
    /// The look of the box the `zoom` tool drags.
    pub zoom_box: StageZoomBoxLook,
    /// View points per PDF point: the platform's unit factor, so 100% is physically accurate.
    pub view_units_per_point: f64,
}

impl TryFrom<crate::StageSettings> for StageSettings {
    type Error = Error;
    fn try_from(s: crate::StageSettings) -> Result<Self, Error> {
        Ok(StageSettings {
            flow: s.flow.into(),
            layout: s.layout.into(),
            spread: s.spread.into(),
            sizing: s.sizing.into(),
            columns: s.columns.try_into()?,
            bounded: s.bounded,
            padding: s.padding,
            gap: s.gap.into(),
            page_frame: s.page_frame.into(),
            direction: s.direction.into(),
            fit_align: s.fit_align.into(),
            arrival_align: s.arrival_align.into(),
            zoom_align: s.zoom_align.into(),
            anchor_align: s.anchor_align.into(),
            view_rotation: s.view_rotation.0,
            zoom: s.zoom.into(),
            min_zoom: s.min_zoom,
            max_zoom: s.max_zoom,
            scroll_behavior: s.scroll_behavior.into(),
            interaction: s.interaction,
            pan_fallback: s.pan_fallback,
            zoom_gestures: s.zoom_gestures,
            turn_gestures: s.turn_gestures,
            scroll_chaining: s.scroll_chaining,
            zoom_box: StageZoomBoxLook { fill: s.zoom_box.fill, stroke: s.zoom_box.stroke },
            view_units_per_point: s.view_units_per_point,
        })
    }
}

impl TryFrom<StageSettings> for crate::StageSettings {
    type Error = Error;
    fn try_from(s: StageSettings) -> Result<Self, Error> {
        Ok(crate::StageSettings {
            flow: s.flow.into(),
            layout: s.layout.into(),
            spread: s.spread.into(),
            sizing: s.sizing.into(),
            columns: s.columns.into(),
            bounded: s.bounded,
            padding: s.padding,
            gap: s.gap.into(),
            page_frame: s.page_frame.into(),
            direction: s.direction.into(),
            fit_align: s.fit_align.into(),
            arrival_align: s.arrival_align.into(),
            zoom_align: s.zoom_align.into(),
            anchor_align: s.anchor_align.into(),
            view_rotation: PageRotation(s.view_rotation),
            zoom: s.zoom.into(),
            min_zoom: s.min_zoom,
            max_zoom: s.max_zoom,
            scroll_behavior: s.scroll_behavior.into(),
            interaction: s.interaction,
            pan_fallback: s.pan_fallback,
            zoom_gestures: s.zoom_gestures,
            turn_gestures: s.turn_gestures,
            scroll_chaining: s.scroll_chaining,
            zoom_box: crate::ZoomBoxLook { fill: s.zoom_box.fill, stroke: s.zoom_box.stroke },
            view_units_per_point: s.view_units_per_point,
        })
    }
}

/// Some settings: `None` leaves a key alone.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageSettingsPatch {
    /// Continuous scroll, or one item at a time. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub flow: Option<StageFlow>,
    /// How items are arranged. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub layout: Option<StageLayout>,
    /// Whether pages sit alone or in spreads. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub spread: Option<StageSpreadMode>,
    /// Pages at their true sizes, or matched across. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub sizing: Option<StageSizingMode>,
    /// The column policy, for the grid layout only. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub columns: Option<StageGridColumns>,
    /// `true` keeps the camera on the content. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub bounded: Option<bool>,
    /// Room around the content on every side, in screen points. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub padding: Option<f64>,
    /// Space between items. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub gap: Option<StageGap>,
    /// Room around each page for your own chrome, in screen points. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub page_frame: Option<PageFrameInsets>,
    /// Reading direction. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub direction: Option<StageDirection>,
    /// Where content rests on an axis the camera can't travel. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub fit_align: Option<StageAlignment>,
    /// Where navigation lands the target page. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub arrival_align: Option<StageArrivalAlignment>,
    /// The point a zoom without a pointer holds still. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub zoom_align: Option<StageAlignmentValue>,
    /// The viewport point that holds still when the view reframes. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub anchor_align: Option<StageAlignmentValue>,
    /// The view rotation, in degrees clockwise: 0, 90, 180 or 270. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub view_rotation: Option<f64>,
    /// A fit mode or a fixed zoom level. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub zoom: Option<ZoomSpec>,
    /// The lowest zoom this view allows (1 is 100%). When absent, it stays as it is.
    #[uniffi(default = None)]
    pub min_zoom: Option<f64>,
    /// The highest zoom this view allows (1 is 100%). When absent, it stays as it is.
    #[uniffi(default = None)]
    pub max_zoom: Option<f64>,
    /// How navigation moves by default. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub scroll_behavior: Option<StageScrollBehavior>,
    /// Whether this view's pointer input reaches the interaction plugin. When absent, it stays as
    /// it is.
    #[uniffi(default = None)]
    pub interaction: Option<bool>,
    /// With `interaction`: a drag between pages pans whatever the tool. When absent, it stays as it
    /// is.
    #[uniffi(default = None)]
    pub pan_fallback: Option<bool>,
    /// Whether a pinch or a zoom wheel zooms this view. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub zoom_gestures: Option<bool>,
    /// With `flow` paged: whether scrolling past a page's edge turns the page. When absent, it
    /// stays as it is.
    #[uniffi(default = None)]
    pub turn_gestures: Option<bool>,
    /// Whether a scroll that starts where the view can't scroll further goes to the view around it.
    /// When absent, it stays as it is.
    #[uniffi(default = None)]
    pub scroll_chaining: Option<bool>,
    /// The colors it names; the ones left `None` follow the accent.
    #[uniffi(default = None)]
    pub zoom_box: Option<StageZoomBoxLook>,
    /// View points per PDF point: the platform's unit factor. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub view_units_per_point: Option<f64>,
}

impl TryFrom<StageSettingsPatch> for crate::StageSettingsPatch {
    type Error = Error;
    fn try_from(p: StageSettingsPatch) -> Result<Self, Error> {
        Ok(crate::StageSettingsPatch {
            flow: p.flow.map(Into::into),
            layout: p.layout.map(Into::into),
            spread: p.spread.map(Into::into),
            sizing: p.sizing.map(Into::into),
            columns: p.columns.map(Into::into),
            bounded: p.bounded,
            padding: p.padding,
            gap: p.gap.map(Into::into),
            page_frame: p
                .page_frame
                .map(|frame| PartialPageFrame::from(epdf_geometry::PageFrame::from(frame))),
            direction: p.direction.map(Into::into),
            fit_align: p.fit_align.map(Into::into),
            arrival_align: p.arrival_align.map(Into::into),
            zoom_align: p.zoom_align.map(Into::into),
            anchor_align: p.anchor_align.map(Into::into),
            view_rotation: p.view_rotation.map(PageRotation),
            zoom: p.zoom.map(Into::into),
            min_zoom: p.min_zoom,
            max_zoom: p.max_zoom,
            scroll_behavior: p.scroll_behavior.map(Into::into),
            interaction: p.interaction,
            pan_fallback: p.pan_fallback,
            zoom_gestures: p.zoom_gestures,
            turn_gestures: p.turn_gestures,
            scroll_chaining: p.scroll_chaining,
            zoom_box: p
                .zoom_box
                .map(|look| crate::PartialZoomBoxLook { fill: look.fill, stroke: look.stroke }),
            view_units_per_point: p.view_units_per_point,
        })
    }
}

/// A container query: bounds inclusive, every field optional, all AND-ed.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageBoxQuery {
    /// The viewport is at least this wide, in points. When absent, it doesn't test the width.
    #[uniffi(default = None)]
    pub min_width: Option<f64>,
    /// The viewport is at most this wide, in points. When absent, it doesn't test the width.
    #[uniffi(default = None)]
    pub max_width: Option<f64>,
    /// The viewport is at least this tall, in points. When absent, it doesn't test the height.
    #[uniffi(default = None)]
    pub min_height: Option<f64>,
    /// The viewport is at most this tall, in points. When absent, it doesn't test the height.
    #[uniffi(default = None)]
    pub max_height: Option<f64>,
    /// The viewport has this shape. When absent, it doesn't test it.
    #[uniffi(default = None)]
    pub orientation: Option<StageOrientation>,
}

impl From<StageBoxQuery> for BoxQuery {
    fn from(q: StageBoxQuery) -> Self {
        BoxQuery {
            min_width: q.min_width,
            max_width: q.max_width,
            min_height: q.min_height,
            max_height: q.max_height,
            orientation: q.orientation.map(Into::into),
        }
    }
}

/// When the viewport matches `when`, assert `settings`. Later rules win
/// per key. A rule without settings is a named query (`matches_rule`).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StageResponsiveRule {
    /// The rule's name, for `matchesRule` and `activeRules`. Absent for an unnamed rule.
    #[uniffi(default = None)]
    pub name: Option<String>,
    /// When the rule applies.
    pub when: StageBoxQuery,
    /// The settings it asserts while it applies. Without them, the rule is a named query only.
    #[uniffi(default = None)]
    pub settings: Option<StageSettingsPatch>,
}

impl TryFrom<StageResponsiveRule> for ResponsiveRule {
    type Error = Error;
    fn try_from(r: StageResponsiveRule) -> Result<Self, Error> {
        Ok(ResponsiveRule {
            name: r.name,
            when: RuleWhen::Query(r.when.into()),
            settings: r.settings.map(crate::StageSettingsPatch::try_from).transpose()?,
        })
    }
}

/// A page's content, view and device sizes and scales, in points.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StagePageTransform {
    /// The page's total display rotation in degrees clockwise: its own rotation plus the view
    /// rotation.
    pub rotation: f64,
    /// The page's footprint width on screen, in view points, after rotation.
    pub view_width: f64,
    /// The page's footprint height on screen, in view points, after rotation.
    pub view_height: f64,
    /// The un-rotated content width, in view points.
    pub content_width: f64,
    /// The un-rotated content height, in view points.
    pub content_height: f64,
    /// The width to render the un-rotated page at, in whole device pixels.
    pub device_width: f64,
    /// The height the render comes out at, in device pixels.
    pub device_height: f64,
    /// Device pixels per PDF point: the scale to render this page at.
    pub render_scale: f64,
    /// View points per PDF point.
    pub view_scale: f64,
    /// View points per PDF point at 100% zoom: what 100% means for this page.
    pub base_scale: f64,
    /// The page's zoom relative to its 100% baseline: `view_scale / base_scale`.
    pub zoom: f64,
}

impl From<&epdf_geometry::PageTransform> for StagePageTransform {
    fn from(t: &epdf_geometry::PageTransform) -> Self {
        StagePageTransform {
            rotation: t.rotation.0,
            view_width: t.view_width,
            view_height: t.view_height,
            content_width: t.content_width,
            content_height: t.content_height,
            device_width: t.device_width,
            device_height: t.device_height,
            render_scale: t.render_scale,
            view_scale: t.view_scale,
            base_scale: t.base_scale,
            zoom: t.zoom,
        }
    }
}

/// A laid-out page: where it sits on screen and how it is scaled.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StageVisiblePage {
    /// The page.
    pub page: PageRef,
    /// The page's display index, from 0.
    pub page_index: u32,
    /// World-space layout box.
    pub x: f64,
    /// The top of the layout box, in world space.
    pub y: f64,
    /// The layout box's width, in world units.
    pub width: f64,
    /// The layout box's height, in world units.
    pub height: f64,
    /// The page's total display rotation, in degrees clockwise.
    pub rotation: f64,
    /// World units per PDF point.
    pub content_scale: f64,
    /// Device-snapped screen origin, in viewport points.
    pub screen_x: f64,
    /// The top of the screen origin, in viewport points.
    pub screen_y: f64,
    /// How the page converts between PDF points, view points and device pixels.
    pub transform: StagePageTransform,
    /// The on-screen region in un-rotated page points.
    pub visible_rect: Rect,
}

impl TryFrom<&VisiblePage> for StageVisiblePage {
    type Error = Error;
    fn try_from(v: &VisiblePage) -> Result<Self, Error> {
        Ok(StageVisiblePage {
            page: v.page_ref.into(),
            page_index: to_u32(v.page.page_index, "a visible page's index")?,
            x: v.page.x,
            y: v.page.y,
            width: v.page.width,
            height: v.page.height,
            rotation: v.page.rotation.0,
            content_scale: v.page.content_scale,
            screen_x: v.screen_x,
            screen_y: v.screen_y,
            transform: (&v.transform).into(),
            visible_rect: v.visible_rect.into(),
        })
    }
}

/// What the view is looking at and how zoomed, relative to a page. Save it with `viewpoint`,
/// restore it with `goToPage` and `StageGoToOptions.viewpoint`.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageViewpoint {
    /// The page-relative point the view holds.
    pub anchor: ViewAnchor,
    /// The zoom intent.
    pub zoom: ZoomSpec,
}

impl TryFrom<Viewpoint> for StageViewpoint {
    type Error = Error;
    fn try_from(v: Viewpoint) -> Result<Self, Error> {
        Ok(StageViewpoint { anchor: v.anchor.try_into()?, zoom: v.zoom.into() })
    }
}

impl From<StageViewpoint> for Viewpoint {
    fn from(v: StageViewpoint) -> Self {
        Viewpoint { anchor: v.anchor.into(), zoom: v.zoom.into() }
    }
}

/// Durable view state: settings plus where you are. Save it, then
/// `apply_view_state` or an initial-view provider restores it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StageViewState {
    /// Every stage setting.
    pub settings: StageSettings,
    /// `None` restores page 0.
    pub cursor: Option<u32>,
    /// Where on the page the view is.
    pub anchor: ViewAnchor,
}

impl TryFrom<StageViewState> for crate::StageViewState {
    type Error = Error;
    fn try_from(v: StageViewState) -> Result<Self, Error> {
        Ok(crate::StageViewState {
            settings: v.settings.try_into()?,
            page_index: v.cursor.map(|c| c as usize),
            anchor: v.anchor.into(),
        })
    }
}

impl TryFrom<crate::StageViewState> for StageViewState {
    type Error = Error;
    fn try_from(v: crate::StageViewState) -> Result<Self, Error> {
        Ok(StageViewState {
            settings: v.settings.try_into()?,
            cursor: v.page_index.map(|c| to_u32(c, "a view state's cursor")).transpose()?,
            anchor: v.anchor.try_into()?,
        })
    }
}

/// Absolute offsets into the scroll range; an omitted axis stays.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageScrollToOptions {
    /// The horizontal offset, in viewport points. When absent, it doesn't move this axis.
    #[uniffi(default = None)]
    pub left: Option<f64>,
    /// The vertical offset, in viewport points. When absent, it doesn't move this axis.
    #[uniffi(default = None)]
    pub top: Option<f64>,
    /// How to move. Absent means instant, not the `scrollBehavior` setting.
    #[uniffi(default = None)]
    pub behavior: Option<StageScrollBehavior>,
}

impl From<StageScrollToOptions> for crate::StageScrollToOptions {
    fn from(o: StageScrollToOptions) -> Self {
        crate::StageScrollToOptions {
            left: o.left,
            top: o.top,
            behavior: o.behavior.map(Into::into),
        }
    }
}

/// Options for a navigation.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageGoToOptions {
    /// How to move. When absent, it uses the `scrollBehavior` setting.
    #[uniffi(default = None)]
    pub behavior: Option<StageScrollBehavior>,
    /// Restore this viewpoint instead of a fresh placement.
    #[uniffi(default = None)]
    pub viewpoint: Option<StageViewpoint>,
    /// Where to land, for this navigation only. When absent, it uses the `arrivalAlign` setting.
    #[uniffi(default = None)]
    pub arrival_align: Option<StagePartialArrivalAlignment>,
}

impl From<StageGoToOptions> for GoToOptions {
    fn from(o: StageGoToOptions) -> Self {
        GoToOptions {
            behavior: o.behavior.map(Into::into),
            viewpoint: o.viewpoint.map(Into::into),
            arrival_align: o.arrival_align.map(Into::into),
        }
    }
}

/// Where a reveal puts its target on one axis.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StageRevealAnchorValue {
    /// A named position.
    Word { word: StageRevealWord },
    /// The target's center at this fraction of the viewport, from 0 to 1. 0.35 on y puts it about
    /// a third of the way down.
    Fraction { value: f64 },
}

impl From<RevealAnchorValue> for StageRevealAnchorValue {
    fn from(v: RevealAnchorValue) -> Self {
        match v {
            RevealAnchorValue::Word(word) => StageRevealAnchorValue::Word { word: word.into() },
            RevealAnchorValue::Fraction(value) => StageRevealAnchorValue::Fraction { value },
        }
    }
}

impl From<StageRevealAnchorValue> for RevealAnchorValue {
    fn from(v: StageRevealAnchorValue) -> Self {
        match v {
            StageRevealAnchorValue::Word { word } => RevealAnchorValue::Word(word.into()),
            StageRevealAnchorValue::Fraction { value } => RevealAnchorValue::Fraction(value),
        }
    }
}

/// Where a reveal puts its target, per axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageRevealAnchor {
    /// The horizontal position. When absent, it moves only as far as needed.
    #[uniffi(default = None)]
    pub x: Option<StageRevealAnchorValue>,
    /// The vertical position. When absent, it moves only as far as needed.
    #[uniffi(default = None)]
    pub y: Option<StageRevealAnchorValue>,
}

impl From<RevealAlignment> for StageRevealAnchor {
    fn from(a: RevealAlignment) -> Self {
        StageRevealAnchor { x: a.x.map(Into::into), y: a.y.map(Into::into) }
    }
}

impl From<StageRevealAnchor> for RevealAlignment {
    fn from(a: StageRevealAnchor) -> Self {
        RevealAlignment { x: a.x.map(Into::into), y: a.y.map(Into::into) }
    }
}

/// The zoom a reveal lands at.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StageRevealZoom {
    /// Keep the current zoom.
    Keep,
    /// Fit the target in the view.
    Fit,
    /// Fit the target's width.
    FitWidth,
    /// Fit the target's height.
    FitHeight,
    /// This zoom level (1 is 100%).
    Level { level: f64 },
}

impl From<RevealZoom> for StageRevealZoom {
    fn from(z: RevealZoom) -> Self {
        match z {
            RevealZoom::Word(RevealZoomWord::Keep) => StageRevealZoom::Keep,
            RevealZoom::Word(RevealZoomWord::Fit) => StageRevealZoom::Fit,
            RevealZoom::Word(RevealZoomWord::FitWidth) => StageRevealZoom::FitWidth,
            RevealZoom::Word(RevealZoomWord::FitHeight) => StageRevealZoom::FitHeight,
            RevealZoom::Level { level } => StageRevealZoom::Level { level },
        }
    }
}

impl From<StageRevealZoom> for RevealZoom {
    fn from(z: StageRevealZoom) -> Self {
        match z {
            StageRevealZoom::Keep => RevealZoom::Word(RevealZoomWord::Keep),
            StageRevealZoom::Fit => RevealZoom::Word(RevealZoomWord::Fit),
            StageRevealZoom::FitWidth => RevealZoom::Word(RevealZoomWord::FitWidth),
            StageRevealZoom::FitHeight => RevealZoom::Word(RevealZoomWord::FitHeight),
            StageRevealZoom::Level { level } => RevealZoom::Level { level },
        }
    }
}

/// A reveal. With none of `rect`, `zoom` and `anchor` set it is the
/// minimal movement that brings the page into view.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageRevealOptions {
    /// How to move. When absent, it uses the `scrollBehavior` setting.
    #[uniffi(default = None)]
    pub behavior: Option<StageScrollBehavior>,
    /// Page space; `None` is the whole page.
    #[uniffi(default = None)]
    pub rect: Option<Rect>,
    /// The zoom to land at. When absent, it keeps the zoom.
    #[uniffi(default = None)]
    pub zoom: Option<StageRevealZoom>,
    /// Where to put the target. When absent, it moves only as far as needed.
    #[uniffi(default = None)]
    pub anchor: Option<StageRevealAnchor>,
}

impl From<RevealOptions> for StageRevealOptions {
    fn from(o: RevealOptions) -> Self {
        StageRevealOptions {
            behavior: o.behavior.map(Into::into),
            rect: o.rect.map(Into::into),
            zoom: o.zoom.map(Into::into),
            anchor: o.align.map(Into::into),
        }
    }
}

impl From<StageRevealOptions> for RevealOptions {
    fn from(o: StageRevealOptions) -> Self {
        RevealOptions {
            behavior: o.behavior.map(Into::into),
            rect: o.rect.map(Into::into),
            zoom: o.zoom.map(Into::into),
            align: o.anchor.map(Into::into),
        }
    }
}

/// The page under a viewport point and its page-space point.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StagePageHit {
    /// The page under the point.
    pub page: PageRef,
    /// The point on the page, in page space.
    pub point: Point,
    /// View points per PDF point on that page.
    pub scale: f64,
    /// The page's total display rotation, in degrees clockwise.
    pub rotation: f64,
    /// The page's zoom relative to its 100% baseline.
    pub zoom: f64,
}

impl From<PageHit> for StagePageHit {
    fn from(h: PageHit) -> Self {
        StagePageHit {
            page: h.page_ref.into(),
            point: h.point.into(),
            scale: h.scale,
            rotation: h.rotation.0,
            zoom: h.zoom,
        }
    }
}

/// The active zoom intent's mode. `Custom` covers a level or a page size in viewport points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageZoomMode {
    /// A fit mode.
    Mode { mode: ZoomMode },
    /// A fixed level or a page width or height in viewport points.
    Custom,
}

impl From<CoreZoomMode> for StageZoomMode {
    fn from(m: CoreZoomMode) -> Self {
        match m {
            CoreZoomMode::Mode(mode) => StageZoomMode::Mode { mode: mode.into() },
            CoreZoomMode::Custom => StageZoomMode::Custom,
        }
    }
}

/// What `zoomTo` zooms to.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StageZoomTarget {
    /// A fixed level (1 is 100%).
    Level { level: f64 },
    /// A zoom intent: a fit mode or a level.
    Spec { spec: ZoomSpec },
}

impl From<StageZoomTarget> for ZoomTarget {
    fn from(t: StageZoomTarget) -> Self {
        match t {
            StageZoomTarget::Level { level } => ZoomTarget::Level(level),
            StageZoomTarget::Spec { spec } => ZoomTarget::Spec(spec.into()),
        }
    }
}

// One row of the page registry crosses as `epdf_ffi::PageInfo` (umbrella
// Task 0d), the record `ViewerHost::pages` already returns, so Swift has one
// page type.

#[derive(Deserialize)]
struct Row {
    index: u32,
    #[serde(rename = "ref")]
    page: RowRef,
    size: RowSize,
    rotation: f64,
}

#[derive(Deserialize)]
struct RowRef {
    #[serde(rename = "objectNumber")]
    page_object_number: u32,
}

#[derive(Deserialize)]
struct RowSize {
    width: f64,
    height: f64,
}

fn page_info(row: &Value) -> Result<PageInfo, Error> {
    let decoded: Row = serde_json::from_value(row.clone())
        .map_err(|e| invalid(format!("a page row that does not decode ({e}): {row}")))?;
    let rotation = decoded.rotation;
    if !(rotation.fract() == 0.0 && (0.0..360.0).contains(&rotation)) {
        return Err(invalid(format!("a page row whose rotation is not 0, 90, 180 or 270: {row}")));
    }
    Ok(PageInfo {
        page: PageRef { page_object_number: decoded.page.page_object_number },
        index: decoded.index,
        width: decoded.size.width,
        height: decoded.size.height,
        rotation: rotation as u32,
    })
}

/// `stagePlugin({ config })`'s options, as `ViewerConfig` carries them.
/// Tweens and flings run on the kernel's host clock; a host clock without
/// frames makes every navigation jump.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct StageConfig {
    /// The settings to start with, over the defaults. When absent, it keeps the defaults.
    #[uniffi(default = None)]
    pub settings: Option<StageSettingsPatch>,
    /// `None` keeps the stage's default rules; an empty list opts out.
    #[uniffi(default = None)]
    pub responsive: Option<Vec<StageResponsiveRule>>,
}

impl StageConfig {
    /// On the kernel thread: a rule is an `Rc`.
    pub fn into_config(self) -> Result<crate::StageConfig, Error> {
        Ok(crate::StageConfig {
            settings: self
                .settings
                .map(crate::StageSettingsPatch::try_from)
                .transpose()?
                .unwrap_or_default(),
            responsive: self
                .responsive
                .map(|rules| rules.into_iter().map(ResponsiveRule::try_from).collect())
                .transpose()?,
        })
    }
}

/// A destination in page space (`PageDestination`): the page it goes to
/// and where on it, from the page's top-left, y down. `None` keeps the
/// viewer's current value; an `xyz` zoom of 0 means the same.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StagePageDestination {
    /// Put page point (`x`, `y`) at the view's top-left, at `zoom` (1 is 100%).
    Xyz { page: PageRef, x: Option<f64>, y: Option<f64>, zoom: Option<f64> },
    /// Fit the whole page in the view.
    Fit { page: PageRef },
    /// Fit the page's width, with `y` at the top of the view.
    FitH { page: PageRef, y: Option<f64> },
    /// Fit the page's height, with `x` at the left of the view.
    FitV { page: PageRef, x: Option<f64> },
    /// Fit the rectangle `x`, `y`, `width`, `height` in the view.
    FitR { page: PageRef, x: f64, y: f64, width: f64, height: f64 },
    /// Fit the page's content box in the view.
    FitB { page: PageRef },
    /// Fit the content box's width, with `y` at the top of the view.
    FitBh { page: PageRef, y: Option<f64> },
    /// Fit the content box's height, with `x` at the left of the view.
    FitBv { page: PageRef, x: Option<f64> },
}

impl From<StagePageDestination> for PageDestination {
    fn from(d: StagePageDestination) -> Self {
        use StagePageDestination as D;
        match d {
            D::Xyz { page, x, y, zoom } => PageDestination::Xyz { page: page.into(), x, y, zoom },
            D::Fit { page } => PageDestination::Fit { page: page.into() },
            D::FitH { page, y } => PageDestination::FitH { page: page.into(), y },
            D::FitV { page, x } => PageDestination::FitV { page: page.into(), x },
            D::FitR { page, x, y, width, height } => {
                PageDestination::FitR { page: page.into(), x, y, width, height }
            }
            D::FitB { page } => PageDestination::FitB { page: page.into() },
            D::FitBh { page, y } => PageDestination::FitBh { page: page.into(), y },
            D::FitBv { page, x } => PageDestination::FitBv { page: page.into(), x },
        }
    }
}

impl From<PageDestination> for StagePageDestination {
    fn from(d: PageDestination) -> Self {
        use StagePageDestination as D;
        match d {
            PageDestination::Xyz { page, x, y, zoom } => D::Xyz { page: page.into(), x, y, zoom },
            PageDestination::Fit { page } => D::Fit { page: page.into() },
            PageDestination::FitH { page, y } => D::FitH { page: page.into(), y },
            PageDestination::FitV { page, x } => D::FitV { page: page.into(), x },
            PageDestination::FitR { page, x, y, width, height } => {
                D::FitR { page: page.into(), x, y, width, height }
            }
            PageDestination::FitB { page } => D::FitB { page: page.into() },
            PageDestination::FitBh { page, y } => D::FitBh { page: page.into(), y },
            PageDestination::FitBv { page, x } => D::FitBv { page: page.into(), x },
        }
    }
}

/// Supplies the first view of a document (a saved position, say). Called
/// on the kernel thread when the stage first places, highest priority
/// first; `None` passes to the next provider.
#[uniffi::export(with_foreign)]
pub trait StageInitialViewProvider: Send + Sync {
    /// The view to start at. Return nothing to pass to the next provider.
    fn initial_view(&self) -> Result<Option<StageViewState>, HostError>;
}

fn open(cap: &StageCapability) -> Result<&StageCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(plugin_error(
            code::INSTANCE_CLOSED,
            "stage",
            "the document this capability belongs to is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}

struct Bound {
    cap: StageCapability,
    /// The document's pointer hub, when the interaction plugin is installed.
    hub: Option<InteractionCapability>,
    report: Rc<dyn Fn(&Error)>,
}

impl Bound {
    /// For a fire method: run `f` if the document is open, report its error.
    fn fire(&self, f: impl FnOnce(&StageCapability) -> Result<(), Error>) {
        if let Ok(cap) = open(&self.cap)
            && let Err(error) = f(cap)
        {
            (self.report)(&error);
        }
    }
}

/// One view of an open document: its camera, layout, zoom and navigation. A document can have
/// several (the main view, a thumbnail strip), each with its own settings. Calls fail with
/// `instance-closed` once the document is closed.
#[derive(uniffi::Object)]
pub struct StageHandle {
    bound: KernelBound<Bound>,
    post: KernelPost,
}

impl StageHandle {
    /// On the kernel thread. `report` receives a fire method's errors.
    pub fn new(cap: StageCapability, post: KernelPost, report: Rc<dyn Fn(&Error)>) -> Arc<Self> {
        Self::with_hub(cap, None, post, report)
    }

    /// `new`, with the document's pointer hub for
    /// [`StageHandle::register_scroll_handler`].
    pub fn with_hub(
        cap: StageCapability,
        hub: Option<InteractionCapability>,
        post: KernelPost,
        report: Rc<dyn Fn(&Error)>,
    ) -> Arc<Self> {
        Arc::new(StageHandle {
            bound: KernelBound::new(Bound { cap, hub, report }, post.clone()),
            post,
        })
    }

    async fn read<T: Send + 'static>(
        &self,
        f: impl FnOnce(&StageCapability) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, ViewerError> {
        self.bound.call(move |b| f(open(&b.cap)?)).await
    }
}

#[uniffi::export]
impl StageHandle {
    // ── read ──

    /// The camera: its origin in world units and its zoom.
    pub async fn camera(&self) -> Result<Camera, ViewerError> {
        self.read(|c| Ok(c.get_camera().into())).await
    }

    /// The viewport size you last reported.
    pub async fn viewport_size(&self) -> Result<Size, ViewerError> {
        self.read(|c| Ok(c.get_viewport_size().into())).await
    }

    /// The camera as a scroll view, in viewport points.
    pub async fn scroll_metrics(&self) -> Result<StageScrollMetrics, ViewerError> {
        self.read(|c| Ok(c.get_scroll_metrics().into())).await
    }

    /// The pages on screen.
    pub async fn visible_pages(&self) -> Result<Vec<StageVisiblePage>, ViewerError> {
        self.read(|c| c.list_visible_pages().iter().map(StageVisiblePage::try_from).collect()).await
    }

    /// Whether any part of the page is on screen. `false` for a page that isn't in the document.
    pub async fn is_page_visible(&self, page: PageRef) -> Result<bool, ViewerError> {
        self.read(move |c| Ok(c.is_page_visible(page_target(page)))).await
    }

    /// The current page's display index, from 0.
    pub async fn current_page_index(&self) -> Result<u32, ViewerError> {
        self.read(|c| to_u32(c.get_current_page_index(), "the current page index")).await
    }

    /// The current page. Absent before the document has pages.
    pub async fn current_page(&self) -> Result<Option<PageRef>, ViewerError> {
        self.read(|c| Ok(c.get_current_page().map(Into::into))).await
    }

    /// How many pages the document has.
    pub async fn page_count(&self) -> Result<u32, ViewerError> {
        self.read(|c| to_u32(c.get_page_count(), "the page count")).await
    }

    /// Where the view is, as a destination; `None` before a page is on
    /// screen.
    pub async fn current_destination(&self) -> Result<Option<StagePageDestination>, ViewerError> {
        self.read(|c| Ok(c.get_current_destination().map(Into::into))).await
    }

    /// The pages of the current item (two in a spread).
    pub async fn current_item_pages(&self) -> Result<Vec<PageInfo>, ViewerError> {
        self.read(|c| c.list_current_item_pages().iter().map(page_info).collect()).await
    }

    /// Pages navigation steps past: the current item when it fits across
    /// the viewport, otherwise the current page alone.
    pub async fn current_pages(&self) -> Result<Vec<PageInfo>, ViewerError> {
        self.read(|c| c.list_current_pages().iter().map(page_info).collect()).await
    }

    /// The laid-out box for a page, on screen or not. Absent before placement.
    pub async fn page_frame(&self, page: PageRef) -> Result<Option<StageVisiblePage>, ViewerError> {
        self.read(move |c| {
            c.get_page_box(page_target(page)).as_ref().map(StageVisiblePage::try_from).transpose()
        })
        .await
    }

    /// The page under a viewport point, and the page-space point on it. Absent over a gap.
    pub async fn page_at(&self, point: Point) -> Result<Option<StagePageHit>, ViewerError> {
        self.read(move |c| Ok(c.get_page_at(point.into()).map(Into::into))).await
    }

    /// Project a viewport point onto `page`, unclamped. Absent when the page isn't on screen or
    /// isn't in the document.
    pub async fn viewport_to_page(
        &self,
        page: PageRef,
        point: Point,
    ) -> Result<Option<Point>, ViewerError> {
        self.read(move |c| Ok(c.viewport_to_page(page_target(page), point.into()).map(Into::into)))
            .await
    }

    /// A page-space point in world space. Absent when the page isn't laid out.
    pub async fn page_to_world(
        &self,
        page: PageRef,
        point: Point,
    ) -> Result<Option<Point>, ViewerError> {
        self.read(move |c| Ok(c.page_to_world(page_target(page), point.into()).map(Into::into)))
            .await
    }

    /// A page-space rect as its bounding box in the viewport. Absent when the page isn't laid out.
    pub async fn page_rect_to_viewport(
        &self,
        page: PageRef,
        rect: Rect,
    ) -> Result<Option<Rect>, ViewerError> {
        self.read(move |c| {
            Ok(c.page_rect_to_viewport(page_target(page), rect.into()).map(Into::into))
        })
        .await
    }

    /// A world-space point in the viewport.
    pub async fn world_to_viewport(&self, point: Point) -> Result<Point, ViewerError> {
        self.read(move |c| Ok(c.world_to_viewport(point.into()).into())).await
    }

    /// A viewport point in world space.
    pub async fn viewport_to_world(&self, point: Point) -> Result<Point, ViewerError> {
        self.read(move |c| Ok(c.viewport_to_world(point.into()).into())).await
    }

    /// A page-space point in the viewport. Absent when the page isn't laid out.
    pub async fn page_to_viewport(
        &self,
        page: PageRef,
        point: Point,
    ) -> Result<Option<Point>, ViewerError> {
        self.read(move |c| Ok(c.page_to_viewport(page_target(page), point.into()).map(Into::into)))
            .await
    }

    /// Degrees clockwise.
    pub async fn view_rotation(&self) -> Result<f64, ViewerError> {
        self.read(|c| Ok(c.get_view_rotation().0)).await
    }

    /// The resolved zoom level (1 is 100%).
    pub async fn zoom_level(&self) -> Result<f64, ViewerError> {
        self.read(|c| Ok(c.get_zoom_level())).await
    }

    /// The zoom intent's mode.
    pub async fn zoom_mode(&self) -> Result<StageZoomMode, ViewerError> {
        self.read(|c| Ok(c.get_zoom_mode().into())).await
    }

    /// What the view is looking at, and the zoom intent.
    pub async fn viewpoint(&self) -> Result<StageViewpoint, ViewerError> {
        self.read(|c| c.get_viewpoint()?.try_into()).await
    }

    // ── motion ──

    /// Momentum from a release velocity in viewport points per second.
    pub async fn fling(&self, velocity_x: f64, velocity_y: f64) -> Result<(), ViewerError> {
        self.read(move |c| c.fling(velocity_x, velocity_y)).await
    }

    /// Whether an animation or a fling is running.
    pub async fn is_moving(&self) -> Result<bool, ViewerError> {
        self.read(|c| Ok(c.is_moving())).await
    }

    /// Stop any animation or fling where it is.
    pub async fn stop_motion(&self) -> Result<(), ViewerError> {
        self.read(|c| {
            c.stop_motion();
            Ok(())
        })
        .await
    }

    /// Fire: no reply; an error goes to the report sink.
    pub fn set_camera(&self, camera: Camera) {
        self.bound.fire(move |b| b.fire(|c| c.set_camera(camera.into())));
    }

    /// Fire, in viewport points.
    pub fn pan_by(&self, dx: f64, dy: f64) {
        self.bound.fire(move |b| b.fire(|c| c.pan_by(dx, dy)));
    }

    /// Pan by a wheel's delta (viewport points, signed like `pan_by`) at
    /// `time_ms`, on a clock that only goes forward. False: the view leaves
    /// this wheel to the scroll view around it (`scroll_chaining`).
    pub async fn wheel_by(&self, dx: f64, dy: f64, time_ms: f64) -> Result<bool, ViewerError> {
        self.read(move |c| c.wheel_by(dx, dy, time_ms)).await
    }

    /// Scroll to absolute offsets in the scroll range.
    pub async fn scroll_to(&self, options: StageScrollToOptions) -> Result<(), ViewerError> {
        self.read(move |c| c.scroll_to(options.into())).await
    }

    /// Fire: relative offsets.
    pub fn scroll_by(&self, options: StageScrollToOptions) {
        self.bound.fire(move |b| b.fire(|c| c.scroll_by(options.into())));
    }

    /// Fire: hold `point` (viewport) fixed while zooming by `factor`.
    pub fn zoom_around(&self, point: Point, factor: f64) {
        self.bound.fire(move |b| b.fire(|c| c.zoom_around(point.into(), factor)));
    }

    /// Open a direct-manipulation bracket. `elastic` turns on rubber-band
    /// overscroll for it.
    pub async fn begin_gesture(&self, elastic: Option<bool>) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.begin_gesture(Some(GestureOptions { elastic }));
            Ok(())
        })
        .await
    }

    /// Close the gesture bracket `beginGesture` opened.
    pub async fn end_gesture(&self) -> Result<(), ViewerError> {
        self.read(|c| c.end_gesture()).await
    }

    /// Start the zoom tool's box at a viewport point.
    pub async fn begin_zoom_drag(&self, point: Point) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.begin_zoom_drag(point.into());
            Ok(())
        })
        .await
    }

    /// Move the zoom tool's drag to a viewport point. Does nothing without a drag.
    pub async fn move_zoom_drag(&self, point: Point) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.move_zoom_drag(point.into());
            Ok(())
        })
        .await
    }

    /// Zoom into the box, or one step for a click (out when `zoom_out`).
    pub async fn end_zoom_drag(&self, zoom_out: Option<bool>) -> Result<(), ViewerError> {
        self.read(move |c| c.end_zoom_drag(Some(crate::EndZoomDragOptions { zoom_out }))).await
    }

    /// Drop the zoom tool's drag without zooming.
    pub async fn cancel_zoom_drag(&self) -> Result<(), ViewerError> {
        self.read(|c| {
            c.cancel_zoom_drag();
            Ok(())
        })
        .await
    }

    /// The box in viewport points, absent before the drag reaches its threshold.
    pub async fn zoom_box(&self) -> Result<Option<Rect>, ViewerError> {
        self.read(|c| Ok(c.get_zoom_box().map(Into::into))).await
    }

    // ── navigation ──

    /// A past-the-end index lands on the last page.
    pub async fn go_to_page_index(
        &self,
        index: u32,
        options: Option<StageGoToOptions>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.go_to_page(index as usize, options.map(Into::into));
            Ok(())
        })
        .await
    }

    /// Go to a page. It lands by the `arrivalAlign` setting, or at `options.viewpoint` when you
    /// pass one.
    pub async fn go_to_page(
        &self,
        page: PageRef,
        options: Option<StageGoToOptions>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.go_to_page(page_target(page), options.map(Into::into));
            Ok(())
        })
        .await
    }

    /// Go to the first page.
    pub async fn go_to_first_page(
        &self,
        options: Option<StageGoToOptions>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.go_to_first_page(options.map(Into::into));
            Ok(())
        })
        .await
    }

    /// Go to the last page.
    pub async fn go_to_last_page(
        &self,
        options: Option<StageGoToOptions>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.go_to_last_page(options.map(Into::into));
            Ok(())
        })
        .await
    }

    /// Whether there's a page after the pages you're on.
    pub async fn can_go_next(&self) -> Result<bool, ViewerError> {
        self.read(|c| Ok(c.can_go_next())).await
    }

    /// Whether there's a page before the pages you're on.
    pub async fn can_go_previous(&self) -> Result<bool, ViewerError> {
        self.read(|c| Ok(c.can_go_previous())).await
    }

    /// The zoom is below `max_zoom`, so `zoom_in` moves.
    pub async fn can_zoom_in(&self) -> Result<bool, ViewerError> {
        self.read(|c| Ok(c.can_zoom_in())).await
    }

    /// The zoom is above `min_zoom`, so `zoom_out` moves.
    pub async fn can_zoom_out(&self) -> Result<bool, ViewerError> {
        self.read(|c| Ok(c.can_zoom_out())).await
    }

    /// Step forward past the pages you're on.
    pub async fn next_page(&self, options: Option<StageGoToOptions>) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.next_page(options.map(Into::into));
            Ok(())
        })
        .await
    }

    /// Step back to the page or spread before the pages you're on.
    pub async fn previous_page(
        &self,
        options: Option<StageGoToOptions>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.previous_page(options.map(Into::into));
            Ok(())
        })
        .await
    }

    /// Back to the first page at the current zoom intent.
    pub async fn reset_view(&self) -> Result<(), ViewerError> {
        self.read(|c| {
            c.reset_view();
            Ok(())
        })
        .await
    }

    /// Bring a page, or a spot on it, into view. Bare, it scrolls only when the page is off screen
    /// and leaves the current page alone. With `rect`, `zoom` or `anchor` it lands on that spot,
    /// and the current page follows.
    pub async fn reveal(
        &self,
        page: PageRef,
        options: Option<StageRevealOptions>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.reveal(page_target(page), options.map(Into::into));
            Ok(())
        })
        .await
    }

    /// Go where a destination says. It may change the zoom, as the
    /// destination asks.
    pub async fn go_to_destination(
        &self,
        destination: StagePageDestination,
        behavior: Option<StageScrollBehavior>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.go_to_destination(
                &destination.into(),
                Some(GoToDestinationOptions { behavior: behavior.map(Into::into) }),
            );
            Ok(())
        })
        .await
    }

    /// `reveal` by display index, from 0.
    pub async fn reveal_index(
        &self,
        index: u32,
        options: Option<StageRevealOptions>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.reveal(index as usize, options.map(Into::into));
            Ok(())
        })
        .await
    }

    // ── settings ──

    /// Every setting.
    pub async fn settings(&self) -> Result<StageSettings, ViewerError> {
        self.read(|c| c.get_settings().try_into()).await
    }

    /// Back to the settings the plugin was registered with. Raises `SettingsChanged`.
    pub async fn reset_settings(&self) -> Result<(), ViewerError> {
        self.read(|c| c.reset_settings()).await
    }

    /// Change some settings in one update that keeps the view on the same page. A matching
    /// responsive rule still wins on the settings it names. Raises `SettingsChanged`.
    pub async fn update_settings(&self, patch: StageSettingsPatch) -> Result<(), ViewerError> {
        self.read(move |c| c.update_settings(patch.try_into()?)).await
    }

    /// Replace the responsive rules.
    pub async fn set_responsive_rules(
        &self,
        rules: Vec<StageResponsiveRule>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            let rules =
                rules.into_iter().map(ResponsiveRule::try_from).collect::<Result<_, _>>()?;
            c.set_responsive_rules(rules)
        })
        .await
    }

    /// Whether the named responsive rule matches the viewport now.
    pub async fn matches_rule(&self, name: String) -> Result<bool, ViewerError> {
        self.read(move |c| Ok(c.matches_rule(&name))).await
    }

    /// The names of the responsive rules that match the viewport now, in order.
    pub async fn active_rules(&self) -> Result<Vec<String>, ViewerError> {
        self.read(|c| Ok(c.list_active_rules())).await
    }

    /// Restore a saved view state. The responsive rules apply on top of its settings.
    pub async fn apply_view_state(&self, view: StageViewState) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.apply_view_state(crate::StageViewState::try_from(view)?);
            Ok(())
        })
        .await
    }

    // ── zoom ──

    /// The double-tap zoom step around a viewport point.
    pub async fn double_tap_zoom(&self, point: Point) -> Result<(), ViewerError> {
        self.read(move |c| c.double_tap_zoom(point.into())).await
    }

    /// Zoom in one step to the next round level (100%, 125%, 150%, 200% and so on), or `maxZoom`
    /// when that comes first.
    pub async fn zoom_in(&self) -> Result<(), ViewerError> {
        self.read(|c| c.zoom_in(None)).await
    }

    /// Zoom out one step, down to `minZoom`.
    pub async fn zoom_out(&self) -> Result<(), ViewerError> {
        self.read(|c| c.zoom_out(None)).await
    }

    /// A level with `around` holds that viewport point fixed. A level without it updates the zoom
    /// intent. A zoom spec ignores `around`.
    pub async fn zoom_to(
        &self,
        target: StageZoomTarget,
        around: Option<Point>,
    ) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.zoom_to(target.into(), Some(ZoomToOptions { around: around.map(Into::into) }))
        })
        .await
    }

    /// Multiply the zoom by `factor`, holding `around` (viewport) still. Without `around`, it holds
    /// the `zoomAlign` point.
    pub async fn zoom_by(&self, factor: f64, around: Option<Point>) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.zoom_by(factor, Some(ZoomToOptions { around: around.map(Into::into) }))
        })
        .await
    }

    /// Zoom so the page width fills the view.
    pub async fn fit_width(&self) -> Result<(), ViewerError> {
        self.read(|c| c.fit_width()).await
    }

    /// Zoom so the whole page fits the view.
    pub async fn fit_page(&self) -> Result<(), ViewerError> {
        self.read(|c| c.fit_page()).await
    }

    /// Fit every page in view.
    pub async fn fit_all(&self) -> Result<(), ViewerError> {
        self.read(|c| c.fit_all()).await
    }

    /// Fit the width, but never zoom past 100%.
    pub async fn fit_automatic(&self) -> Result<(), ViewerError> {
        self.read(|c| c.fit_automatic()).await
    }

    /// Degrees clockwise: 0, 90, 180 or 270.
    pub async fn set_view_rotation(&self, degrees: f64) -> Result<(), ViewerError> {
        self.read(move |c| c.set_view_rotation(PageRotation(degrees))).await
    }

    /// Turn the view a quarter: 90 is clockwise, -90 counter-clockwise.
    pub async fn rotate_view_by(&self, delta: f64) -> Result<(), ViewerError> {
        self.read(move |c| c.rotate_view_by(delta)).await
    }

    // ── lifecycle ──

    /// Report the viewport in points. The first non-zero size places the
    /// document.
    pub async fn set_viewport_size(&self, size: Size) -> Result<(), ViewerError> {
        self.read(move |c| c.set_viewport_size(size.into())).await
    }

    /// Report the device pixel ratio, so pages render sharp.
    pub async fn set_device_pixel_ratio(&self, ratio: f64) -> Result<(), ViewerError> {
        self.read(move |c| {
            c.set_device_pixel_ratio(ratio);
            Ok(())
        })
        .await
    }

    /// Re-resolve the zoom intent against the current layout, keeping the anchor. Does nothing
    /// before the first placement.
    pub async fn refit(&self) -> Result<(), ViewerError> {
        self.read(|c| c.refit()).await
    }

    /// The view state to save: settings plus where you are.
    pub async fn view_state(&self) -> Result<StageViewState, ViewerError> {
        self.read(|c| c.get_view_state()?.try_into()).await
    }

    /// This view's identifier: the stage plugin id it registered under.
    pub async fn lens_id(&self) -> Result<String, ViewerError> {
        self.read(|c| Ok(c.get_lens_id())).await
    }

    /// The provider is asked on the kernel thread when the stage first
    /// places. A thrown error is reported and counts as `None`.
    pub async fn provide_initial_view(
        &self,
        priority: f64,
        provider: Arc<dyn StageInitialViewProvider>,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.bound
            .call(move |b| {
                let report = b.report.clone();
                let off = open(&b.cap)?.provide_initial_view(priority, move || {
                    match provider.initial_view() {
                        Ok(view) => view.and_then(|v| match crate::StageViewState::try_from(v) {
                            Ok(v) => Some(v),
                            Err(error) => {
                                report(&error);
                                None
                            }
                        }),
                        Err(error) => {
                            report(&error.into());
                            None
                        }
                    }
                });
                Ok(RegistrationHandle::new(post, move || off.call()))
            })
            .await
    }

    /// Register this lens's pan-scroll handler with the document's pointer
    /// hub, scoped to this lens, as the web's `<Stage>` does when it forwards
    /// its samples to the hub. A pan tool then drags the stage. `pan_fallback`
    /// (`None` is true) lets any other tool pan over the gaps between pages.
    /// `unsupported` without the interaction plugin.
    pub async fn register_scroll_handler(
        &self,
        pan_fallback: Option<bool>,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.bound
            .call(move |b| {
                let cap = open(&b.cap)?;
                let Some(hub) = b.hub.as_ref() else {
                    return Err(plugin_error(
                        code::UNSUPPORTED,
                        "stage",
                        "the scroll handler needs the interaction plugin",
                        None,
                        None,
                    ));
                };
                let handler = create_scroll_handler(
                    cap.clone(),
                    hub.clone(),
                    ScrollHandlerOptions { pan_fallback },
                );
                let off = hub.register_handler(
                    handler,
                    RegisterHandlerOptions { source: Some(cap.get_lens_id()) },
                );
                Ok(RegistrationHandle::new(post, move || off.call()))
            })
            .await
    }

    /// Ask the initial-view providers once, and place the document. Call it when the viewport is
    /// ready.
    pub async fn place_initial(&self) -> Result<(), ViewerError> {
        self.read(|c| {
            c.place_initial();
            Ok(())
        })
        .await
    }
}

/// The current page changed.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StagePageChangedEvent {
    /// The new current page. Absent when the document has no pages.
    pub page: Option<PageRef>,
    /// The new current page's display index.
    pub page_index: u32,
    /// The display index before.
    pub previous_page_index: u32,
}

/// The zoom level changed.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageZoomChangedEvent {
    /// The new level (1 is 100%).
    pub level: f64,
    /// The level before.
    pub previous_level: f64,
    /// The zoom intent's mode now.
    pub mode: StageZoomMode,
}

/// Coalesced per camera write, not per frame.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageCameraChangedEvent {
    /// The camera now.
    pub camera: Camera,
}

/// A tween or fling settled, or was stopped.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageMotionEndedEvent {
    /// Where the camera settled.
    pub camera: Camera,
}

/// Settings changed.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StageSettingsChangedEvent {
    /// Every setting, as it is now.
    pub settings: StageSettings,
    /// The settings whose value changed.
    pub changed: Vec<StageSettingKey>,
}

/// The viewport size changed.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageViewportChangedEvent {
    /// The new size, in points.
    pub size: Size,
}

// One event per call; boxing a variant would change the foreign enum.
/// Something the stage did.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum StageEvent {
    /// The current page changed.
    PageChanged { event: StagePageChangedEvent },
    /// The zoom level changed.
    ZoomChanged { event: StageZoomChangedEvent },
    /// The camera moved.
    CameraChanged { event: StageCameraChangedEvent },
    /// An animation or fling ended.
    MotionEnded { event: StageMotionEndedEvent },
    /// Settings changed.
    SettingsChanged { event: StageSettingsChangedEvent },
    /// The viewport size changed.
    ViewportChanged { event: StageViewportChangedEvent },
}

/// Receives one stage view's events. Called on the viewer's thread: return quickly.
#[uniffi::export(with_foreign)]
pub trait StageEventListener: Send + Sync {
    /// An event happened.
    fn on_event(&self, event: StageEvent);
    /// The document closed: no event follows.
    fn on_end(&self);
}

#[uniffi::export]
impl StageHandle {
    /// The listener is registered on the kernel thread after this returns.
    /// It gets `on_end` when the document closes (at once if it already
    /// has). An event that does not convert is reported, not delivered.
    pub fn subscribe(&self, listener: Arc<dyn StageEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.bound.fire(move |b| {
            let c = &b.cap;
            let ending = listener.clone();
            slot.fill_until_end(
                c.lifetime(),
                || {
                    macro_rules! relay {
                        ($hook:ident, |$e:ident| $event:expr) => {{
                            let listener = listener.clone();
                            c.$hook(move |$e| {
                                listener.on_event($event);
                                Ok(())
                            })
                        }};
                    }
                    let offs: Vec<Unsubscribe> = vec![
                        relay!(on_page_changed, |e| StageEvent::PageChanged {
                            event: StagePageChangedEvent {
                                page: e.page.map(Into::into),
                                page_index: to_u32(e.page_index, "a page index")?,
                                previous_page_index: to_u32(e.previous_page_index, "a page index")?,
                            },
                        }),
                        relay!(on_zoom_changed, |e| StageEvent::ZoomChanged {
                            event: StageZoomChangedEvent {
                                level: e.level,
                                previous_level: e.previous_level,
                                mode: e.mode.into(),
                            },
                        }),
                        relay!(on_camera_changed, |e| StageEvent::CameraChanged {
                            event: StageCameraChangedEvent { camera: e.camera.into() },
                        }),
                        relay!(on_motion_ended, |e| StageEvent::MotionEnded {
                            event: StageMotionEndedEvent { camera: e.camera.into() },
                        }),
                        relay!(on_settings_changed, |e| StageEvent::SettingsChanged {
                            event: StageSettingsChangedEvent {
                                settings: e.settings.clone().try_into()?,
                                changed: e.changed_keys.iter().map(|k| (*k).into()).collect(),
                            },
                        }),
                        relay!(on_viewport_changed, |e| StageEvent::ViewportChanged {
                            event: StageViewportChangedEvent { size: e.size.into() },
                        }),
                    ];
                    Unsubscribe::new(move || offs.iter().for_each(Unsubscribe::call))
                },
                move || ending.on_end(),
            );
        });
        subscription
    }
}
