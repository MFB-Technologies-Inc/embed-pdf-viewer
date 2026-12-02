//! The measurement plugin through uniffi: typed records, one handle, one
//! event enum. Every method hops to the kernel thread through
//! `KernelBound`.
//!
//! Compiled and tested since Task 13.33. Since Task 13.22
//! the plugin carries measures, viewports, readouts and re-measurement
//! reports as the engine's records (JSON), so the records here decode them.
//! A value that does not decode is an `invalid-state` error: the record and
//! the engine disagree, and a default would hide it. Annotation refs cross
//! as JSON strings (`annotation_json`), as the link and annotation handles
//! carry them since 13.17.

use std::rc::Rc;
use std::sync::Arc;

use epdf_ffi::{CancelToken, KernelBound, KernelPost, PageRef, Point, Subscription, ViewerError};
use epdf_kernel::Error;
use epdf_kernel::error::{code, plugin_error};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    CalibrateInput, CalibrateOptions, CreateMeasurementInput as CoreCreate, DefaultScale,
    KnownLength, MeasurementCapability, OperationOptions, PageInput, PageTarget,
    ScaleChangeOptions, ScalePreset,
};

// ── measures ────────────────────────────────────────────────────────────────

/// How a number format shows the fractional part of a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum MeasureFraction {
    /// Decimal places, up to `precision`. The default.
    Decimal,
    /// A fraction whose denominator is `precision`, such as `3/8`.
    Fraction,
    /// Rounded to a whole number.
    Round,
    /// Truncated to a whole number.
    Truncate,
}

/// Where a number format puts its unit label.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "lowercase")]
pub enum MeasureLabelPosition {
    /// After the number, such as `12 m`. The default.
    Suffix,
    /// Before the number.
    Prefix,
}

/// One ISO 32000 number format (`/NumberFormat`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct PdfNumberFormat {
    /// The unit label shown with the value, such as `m` or `ft`.
    pub unit: String,
    /// The factor that converts the previous format's units (or PDF user-space units, for the first
    /// format) into this one. Absent when the document omits it: it never defaults to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub conversion: Option<f64>,
    /// How the fractional part shows. Absent means decimal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub fraction: Option<MeasureFraction>,
    /// For a decimal format, a power of ten: 100 shows two decimal places. For a fraction, the
    /// denominator, such as 16. Absent when the document omits it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub precision: Option<f64>,
    /// `true` keeps trailing zeros, or an unreduced fraction. Absent means `false`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub fixed: Option<bool>,
    /// The thousands separator. Absent means a comma; an empty string turns grouping off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub thousands: Option<String>,
    /// The decimal separator. Absent or empty, it's a dot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub decimal: Option<String>,
    /// The spacing right before the unit label. Absent when the document omits it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub prefix_spacing: Option<String>,
    /// The spacing right after the unit label. Absent when the document omits it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub suffix_spacing: Option<String>,
    /// Where the unit label goes. Absent means after the number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub label_position: Option<MeasureLabelPosition>,
}

/// A point of a measure's `origin`, as the engine writes it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct MeasureOrigin {
    /// The horizontal coordinate.
    pub x: f64,
    /// The vertical coordinate.
    pub y: f64,
}

