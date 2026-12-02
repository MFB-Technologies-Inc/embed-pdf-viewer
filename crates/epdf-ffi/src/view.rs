//! The view vocabulary from `epdf-stage-core` and `epdf-geometry` that more
//! than one plugin's exports use: the camera, the zoom intent, a
//! page-relative anchor, alignment, and the layout enums. The `From` impls
//! live here because neither side is a plugin type.

use epdf_stage_core as sc;

use crate::mirror_enum;

/// Where a view looks and how close: `x`, `y` is the world point at the view's top-left corner, and
/// `zoom` is screen points per world unit.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct Camera {
    /// The world x at the view's left edge.
    pub x: f64,
    /// The world y at the view's top edge.
    pub y: f64,
    /// Screen points per world unit: 1 shows pages at 100%.
    pub zoom: f64,
}

impl From<sc::Camera> for Camera {
    fn from(c: sc::Camera) -> Self {
        Camera { x: c.x, y: c.y, zoom: c.zoom }
    }
}

impl From<Camera> for sc::Camera {
    fn from(c: Camera) -> Self {
        sc::Camera { x: c.x, y: c.y, zoom: c.zoom }
    }
}

/// A zoom that follows the view's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ZoomMode {
    /// Fit the page's width, but never zoom in past 100%.
    Automatic,
    /// Fit the whole page in the view.
    FitPage,
    /// Fit the page's width to the view.
    FitWidth,
    /// Fit the whole scene.
    FitAll,
}

mirror_enum!(ZoomMode <=> sc::ZoomMode { Automatic, FitPage, FitWidth, FitAll });

/// The zoom intent: a fixed level, a fraction of the page's width or
/// height, or a fit mode.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum ZoomSpec {
    /// A fixed zoom: 1 is 100%.
    Level { level: f64 },
    /// Zoom so a page renders `page_width` screen points wide, whatever the view's size. A spread
    /// counts as one page.
    PageWidth { page_width: f64 },
    /// Zoom so a page renders `page_height` screen points tall, whatever the view's size. A spread
    /// counts as one page.
    PageHeight { page_height: f64 },
    /// A zoom that follows the view's size.
    Mode { mode: ZoomMode },
}

impl From<sc::ZoomSpec> for ZoomSpec {
    fn from(z: sc::ZoomSpec) -> Self {
        match z {
            sc::ZoomSpec::Level { level } => ZoomSpec::Level { level },
            sc::ZoomSpec::PageWidth { page_width } => ZoomSpec::PageWidth { page_width },
            sc::ZoomSpec::PageHeight { page_height } => ZoomSpec::PageHeight { page_height },
            sc::ZoomSpec::Mode { mode } => ZoomSpec::Mode { mode: mode.into() },
        }
    }
}

impl From<ZoomSpec> for sc::ZoomSpec {
    fn from(z: ZoomSpec) -> Self {
        match z {
            ZoomSpec::Level { level } => sc::ZoomSpec::Level { level },
            ZoomSpec::PageWidth { page_width } => sc::ZoomSpec::PageWidth { page_width },
            ZoomSpec::PageHeight { page_height } => sc::ZoomSpec::PageHeight { page_height },
            ZoomSpec::Mode { mode } => sc::ZoomSpec::Mode { mode: mode.into() },
        }
    }
}

/// What I'm looking at: a page and a fraction across and down it.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ViewAnchor {
    /// The page, by its position in the document from 0.
    pub page_index: u32,
    /// How far across the page, from 0 at its left edge to 1 at its right edge.
    pub fx: f64,
    /// How far down the page, from 0 at its top edge to 1 at its bottom edge.
    pub fy: f64,
}

impl TryFrom<sc::Anchor> for ViewAnchor {
    type Error = epdf_kernel::Error;

    fn try_from(a: sc::Anchor) -> Result<Self, Self::Error> {
        Ok(ViewAnchor {
            page_index: crate::to_u32(a.page_index, "an anchor's page index")?,
            fx: a.fraction_x,
            fy: a.fraction_y,
        })
    }
}

impl From<ViewAnchor> for sc::Anchor {
    fn from(a: ViewAnchor) -> Self {
        sc::Anchor { page_index: a.page_index as usize, fraction_x: a.fx, fraction_y: a.fy }
    }
}

/// Reserved chrome around each page, one thickness per side.
#[derive(Clone, Copy, Debug, Default, PartialEq, uniffi::Record)]
pub struct PageFrameInsets {
    /// Space above each page, in screen points.
    pub top: f64,
    /// Space to the right of each page, in screen points.
    pub right: f64,
    /// Space below each page, in screen points.
    pub bottom: f64,
    /// Space to the left of each page, in screen points.
    pub left: f64,
}

impl From<epdf_geometry::PageFrame> for PageFrameInsets {
    fn from(f: epdf_geometry::PageFrame) -> Self {
        PageFrameInsets { top: f.top, right: f.right, bottom: f.bottom, left: f.left }
    }
}

