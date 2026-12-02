//! A normalized pointer event, as a native source reports it to the
//! interaction hub. `viewport` is the source's own points; `page` is the
//! page under the pointer and its page-space point, absent over a gap.
//! Conversions to the interaction plugin's types live in that crate.

use crate::{PageRef, Point};

/// Where a pointer sample sits in a press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PointerPhase {
    /// The pointer went down: a press or touch started.
    Down,
    /// The pointer moved, pressed or not.
    Move,
    /// The pointer was released.
    Up,
    /// The system took the pointer away (a scroll gesture, an interruption). Treat the press as
    /// abandoned.
    Cancel,
}

/// The device behind a pointer sample.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PointerKind {
    /// A mouse or trackpad.
    Mouse,
    /// A stylus.
    Pen,
    /// A finger.
    Touch,
}

/// A sample synthesized from a recognized gesture rather than a raw press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PointerGesture {
    /// A press held in place long enough to count as a long press.
    LongPress,
}

/// The modifier keys held during a pointer sample. Every key defaults to not held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct Modifiers {
    /// Shift is held.
    #[uniffi(default = false)]
    pub shift: bool,
    /// Option (Alt) is held.
    #[uniffi(default = false)]
    pub alt: bool,
    /// Control is held.
    #[uniffi(default = false)]
    pub ctrl: bool,
    /// Command (Meta) is held.
    #[uniffi(default = false)]
    pub meta: bool,
}

/// The page under a pointer, and where on it.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct PointerPageHit {
    /// The page under the pointer.
    pub page: PageRef,
    /// Page space: y-down PDF units.
    pub point: Point,
    /// View points per page unit.
    #[uniffi(default = None)]
    pub scale: Option<f64>,
    /// The page's total display rotation in degrees.
    #[uniffi(default = None)]
    pub rotation: Option<f64>,
    /// The page's zoom relative to its 100% baseline.
    #[uniffi(default = None)]
    pub zoom: Option<f64>,
}

/// One pointer event from a native view, as the viewer's input handlers read it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PointerSample {
    /// Where the sample sits in the press.
    pub phase: PointerPhase,
    /// The pointer's position in the view's own points, from its top-left corner.
    pub viewport: Point,
    /// The page under the pointer, and the point on it. Absent over the gap between pages or
    /// outside them.
    #[uniffi(default = None)]
    pub page: Option<PointerPageHit>,
    /// No default: a record field can't default to a record. Swift passes
    /// `Modifiers()`, whose fields all default to false.
    pub modifiers: Modifiers,
    /// For a down: 1 single, 2 double, 3 triple. `None` reads as 1.
    #[uniffi(default = None)]
    pub click_count: Option<u32>,
    /// `None` reads as mouse.
    #[uniffi(default = None)]
    pub pointer_type: Option<PointerKind>,
    /// The gesture the sample was synthesized from. Absent for a raw press.
    #[uniffi(default = None)]
    pub gesture: Option<PointerGesture>,
    /// The lens (stage plugin id) the sample came from; `None` routes to
    /// every handler.
    #[uniffi(default = None)]
    pub source: Option<String>,
}