/// A `/Measure` dictionary. `subtype` is `rectilinear` for the only kind
/// EmbedPDF writes; any other subtype (`geospatial`) is foreign and has no
/// format lists.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, uniffi::Record)]
pub struct PdfMeasurement {
    /// `rectilinear` for a scale EmbedPDF can read; any other value is a foreign scale.
    pub subtype: String,
    /// The scale as text, such as `1 in = 4 ft`. Absent when the document has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub ratio: Option<String>,
    /// Converts PDF user-space units along the x axis into the scale's base unit. Absent on a
    /// foreign scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub x: Option<Vec<PdfNumberFormat>>,
    /// Converts PDF user-space units along the y axis, for a scale whose axes differ. Needs `cyx`.
    /// Absent when the axes share `x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub y: Option<Vec<PdfNumberFormat>>,
    /// How a distance is shown: a chain of number formats starting from the unit of the first `x`
    /// format. Absent on a foreign scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub distance: Option<Vec<PdfNumberFormat>>,
    /// How an area is shown: a chain of number formats starting from the square of the first `x`
    /// format's unit. Absent on a foreign scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub area: Option<Vec<PdfNumberFormat>>,
    /// How an angle is shown. Absent when the document has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub angle: Option<Vec<PdfNumberFormat>>,
    /// How a slope is shown. Absent when the document has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub slope: Option<Vec<PdfNumberFormat>>,
    /// The origin of the scale's coordinate system. Absent when the document has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub origin: Option<MeasureOrigin>,
    /// The factor from the first `y` format's units into the first `x` format's units. Absent when
    /// there's no `y`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default = None)]
    pub cyx: Option<f64>,
}

fn invalid_state(what: &str, e: impl std::fmt::Display) -> Error {
    Error::named("InvalidState", format!("[measurement] {what} does not decode: {e}"))
        .with("code", "invalid-state")
}

fn decode_measure(value: &Value) -> Result<Option<PdfMeasurement>, Error> {
    if value.is_null() {
        return Ok(None);
    }
    serde_json::from_value::<PdfMeasurement>(value.clone())
        .map(Some)
        .map_err(|e| invalid_state("a measure", e))
}

fn measure_json(measure: &PdfMeasurement) -> Result<Value, Error> {
    serde_json::to_value(measure).map_err(|e| invalid_state("a measure", e))
}

// ── config ──────────────────────────────────────────────────────────────────

/// The fallback scale for a page with no viewport.
// UniFFI carries the variants by value; a `Box` does not cross.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum MeasurementDefaultScale {
    /// Real size (1:1), shown in metres.
    Metric,
    /// Real size (1:1), shown in feet.
    Imperial,
    /// A scale you give in full.
    Measure { measure: PdfMeasurement },
}

/// How the measurement plugin starts. You pass it when you register the plugin.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct MeasurementConfig {
    /// `None` is metric.
    #[uniffi(default = None)]
    pub default_scale: Option<MeasurementDefaultScale>,
    /// `None` is the default picker: metric 1:1 to 1:200, imperial 1/4 and
    /// 1/8 in.
    #[uniffi(default = None)]
    pub presets: Option<Vec<ScalePreset>>,
}

impl TryFrom<MeasurementConfig> for crate::MeasurementConfig {
    type Error = Error;

    fn try_from(config: MeasurementConfig) -> Result<Self, Error> {
        Ok(crate::MeasurementConfig {
            default_scale: config
                .default_scale
                .map(|s| {
                    Ok::<_, Error>(match s {
                        MeasurementDefaultScale::Metric => DefaultScale::Metric,
                        MeasurementDefaultScale::Imperial => DefaultScale::Imperial,
                        MeasurementDefaultScale::Measure { measure } => {
                            DefaultScale::Measure(measure_json(&measure)?)
                        }
                    })
                })
                .transpose()?,
            presets: config.presets,
        })
    }
}

// ── targets, scales, readouts ───────────────────────────────────────────────

/// The pages a scale change writes to.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum MeasurementPageTarget {
    /// One page.
    Page { page: PageRef },
    /// Several pages.
    Pages { pages: Vec<PageRef> },
    /// Every page of the document.
    All,
}

fn core_page(page: PageRef) -> epdf_kernel::geometry::PageRef {
    epdf_kernel::geometry::PageRef::new(page.page_object_number)
}

fn page_input(page: PageRef) -> PageInput {
    PageInput::Ref(core_page(page))
}

fn ffi_page(page: epdf_kernel::geometry::PageRef) -> PageRef {
    PageRef { page_object_number: page.page_object_number }
}

fn page_of_json(value: Option<&Value>) -> Result<PageRef, Error> {
    value
        .and_then(epdf_kernel::geometry::PageRef::from_json)
        .map(ffi_page)
        .ok_or_else(|| invalid_state("a page ref", value.cloned().unwrap_or(Value::Null)))
}