impl From<PageFrameInsets> for epdf_geometry::PageFrame {
    fn from(f: PageFrameInsets) -> Self {
        epdf_geometry::PageFrame { top: f.top, right: f.right, bottom: f.bottom, left: f.left }
    }
}

/// Where content rests along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageAlign {
    /// At the start: the leading edge in reading direction on x, the top on y.
    Start,
    /// Centered.
    Center,
    /// At the end: the trailing edge in reading direction on x, the bottom on y.
    End,
}

mirror_enum!(StageAlign <=> sc::Align { Start, Center, End });

/// Where content rests on each axis when it fits in the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct StageAlignment {
    /// Across, measured against the reading direction.
    pub x: StageAlign,
    /// Down.
    pub y: StageAlign,
}

impl From<sc::Alignment> for StageAlignment {
    fn from(a: sc::Alignment) -> Self {
        StageAlignment { x: a.x.into(), y: a.y.into() }
    }
}

impl From<StageAlignment> for sc::Alignment {
    fn from(a: StageAlignment) -> Self {
        sc::Alignment { x: a.x.into(), y: a.y.into() }
    }
}

/// A named stop, or a viewport fraction for the subject's center.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Enum)]
pub enum StageAlignValue {
    /// A named position.
    Named { align: StageAlign },
    /// A fraction of the view, from 0 at the start to 1 at the end, where the subject's center
    /// goes.
    Fraction { value: f64 },
}

impl From<sc::AlignValue> for StageAlignValue {
    fn from(v: sc::AlignValue) -> Self {
        match v {
            sc::AlignValue::Named(align) => StageAlignValue::Named { align: align.into() },
            sc::AlignValue::Fraction(value) => StageAlignValue::Fraction { value },
        }
    }
}

impl From<StageAlignValue> for sc::AlignValue {
    fn from(v: StageAlignValue) -> Self {
        match v {
            StageAlignValue::Named { align } => sc::AlignValue::Named(align.into()),
            StageAlignValue::Fraction { value } => sc::AlignValue::Fraction(value),
        }
    }
}

/// Where a subject lands in the view, per axis.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageAlignmentValue {
    /// Across.
    pub x: StageAlignValue,
    /// Down.
    pub y: StageAlignValue,
}

impl From<sc::AlignmentValue> for StageAlignmentValue {
    fn from(a: sc::AlignmentValue) -> Self {
        StageAlignmentValue { x: a.x.into(), y: a.y.into() }
    }
}

impl From<StageAlignmentValue> for sc::AlignmentValue {
    fn from(a: StageAlignmentValue) -> Self {
        sc::AlignmentValue { x: a.x.into(), y: a.y.into() }
    }
}

/// The reading direction. It decides where pages sit, not how you navigate: next page is always the
/// next index.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageDirection {
    /// Left to right.
    Ltr,
    /// Right to left: horizontal layouts advance leftward and spreads bind on the right.
    Rtl,
}

mirror_enum!(StageDirection <=> sc::Direction { Ltr, Rtl });

/// How pages pair up into two-page spreads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageSpreadMode {
    /// One page at a time, no spreads.
    None,
    /// Spreads start with the first page: 1-2, 3-4.
    Odd,
    /// The first page stands alone, then 2-3, 4-5, as a printed book's cover.
    Even,
}

mirror_enum!(StageSpreadMode <=> sc::SpreadMode { None, Odd, Even });

/// How pages are sized against each other in the layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StageSizingMode {
    /// Every page at its true size, so their proportions stay as the file has them.
    Intrinsic,
    /// Every page scaled to the same width (or height, in a horizontal layout), so they line up
    /// flush.
    Uniform,
}

mirror_enum!(StageSizingMode <=> sc::SizingMode { Intrinsic, Uniform });

/// The view's position as a native scroll view would report it, in screen points. Both axes are
/// physical, right-to-left layouts included.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct StageScrollMetrics {
    /// How far the view is scrolled from the left of the scrollable range.
    pub scroll_left: f64,
    /// How far the view is scrolled from the top of the scrollable range.
    pub scroll_top: f64,
    /// The width of the scrollable range.
    pub scroll_width: f64,
    /// The height of the scrollable range.
    pub scroll_height: f64,
    /// The width of the visible window.
    pub client_width: f64,
    /// The height of the visible window.
    pub client_height: f64,
    /// `false` when the window covers the whole range across, so there's nothing to scroll and no
    /// scroll bar to show.
    pub scrollable_x: bool,
    /// `false` when the window covers the whole range down, so there's nothing to scroll and no
    /// scroll bar to show.
    pub scrollable_y: bool,
}

impl From<sc::ScrollMetrics> for StageScrollMetrics {
    fn from(m: sc::ScrollMetrics) -> Self {
        StageScrollMetrics {
            scroll_left: m.scroll_left,
            scroll_top: m.scroll_top,
            scroll_width: m.scroll_width,
            scroll_height: m.scroll_height,
            client_width: m.client_width,
            client_height: m.client_height,
            scrollable_x: m.scrollable_x,
            scrollable_y: m.scrollable_y,
        }
    }
}