fn core_point(p: Point) -> epdf_kernel::geometry::Point {
    epdf_kernel::geometry::Point { x: p.x, y: p.y }
}

fn ffi_point(p: epdf_kernel::geometry::Point) -> Point {
    Point { x: p.x, y: p.y }
}

impl From<MeasurementPageTarget> for PageTarget {
    fn from(t: MeasurementPageTarget) -> Self {
        match t {
            MeasurementPageTarget::Page { page } => PageTarget::Page(page_input(page)),
            MeasurementPageTarget::Pages { pages } => {
                PageTarget::Pages(pages.into_iter().map(page_input).collect())
            }
            MeasurementPageTarget::All => PageTarget::All,
        }
    }
}

/// `ScaleChangeOptions` without the signal, which the handle's
/// `CancelToken` carries.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct MeasurementScaleChangeOptions {
    /// Re-measure the pages' measurement annotations. `None` is true.
    #[uniffi(default = None)]
    pub recalculate: Option<bool>,
}

impl From<MeasurementScaleChangeOptions> for ScaleChangeOptions {
    fn from(options: MeasurementScaleChangeOptions) -> Self {
        ScaleChangeOptions { signal: None, recalculate: options.recalculate }
    }
}

/// Where a page's scale comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MeasurementScaleSource {
    /// EmbedPDF's own viewport.
    Owned,
    /// Another producer's viewport.
    Foreign,
    /// No viewport: the configured default.
    Default,
}

/// An engine error as the plugin keeps it (`SerializedEngineError`).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MeasurementErrorInfo {
    /// The error code, such as `permission-denied` or `not-found`.
    pub code: String,
    /// A message for logs, not for display.
    pub detail: String,
}

fn decode_error(value: &Value) -> Result<MeasurementErrorInfo, Error> {
    let code = value.get("code").and_then(Value::as_str);
    let message = value.get("message").and_then(Value::as_str);
    match (code, message) {
        (Some(code), Some(message)) => {
            Ok(MeasurementErrorInfo { code: code.into(), detail: message.into() })
        }
        _ => Err(invalid_state("an engine error", value)),
    }
}

/// A page's resolved scale.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MeasurementPageScale {
    /// The scale in force. Absent when the page has no usable scale.
    pub measure: Option<PdfMeasurement>,
    /// Where the scale comes from.
    pub source: MeasurementScaleSource,
    /// The page's viewports are known: always, for a page of an open
    /// document (its layout carries them).
    pub ready: bool,
    /// The engine can persist a scale into the document.
    pub persistent: bool,
    /// Why the page's scale couldn't be read. Absent when it was.
    pub error: Option<MeasurementErrorInfo>,
}

impl TryFrom<&crate::PageScale> for MeasurementPageScale {
    type Error = Error;

    fn try_from(s: &crate::PageScale) -> Result<Self, Error> {
        Ok(MeasurementPageScale {
            measure: decode_measure(&s.measure)?,
            source: match s.source {
                "owned" => MeasurementScaleSource::Owned,
                "foreign" => MeasurementScaleSource::Foreign,
                _ => MeasurementScaleSource::Default,
            },
            ready: s.ready,
            persistent: s.persistent,
            error: s.error.as_ref().map(decode_error).transpose()?,
        })
    }
}

/// What a readout measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MeasurementReadoutKind {
    /// The length of a line.
    Distance,
    /// The length of a polyline.
    Perimeter,
    /// The area of a polygon.
    Area,
}

/// A value in the scale's first format unit, and its label.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MeasurementReadout {
    /// What the value measures.
    pub kind: MeasurementReadoutKind,
    /// The value formatted by the scale, ready to show, such as `12.5 m`.
    pub label: String,
    /// The value in the unit of the scale's first distance or area format.
    pub value: f64,
    /// For an area, the polygon's perimeter, formatted. Absent for a distance, or when the scale
    /// has no usable distance format.
    pub perimeter: Option<String>,
}

/// Why there's no readout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MeasurementUnavailable {
    /// It isn't a measurement annotation, or it isn't there.
    NotDimension,
    /// The annotation has no scale.
    NoMeasure,
    /// The annotation's scale isn't `rectilinear`, so EmbedPDF can't read it.
    ForeignMeasure,
    /// The scale has no usable conversion factor.
    NoScale,
    /// The scale has no distance format.
    NoDistanceFormat,
    /// The scale has no area format.
    NoAreaFormat,
    /// A number format of the scale is malformed.
    InvalidFormat,
    /// The points don't make a measurable shape: too few, not finite, or an area whose edges cross.
    InvalidGeometry,
}

/// A measurement's value, or why there is none.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum MeasurementReading {
    /// The measured value.
    Value { readout: MeasurementReadout },
    /// No value, and why.
    Unavailable { reason: MeasurementUnavailable },
}

/// A readout as the plugin answers it: `{ kind, value, label, perimeter? }`
/// or `{ unavailable }`.
fn decode_reading(value: &Value) -> Result<MeasurementReading, Error> {
    if let Some(reason) = value.get("unavailable").and_then(Value::as_str) {
        let reason = match reason {
            "not-dimension" => MeasurementUnavailable::NotDimension,
            "no-measure" => MeasurementUnavailable::NoMeasure,
            "foreign-measure" => MeasurementUnavailable::ForeignMeasure,
            "no-scale" => MeasurementUnavailable::NoScale,
            "no-distance-format" => MeasurementUnavailable::NoDistanceFormat,
            "no-area-format" => MeasurementUnavailable::NoAreaFormat,
            "invalid-format" => MeasurementUnavailable::InvalidFormat,
            "invalid-geometry" => MeasurementUnavailable::InvalidGeometry,
            other => return Err(invalid_state("a readout", other)),
        };
        return Ok(MeasurementReading::Unavailable { reason });
    }
    let kind = match value.get("kind").and_then(Value::as_str) {
        Some("distance") => MeasurementReadoutKind::Distance,
        Some("perimeter") => MeasurementReadoutKind::Perimeter,
        Some("area") => MeasurementReadoutKind::Area,
        _ => return Err(invalid_state("a readout", value)),
    };
    Ok(MeasurementReading::Value {
        readout: MeasurementReadout {
            kind,
            label: value.get("label").and_then(Value::as_str).unwrap_or_default().into(),
            value: value.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN),
            perimeter: value.get("perimeter").and_then(Value::as_str).map(str::to_string),
        },
    })
}

// ── calibration and creation ────────────────────────────────────────────────

/// Two points the calibrate tool captured, awaiting the real length. Page
/// space.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MeasurementCalibrationRequest {
    /// The page the points are on.
    pub page: PageRef,
    /// The first point, in page space.
    pub from: Point,
    /// The second point, in page space.
    pub to: Point,
    /// The captured length in PDF user space.
    pub user_space_length: f64,
}

impl From<crate::CalibrationRequest> for MeasurementCalibrationRequest {
    fn from(r: crate::CalibrationRequest) -> Self {
        MeasurementCalibrationRequest {
            page: ffi_page(r.page),
            from: ffi_point(r.from),
            to: ffi_point(r.to),
            user_space_length: r.user_space_length,
        }
    }
}

/// Two page points and the real length between them, `value` in `unit`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MeasurementCalibrateInput {
    /// The page the points are on.
    pub page: PageRef,
    /// The first point, in page space.
    pub from: Point,
    /// The second point, in page space.
    pub to: Point,
    /// The real length between the points, in `unit`.
    pub value: f64,
    /// The length unit, such as `m` or `ft`.
    pub unit: String,
}

/// Options for a calibration.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct MeasurementCalibrateOptions {
    /// Re-measure the pages' measurement annotations. `None` is true.
    #[uniffi(default = None)]
    pub recalculate: Option<bool>,
    /// Write the scale to these pages. `None` is the input's page.
    #[uniffi(default = None)]
    pub apply_to: Option<MeasurementPageTarget>,
}

/// The kind of measurement annotation to create.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MeasurementKind {
    /// A line between two points.
    Distance,
    /// A polyline's length.
    Perimeter,
    /// A polygon's area.
    Area,
}

/// A measurement annotation to create.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct CreateMeasurementInput {
    /// What it measures.
    pub kind: MeasurementKind,
    /// The page to create it on.
    pub page: PageRef,
    /// Page-space points: two for a distance, the vertices otherwise.
    pub points: Vec<Point>,
    /// The authoring tool whose defaults apply. `None` is the kind's own.
    #[uniffi(default = None)]
    pub tool: Option<String>,
}

// ── reports ─────────────────────────────────────────────────────────────────

/// Why a scale change didn't re-measure an annotation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ScaleSkipReason {
    /// You may not change the annotation.
    NoAuthority,
    /// The annotation is locked.
    Locked,
    /// The annotation has its own foreign scale.
    ForeignMeasure,
    /// The new scale gives the annotation no readout.
    Unavailable,
}

/// A measurement annotation a scale change left alone.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ScaleSkippedAnnotation {
    /// The `AnnotationRef` record.
    pub annotation_json: String,
    /// Why it was left alone.
    pub reason: ScaleSkipReason,
}

/// A measurement annotation a scale change failed to re-measure.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ScaleFailedAnnotation {
    /// The `AnnotationRef` record.
    pub annotation_json: String,
    /// Why it failed.
    pub error: MeasurementErrorInfo,
}

/// One page's re-measurement after a scale change.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ScaleRecalibration {
    /// The page that was re-measured.
    pub page: PageRef,
    /// The scale written. Absent when it was cleared.
    pub scale: Option<PdfMeasurement>,
    /// Set when nothing was re-measured because the page's annotations weren't loaded.
    pub error: Option<MeasurementErrorInfo>,
    /// The `AnnotationRef` records re-measured.
    pub updated_json: Vec<String>,
    /// The annotations left alone.
    pub skipped: Vec<ScaleSkippedAnnotation>,
    /// The annotations whose update failed.
    pub failed: Vec<ScaleFailedAnnotation>,
}

// UniFFI carries the variants by value; a `Box` does not cross.
/// What a scale change did to one page.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum ScaleChangeReport {
    /// The scale was written; this is how the page's annotations were re-measured.
    Recalibrated {
        /// The page's re-measurement.
        report: ScaleRecalibration,
    },
    /// The page's viewport write failed; nothing on it was re-measured.
    ScaleFailed {
        /// The page whose viewport write failed.
        page: PageRef,
        /// Why the write failed.
        error: MeasurementErrorInfo,
    },
}

fn list<'a>(report: &'a Value, key: &str) -> &'a [Value] {
    report.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn ref_json(value: Option<&Value>) -> String {
    value.cloned().unwrap_or(Value::Null).to_string()
}

impl TryFrom<&crate::ScaleChangeReport> for ScaleChangeReport {
    type Error = Error;

    fn try_from(r: &crate::ScaleChangeReport) -> Result<Self, Error> {
        Ok(match r {
            crate::ScaleChangeReport::ScaleError { page, scale_error } => {
                ScaleChangeReport::ScaleFailed {
                    page: ffi_page(*page),
                    error: decode_error(scale_error)?,
                }
            }
            crate::ScaleChangeReport::Recalibrated(r) => ScaleChangeReport::Recalibrated {
                report: ScaleRecalibration {
                    page: page_of_json(r.get("page"))?,
                    scale: decode_measure(r.get("scale").unwrap_or(&Value::Null))?,
                    error: r.get("error").map(decode_error).transpose()?,
                    updated_json: list(r, "updated").iter().map(Value::to_string).collect(),
                    skipped: list(r, "skipped")
                        .iter()
                        .map(|entry| {
                            Ok(ScaleSkippedAnnotation {
                                annotation_json: ref_json(entry.get("ref")),
                                reason: match entry.get("reason").and_then(Value::as_str) {
                                    Some("no-authority") => ScaleSkipReason::NoAuthority,
                                    Some("locked") => ScaleSkipReason::Locked,
                                    Some("foreign-measure") => ScaleSkipReason::ForeignMeasure,
                                    Some("unavailable") => ScaleSkipReason::Unavailable,
                                    _ => return Err(invalid_state("a skip reason", entry)),
                                },
                            })
                        })
                        .collect::<Result<_, Error>>()?,
                    failed: list(r, "failed")
                        .iter()
                        .map(|entry| {
                            Ok(ScaleFailedAnnotation {
                                annotation_json: ref_json(entry.get("ref")),
                                error: decode_error(entry.get("error").unwrap_or(&Value::Null))?,
                            })
                        })
                        .collect::<Result<_, Error>>()?,
                },
            },
        })
    }
}

fn reports(list: Rc<Vec<crate::ScaleChangeReport>>) -> Result<Vec<ScaleChangeReport>, ViewerError> {
    list.iter().map(ScaleChangeReport::try_from).collect::<Result<_, _>>().map_err(Into::into)
}

// ── events ──────────────────────────────────────────────────────────────────

// UniFFI carries the variants by value; a `Box` does not cross.
/// Something the measurement plugin did.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum MeasurementEvent {
    /// `page`'s scale changed. `report` is what happened to its annotations.
    ScaleChanged { page: PageRef, report: ScaleChangeReport },
    /// The calibrate tool captured two points. Ask for the real length, then call `calibrate`.
    CalibrationRequested { request: MeasurementCalibrationRequest },
    /// A calibration wrote a scale to `page`.
    CalibrationCompleted { page: PageRef },
    /// The pending calibration request was dropped.
    CalibrationDismissed,
}

/// Receives the measurement plugin's events for one document. Called on the viewer's thread: return
/// quickly.
#[uniffi::export(with_foreign)]
pub trait MeasurementEventListener: Send + Sync {
    /// An event happened.
    fn on_event(&self, event: MeasurementEvent);
    /// The document closed: no event follows. Called once, and at once for a
    /// subscription made after the close.
    fn on_end(&self);
}

// ── the handle ──────────────────────────────────────────────────────────────

/// The capability, if its document is still open.
fn open(cap: &MeasurementCapability) -> Result<&MeasurementCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(plugin_error(
            code::INSTANCE_CLOSED,
            "measurement",
            "the document this capability belongs to is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}

/// The measurement plugin for one open document: page scales, calibration and measurement
/// annotations. Calls fail with `instance-closed` once the document is closed.
#[derive(uniffi::Object)]
pub struct MeasurementHandle {
    cap: KernelBound<MeasurementCapability>,
    post: KernelPost,
}

impl MeasurementHandle {
    /// On the kernel thread.
    pub fn new(cap: MeasurementCapability, post: KernelPost) -> Arc<Self> {
        Arc::new(MeasurementHandle { cap: KernelBound::new(cap, post.clone()), post })
    }
}

#[uniffi::export]
impl MeasurementHandle {
    /// Whether this caller may measure `page`: `annotations:create`, and the
    /// page is there.
    pub async fn can_measure(&self, page: PageRef) -> Result<bool, ViewerError> {
        self.cap.call(move |c| open(c)?.can_measure(page_input(page))).await
    }

    /// The page's resolved scale; `ready` for every page of an open document.
    pub async fn page_scale(&self, page: PageRef) -> Result<MeasurementPageScale, ViewerError> {
        self.cap
            .call(move |c| {
                MeasurementPageScale::try_from(&*open(c)?.get_page_scale(page_input(page))?)
            })
            .await
    }

    /// `true` while a scale change is in flight.
    pub async fn is_busy(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.is_busy())).await
    }

    /// The reports of the last scale change.
    pub async fn last_reports(&self) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.list_last_reports().iter().map(ScaleChangeReport::try_from).collect()
            })
            .await
    }

    /// The presets the scale picker offers.
    pub async fn presets(&self) -> Result<Vec<ScalePreset>, ViewerError> {
        self.cap.call(|c| open(c)?.list_presets()).await
    }

    /// The length units `setUnit` takes.
    pub async fn units(&self) -> Result<Vec<String>, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.list_units().into_iter().map(String::from).collect())).await
    }

    /// The area units `setAreaUnit` takes: each length unit squared, then `ha` and `acre`.
    pub async fn area_units(&self) -> Result<Vec<String>, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.list_area_units())).await
    }

    /// A measurement annotation's value in its own scale. `annotation_json`
    /// is the `AnnotationRef` record.
    pub async fn readout(
        &self,
        annotation_json: String,
    ) -> Result<MeasurementReading, ViewerError> {
        self.cap
            .call(move |c| {
                let reference: Value = serde_json::from_str(&annotation_json).map_err(|e| {
                    plugin_error(code::INVALID_INPUT, "measurement", e.to_string(), None, None)
                })?;
                decode_reading(&open(c)?.get_readout(&reference))
            })
            .await
    }

    /// A distance in the page's scale, with no annotation.
    pub async fn measure_distance(
        &self,
        page: PageRef,
        from: Point,
        to: Point,
    ) -> Result<MeasurementReading, ViewerError> {
        self.cap
            .call(move |c| {
                decode_reading(&open(c)?.measure_distance(
                    page_input(page),
                    core_point(from),
                    core_point(to),
                )?)
            })
            .await
    }

    /// A polygon's area in the page's scale, with no annotation. `vertices` are in page space.
    pub async fn measure_area(
        &self,
        page: PageRef,
        vertices: Vec<Point>,
    ) -> Result<MeasurementReading, ViewerError> {
        self.cap
            .call(move |c| {
                let vertices: Vec<_> = vertices.into_iter().map(core_point).collect();
                decode_reading(&open(c)?.measure_area(page_input(page), &vertices)?)
            })
            .await
    }

    /// The pending calibration request: two captured points awaiting a length. Absent when there
    /// isn't one.
    pub async fn calibration_request(
        &self,
    ) -> Result<Option<MeasurementCalibrationRequest>, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.get_calibration_request().map(Into::into))).await
    }

    /// Write `measure` to `pages` and re-measure their dimensions. One
    /// report per page, in page order. Cancelling stops waiting; a page
    /// write already sent still lands.
    pub async fn set_scale(
        &self,
        pages: MeasurementPageTarget,
        measure: PdfMeasurement,
        options: MeasurementScaleChangeOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.set_scale(pages, measure_json(&measure)?, options.into())),
                reports,
            )
            .await?
    }

    /// Derive a scale from a known length and write it.
    pub async fn calibrate(
        &self,
        input: MeasurementCalibrateInput,
        options: MeasurementCalibrateOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let input = CalibrateInput {
                        page: page_input(input.page),
                        from: core_point(input.from),
                        to: core_point(input.to),
                        distance: KnownLength { value: input.value, unit: input.unit },
                    };
                    let options = CalibrateOptions {
                        change: ScaleChangeOptions {
                            signal: None,
                            recalculate: options.recalculate,
                        },
                        apply_to: options.apply_to.map(Into::into),
                    };
                    Ok(open(c)?.calibrate(input, options))
                },
                reports,
            )
            .await?
    }

    /// Show distances on `pages` in `unit`. Fails when a page's scale has a base unit EmbedPDF
    /// doesn't know: calibrate it first.
    pub async fn set_unit(
        &self,
        pages: MeasurementPageTarget,
        unit: String,
        options: MeasurementScaleChangeOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.set_unit(pages, &unit, options.into())),
                reports,
            )
            .await?
    }

    /// Show areas on `pages` in `unit`. Fails when a page's scale has a base unit EmbedPDF doesn't
    /// know: calibrate it first.
    pub async fn set_area_unit(
        &self,
        pages: MeasurementPageTarget,
        unit: String,
        options: MeasurementScaleChangeOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.set_area_unit(pages, &unit, options.into())),
                reports,
            )
            .await?
    }

    /// Show distances and areas on `pages` to `precision`: a power of ten from 1 to 1e9, so 100
    /// shows two decimal places.
    pub async fn set_precision(
        &self,
        pages: MeasurementPageTarget,
        precision: f64,
        options: MeasurementScaleChangeOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.set_precision(pages, precision, options.into())),
                reports,
            )
            .await?
    }

    /// `not-found` for a preset id `presets()` doesn't list.
    pub async fn set_preset(
        &self,
        pages: MeasurementPageTarget,
        preset_id: String,
        options: MeasurementScaleChangeOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.set_preset(pages, &preset_id, options.into())),
                reports,
            )
            .await?
    }

    /// Back to the default scale: EmbedPDF's viewport is removed, another
    /// producer's stays.
    pub async fn clear_scale(
        &self,
        pages: MeasurementPageTarget,
        options: MeasurementScaleChangeOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<Vec<ScaleChangeReport>, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.clear_scale(pages, options.into())),
                reports,
            )
            .await?
    }

    /// Arm the calibrate tool; its two-point capture raises
    /// `CalibrationRequested`.
    pub async fn start_calibration(&self) -> Result<(), ViewerError> {
        self.cap.call(|c| open(c)?.start_calibration()).await
    }

    /// Drop the pending calibration request. Raises `CalibrationDismissed` when there was one.
    pub async fn dismiss_calibration(&self) -> Result<(), ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.dismiss_calibration();
                Ok(())
            })
            .await
    }

    /// Create a measurement annotation through the annotation plugin.
    /// Resolves the new annotation's `AnnotationRef` record.
    pub async fn create_measurement(
        &self,
        input: CreateMeasurementInput,
        cancel: Arc<CancelToken>,
    ) -> Result<String, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let input = CoreCreate {
                        kind: match input.kind {
                            MeasurementKind::Distance => crate::MeasurementKind::Distance,
                            MeasurementKind::Perimeter => crate::MeasurementKind::Perimeter,
                            MeasurementKind::Area => crate::MeasurementKind::Area,
                        },
                        page: page_input(input.page),
                        points: input.points.into_iter().map(core_point).collect(),
                        tool: input.tool,
                    };
                    Ok(open(c)?.create_measurement(input, OperationOptions::default()))
                },
                |created: Value| ref_json(created.get("annotation").and_then(|a| a.get("ref"))),
            )
            .await
    }

    /// Whether this caller may write a page scale and calibrate.
    pub async fn can_calibrate(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.can_calibrate())).await
    }

    /// Resolves at once for a page that is there (its layout carries its
    /// viewports); rejects `not-found` for one that isn't. Kept from 3.0.
    pub async fn ensure_loaded(
        &self,
        page: PageRef,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.ensure_loaded(page_input(page), OperationOptions::default())),
                |()| (),
            )
            .await
    }

    /// Every hook in one registration. Gets `on_end` when the document
    /// closes (at once if it already has). An event that does not decode
    /// is reported through the kernel's report sink, not delivered.
    pub fn subscribe(&self, listener: Arc<dyn MeasurementEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |c| {
            let ending = listener.clone();
            slot.fill_until_end(
                c.lifetime(),
                || {
                    let l = listener.clone();
                    let scale = c.on_scale_changed(move |e| {
                        let report = ScaleChangeReport::try_from(&e.report)?;
                        l.on_event(MeasurementEvent::ScaleChanged {
                            page: ffi_page(e.page),
                            report,
                        });
                        Ok(())
                    });
                    let l = listener.clone();
                    let requested = c.on_calibration_requested(move |e| {
                        l.on_event(MeasurementEvent::CalibrationRequested {
                            request: e.request.clone().into(),
                        });
                        Ok(())
                    });
                    let l = listener.clone();
                    let completed = c.on_calibration_completed(move |e| {
                        l.on_event(MeasurementEvent::CalibrationCompleted {
                            page: ffi_page(e.page),
                        });
                        Ok(())
                    });
                    let l = listener;
                    let dismissed = c.on_calibration_dismissed(move |_| {
                        l.on_event(MeasurementEvent::CalibrationDismissed);
                        Ok(())
                    });
                    epdf_kernel::Unsubscribe::new(move || {
                        for off in [&scale, &requested, &completed, &dismissed] {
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

mod settings;
pub use settings::*;
