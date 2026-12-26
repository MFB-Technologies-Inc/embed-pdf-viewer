package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_measurement.MeasurementEventListener
import uniffi.epdf_plugin_measurement.MeasurementHandle

// `PdfMeasurement`, `PdfNumberFormat`, `MeasureOrigin`, `MeasureFraction` and
// `MeasureLabelPosition` are in AnnotationSharedMembers.kt, beside the
// annotation wire that writes them.

/**
 * The measurement plugin's settings as they stand, every field filled in: `defaultScale` and
 * `presets`. They are shared by every document the viewer opens.
 */
public typealias MeasurementSettings = uniffi.epdf_plugin_measurement.MeasurementSettings

/**
 * The measurement plugin's registration in `ViewerConfig`, and the patch
 * [MeasurementCapability.updateSettings] takes. A `null` `defaultScale` is metric; a `null`
 * `presets` is the built-in picker (metric 1:1 to 1:200, imperial 1/4 in and 1/8 in to the foot).
 */
public typealias MeasurementConfig = uniffi.epdf_plugin_measurement.MeasurementConfig
/**
 * The scale a page measures in when none is set on it and no viewport in the file covers its middle:
 * [MeasurementDefaultScaleMetric], [MeasurementDefaultScaleImperial], or [MeasurementDefaultScaleMeasure] with a scale of your own.
 */
public typealias MeasurementDefaultScale = uniffi.epdf_plugin_measurement.MeasurementDefaultScale
/** The built-in metric default scale. */
public typealias MeasurementDefaultScaleMetric = uniffi.epdf_plugin_measurement.MeasurementDefaultScale.Metric
/** The built-in imperial default scale. */
public typealias MeasurementDefaultScaleImperial = uniffi.epdf_plugin_measurement.MeasurementDefaultScale.Imperial
/** A default scale of your own, as a [PdfMeasurement] in `measure`. */
public typealias MeasurementDefaultScaleMeasure = uniffi.epdf_plugin_measurement.MeasurementDefaultScale.Measure
/**
 * A scale the picker offers, as [MeasurementCapability.setPreset] applies it.
 *
 * `paper` and `real` are the ratio (1 and 100 for 1:100; 1 and 48 for 1/4 in to the foot), `unit`
 * the unit readouts are written in, and `label` what the picker shows.
 */
public typealias ScalePreset = uniffi.epdf_plugin_measurement.ScalePreset
/**
 * Options for a scale change. `recalculate` re-measures the measurement annotations on the changed
 * pages; `null` is `true`.
 */
public typealias MeasurementScaleChangeOptions = uniffi.epdf_plugin_measurement.MeasurementScaleChangeOptions
/**
 * The pages a scale change writes: [MeasurementPageTargetPage], [MeasurementPageTargetPages] or
 * [MeasurementPageTargetAll].
 *
 * A page that isn't in the document refuses the whole call with [PdfException.Code.NOT_FOUND].
 */
public typealias MeasurementPageTarget = uniffi.epdf_plugin_measurement.MeasurementPageTarget
/** A scale change to one `page`. */
public typealias MeasurementPageTargetPage = uniffi.epdf_plugin_measurement.MeasurementPageTarget.Page
/** A scale change to each of `pages`. */
public typealias MeasurementPageTargetPages = uniffi.epdf_plugin_measurement.MeasurementPageTarget.Pages
/** A scale change to every page of the document. */
public typealias MeasurementPageTargetAll = uniffi.epdf_plugin_measurement.MeasurementPageTarget.All
/**
 * A page's resolved scale.
 *
 * `measure` is `null` for a page that isn't in the document. `source` says whose scale it is.
 * `persistent` is `true` when the engine writes scales into the document; when `false`, a scale
 * change lasts only for the session. `error` is always `null`: a page's viewports come with its
 * layout, so there's no separate read to fail.
 */
public typealias MeasurementPageScale = uniffi.epdf_plugin_measurement.MeasurementPageScale
/**
 * Whose scale a page measures in: `OWNED` (a viewport EmbedPDF wrote), `FOREIGN` (another
 * producer's viewport), or `DEFAULT` (none set here, and no viewport covers the middle of the page, so
 * the configured default scale).
 */
public typealias MeasurementScaleSource = uniffi.epdf_plugin_measurement.MeasurementScaleSource
/**
 * An engine error carried inside a result rather than thrown: `code` is the engine's code, such as
 * `Unknown`, which doesn't match a [PdfException.Code], and `detail` its message.
 */
public typealias MeasurementErrorInfo = uniffi.epdf_plugin_measurement.MeasurementErrorInfo
/**
 * A measured value: [MeasurementReadingValue], or [MeasurementReadingUnavailable] with the reason
 * there is none.
 */
public typealias MeasurementReading = uniffi.epdf_plugin_measurement.MeasurementReading
/** A reading that has a value, in `readout`. */
public typealias MeasurementReadingValue = uniffi.epdf_plugin_measurement.MeasurementReading.Value
/** A reading with no value, and the `reason`. */
public typealias MeasurementReadingUnavailable = uniffi.epdf_plugin_measurement.MeasurementReading.Unavailable
/**
 * A measured value and its label.
 *
 * `value` is in the first format's unit, and `label` is the value written by the scale's formats,
 * such as `12.5 m`. `perimeter` is the label of an area's perimeter, when the scale has a distance
 * format.
 */
public typealias MeasurementReadout = uniffi.epdf_plugin_measurement.MeasurementReadout
/** What a readout measures: a line's `DISTANCE`, a polyline's `PERIMETER`, or a polygon's `AREA`. */
public typealias MeasurementReadoutKind = uniffi.epdf_plugin_measurement.MeasurementReadoutKind
/**
 * Why there's no readout.
 *
 * `NOT_DIMENSION`: not a measurement annotation (also the answer for an annotation that isn't
 * there). `NO_MEASURE`: it carries no scale. `FOREIGN_MEASURE`: its scale isn't rectilinear.
 * `NO_SCALE`: the scale's `x` conversion (or, with a `y` list, the `y` conversion times `cyx`)
 * isn't a positive number. `NO_DISTANCE_FORMAT` and `NO_AREA_FORMAT`: the scale has no format for
 * this kind. `INVALID_FORMAT`: a format can't be written. `INVALID_GEOMETRY`: too few points, a
 * point that isn't finite, or a polygon whose edges cross, touch or enclose nothing.
 */
public typealias MeasurementUnavailable = uniffi.epdf_plugin_measurement.MeasurementUnavailable
/**
 * Two page points the calibrate tool captured, waiting for the real length between them.
 *
 * `from` and `to` are in page space (points from the top-left, y down); `userSpaceLength` is the
 * distance between them in PDF user units. Pass the points to [MeasurementCapability.calibrate]
 * with the length the person enters.
 */
public typealias MeasurementCalibrationRequest = uniffi.epdf_plugin_measurement.MeasurementCalibrationRequest
/**
 * A known length to calibrate from: two page-space points on `page`, and the real distance between
 * them, `value` in `unit` (one of [MeasurementCapability.units]).
 */
public typealias MeasurementCalibrateInput = uniffi.epdf_plugin_measurement.MeasurementCalibrateInput
/**
 * Options for [MeasurementCapability.calibrate]. `recalculate` re-measures the pages' measurement
 * annotations (`null` is `true`), and `applyTo` writes the scale to other pages as well (`null` is
 * the input's page only).
 */
public typealias MeasurementCalibrateOptions = uniffi.epdf_plugin_measurement.MeasurementCalibrateOptions
/**
 * The measurement annotation [MeasurementCapability.createMeasurement] makes: a `DISTANCE` line, a
 * `PERIMETER` polyline, or an `AREA` polygon.
 */
public typealias MeasurementKind = uniffi.epdf_plugin_measurement.MeasurementKind
/**
 * A measurement annotation to create: its `kind`, its `page`, and its page-space `points`, two for
 * a distance and the vertices otherwise. `tool` names the authoring tool whose defaults apply;
 * `null` is the kind's own tool.
 */
public typealias CreateMeasurementInput = uniffi.epdf_plugin_measurement.CreateMeasurementInput
/**
 * What a scale change did to one page: [ScaleChangeReportRecalibrated] when the scale was written,
 * or [ScaleChangeReportScaleFailed] when it wasn't and nothing on the page was re-measured.
 */
public typealias ScaleChangeReport = uniffi.epdf_plugin_measurement.ScaleChangeReport
/** A page whose scale was written, with its re-measurement in `report`. */
public typealias ScaleChangeReportRecalibrated = uniffi.epdf_plugin_measurement.ScaleChangeReport.Recalibrated
/** A `page` whose scale wasn't written, with the `error`. */
public typealias ScaleChangeReportScaleFailed = uniffi.epdf_plugin_measurement.ScaleChangeReport.ScaleFailed
/**
 * One page's re-measurement after its scale changed.
 *
 * `scale` is the scale that was written, or the default after a clear. A cleared page can measure in
 * another app's scale from the file instead: [MeasurementCapability.pageScale] has the one in use.
 * `updatedJson` is the `AnnotationRef` records of
 * the annotations re-measured, and `skipped` and `failed` are the ones that weren't. `error` is set,
 * and nothing is re-measured, when the document's annotations aren't loaded.
 */
public typealias ScaleRecalibration = uniffi.epdf_plugin_measurement.ScaleRecalibration
/**
 * A measurement annotation a scale change left alone, and why. `annotationJson` is its
 * `AnnotationRef` record.
 */
public typealias ScaleSkippedAnnotation = uniffi.epdf_plugin_measurement.ScaleSkippedAnnotation
/**
 * Why a scale change left a measurement annotation alone.
 *
 * `NO_AUTHORITY`: the session may not update it. `LOCKED`: it's locked, read-only, or its contents
 * are locked. `FOREIGN_MEASURE`: it carries a scale that isn't rectilinear. `UNAVAILABLE`: the new
 * scale gives it no readout.
 */
public typealias ScaleSkipReason = uniffi.epdf_plugin_measurement.ScaleSkipReason
/**
 * A measurement annotation whose re-measurement failed, with the error. `annotationJson` is its
 * `AnnotationRef` record.
 */
public typealias ScaleFailedAnnotation = uniffi.epdf_plugin_measurement.ScaleFailedAnnotation
/**
 * What [MeasurementCapability.observeEvents] delivers.
 *
 * [MeasurementEventScaleChanged] comes once for each page a scale change rewrote.
 * [MeasurementEventCalibrationRequested] comes when the calibrate tool has captured two points;
 * [MeasurementEventCalibrationCompleted] when [MeasurementCapability.calibrate] has written its
 * scale; [MeasurementEventCalibrationDismissed] when [MeasurementCapability.dismissCalibration]
 * drops a pending request. [MeasurementCapability.startCalibration] drops one without an event.
 */
public typealias MeasurementEvent = uniffi.epdf_plugin_measurement.MeasurementEvent
/** A scale change rewrote `page`, with its `report`. */
public typealias MeasurementEventScaleChanged = uniffi.epdf_plugin_measurement.MeasurementEvent.ScaleChanged
/** The calibrate tool captured two points, in `request`. */
public typealias MeasurementEventCalibrationRequested = uniffi.epdf_plugin_measurement.MeasurementEvent.CalibrationRequested
/** [MeasurementCapability.calibrate] wrote its scale; `page` is the input's page. */
public typealias MeasurementEventCalibrationCompleted = uniffi.epdf_plugin_measurement.MeasurementEvent.CalibrationCompleted
/** [MeasurementCapability.dismissCalibration] dropped a pending request. */
public typealias MeasurementEventCalibrationDismissed = uniffi.epdf_plugin_measurement.MeasurementEvent.CalibrationDismissed

/**
 * A document's page scales, calibration and measurement readouts. Get one
 * with [PdfViewer.measurement]; the viewer needs
 * `ViewerConfig(interaction = true, annotation = "", measurement = MeasurementConfig())`.
 * It keeps the viewer alive. Operations that need the document fail with
 * `instance-closed` after it closes. [observeEvents] completes.
 *
 * A scale change, calibration or created measurement that started lands even
 * when the caller is cancelled, and the caller then sees its cancellation
 * rather than the reports (see the
 * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)). Read
 * [pageScale] again after a cancelled one.
 * @sample com.embedpdf.samples.measureADistance
 */
public class MeasurementCapability internal constructor(
    private val handle: MeasurementHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): MeasurementSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. A `null` field leaves that setting as it is. */
    public suspend fun updateSettings(patch: MeasurementConfig) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Whether the session may measure on a page: it holds `annotations:create` and the page is in
     * the document.
     *
     * @param page the page to measure on.
     * @return `false` without the permission or for a page that isn't there.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canMeasure(page: PageRef): Boolean = viewer.call { handle.canMeasure(page) }

    /**
     * The page's resolved scale. `ready` is true for a page in the document
     * because its layout already carries its viewports.
     */
    public suspend fun pageScale(page: PageRef): MeasurementPageScale = viewer.call { handle.pageScale(page) }

    /**
     * Whether a scale change, from any of the set, clear or calibrate calls, is still running.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isBusy(): Boolean = viewer.call { handle.isBusy() }

    /**
     * The reports the last scale change returned, one per page, in the order it returned them; empty
     * before the first. A change that throws leaves them as they were.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun lastReports(): List<ScaleChangeReport> = viewer.call { handle.lastReports() }

    /**
     * The scales the picker offers: the `presets` setting, or the built-in list when the
     * registration left it `null`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun presets(): List<ScalePreset> = viewer.call { handle.presets() }

    /**
     * The distance units a scale can be written in: `pt`, `mm`, `cm`, `m`, `km`, `in`, `ft`, `yd`
     * and `mi`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun units(): List<String> = viewer.call { handle.units() }

    /**
     * The area units a scale can be written in: each of [units] squared (`m2`, `ft2`), then `ha`
     * and `acre`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun areaUnits(): List<String> = viewer.call { handle.areaUnits() }

    /**
     * A measurement annotation's value in its own scale. [annotationJson] is
     * the engine's `AnnotationRef` record, as [createMeasurement] returns it.
     */
    public suspend fun readout(annotationJson: String): MeasurementReading = viewer.call { handle.readout(annotationJson) }

    /**
     * A measurement annotation's value in its own scale, from the
     * annotation's ref: the one [AnnotationCapability.create] returns, or an
     * [AnnotationInfo.annotationRef]. The engine reads nothing else of the
     * annotation from the caller.
     */
    public suspend fun readout(ref: AnnotationRef): MeasurementReading =
        readout(AnnotationWire.annotation(ref).toString())

    /** A measurement annotation's value in its own scale, from the annotation as [AnnotationCapability] reads it. */
    public suspend fun readout(annotation: AnnotationInfo): MeasurementReading = readout(annotation.annotationRef)

    /**
     * The distance between two points in the page's scale, without making an annotation.
     *
     * @param page the page whose scale converts the distance.
     * @param from one end, in page space (points from the top-left, y down).
     * @param to the other end, in page space.
     * @return a [uniffi.epdf_plugin_measurement.MeasurementReadoutKind.DISTANCE] readout, or
     *   [MeasurementReadingUnavailable] when the page's scale can't measure. A page that isn't in the
     *   document has no scale, so its answer is
     *   [uniffi.epdf_plugin_measurement.MeasurementUnavailable.NO_MEASURE].
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun measureDistance(page: PageRef, from: Point, to: Point): MeasurementReading =
        viewer.call { handle.measureDistance(page, from, to) }

    /**
     * The area of a polygon in the page's scale, without making an annotation.
     *
     * @param page the page whose scale converts the area.
     * @param vertices the polygon's corners in page space (points from the top-left, y down), at
     *   least three. The polygon closes itself.
     * @return a [uniffi.epdf_plugin_measurement.MeasurementReadoutKind.AREA] readout, with the
     *   perimeter when the scale has a distance format, or [MeasurementReadingUnavailable] when the
     *   page's scale can't measure or the polygon's edges cross, touch or enclose nothing.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun measureArea(page: PageRef, vertices: List<Point>): MeasurementReading =
        viewer.call { handle.measureArea(page, vertices) }

    /**
     * The points the calibrate tool captured and is waiting on, or `null` when no calibration is
     * pending.
     *
     * [startCalibration] arms the tool. Once a person has drawn the known length, the request is
     * pending until a [calibrate] for its page returns, or [dismissCalibration] drops it. Over several
     * pages [calibrate] returns even when pages failed, so read its reports.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun calibrationRequest(): MeasurementCalibrationRequest? = viewer.call { handle.calibrationRequest() }

    /**
     * One report per page.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without
     *   `doc.annotate.modify`, [PdfException.Code.NOT_FOUND] for a page that isn't in the document,
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes. For an explicit
     *   target that resolves to one page, [PdfException.Code.INVALID_INPUT] means the engine can't write the
     *   measure. The call can also throw the write's own error. [MeasurementPageTargetAll],
     *   including on a one-page document, and targets spanning several pages report page failures
     *   as [ScaleChangeReportScaleFailed].
     */
    public suspend fun setScale(
        pages: MeasurementPageTarget,
        measure: PdfMeasurement,
        options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions(),
    ): List<ScaleChangeReport> = viewer.callCancellable { token -> handle.setScale(pages, measure, options, token) }

    /**
     * Derives a scale from a known length and writes it.
     *
     * The scale makes the distance between `input.from` and `input.to` read as `input.value` in
     * `input.unit`. It goes to the input's page, or to `options.applyTo`, as [setScale] writes a
     * scale. A pending [calibrationRequest] on the input's page is cleared, and [observeEvents]
     * delivers [MeasurementEventCalibrationCompleted].
     *
     * @param input the two page points and the real length between them.
     * @param options whether to re-measure, and which pages take the scale.
     * @return one report per page, in the order you gave the pages, or in page order for all of them.
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] for points that coincide or a
     *   length that isn't positive, [PdfException.Code.NOT_FOUND] for a page that isn't in the
     *   document, [PdfException.Code.PERMISSION_DENIED] without `doc.annotate.modify`,
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes, or the write's own error
     *   for a single-page target. [MeasurementPageTargetAll] and targets spanning several pages
     *   report page failures as [ScaleChangeReportScaleFailed].
     */
    public suspend fun calibrate(
        input: MeasurementCalibrateInput,
        options: MeasurementCalibrateOptions = MeasurementCalibrateOptions(),
    ): List<ScaleChangeReport> = viewer.callCancellable { token -> handle.calibrate(input, options, token) }

    /**
     * Writes the pages' distances in another unit, and their areas in its square, keeping each
     * page's scale and precision.
     *
     * @param pages the pages to change; a page that isn't in the document throws
     *   [PdfException.Code.NOT_FOUND] before any page is written, even in a list.
     * @param unit one of [units].
     * @param options whether to re-measure the pages' annotations.
     * @return one report per page, in the order you gave the pages, or in page order for all of them.
     * @throws PdfException with [PdfException.Code.NOT_READY] when a page has no rectilinear scale
     *   yet, [PdfException.Code.OPERATION_FAILED] when its scale's base unit isn't one of [units]
     *   (calibrate the page first), and the other errors [setScale] throws. With more than one page, or
     *   [MeasurementPageTargetAll], a page that fails is reported as [ScaleChangeReportScaleFailed]
     *   instead.
     */
    public suspend fun setUnit(
        pages: MeasurementPageTarget,
        unit: String,
        options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions(),
    ): List<ScaleChangeReport> = viewer.callCancellable { token -> handle.setUnit(pages, unit, options, token) }

    /**
     * Writes the pages' areas in another unit, keeping their distance formats.
     *
     * @param pages the pages to change; a page that isn't in the document throws
     *   [PdfException.Code.NOT_FOUND] before any page is written, even in a list.
     * @param unit one of [areaUnits].
     * @param options whether to re-measure the pages' annotations.
     * @return one report per page, in the order you gave the pages, or in page order for all of them.
     * @throws PdfException with [PdfException.Code.NOT_READY] when a page has no rectilinear scale
     *   yet, [PdfException.Code.OPERATION_FAILED] when its scale's base unit isn't one of [units]
     *   (calibrate the page first), and the other errors [setScale] throws. With more than one page, or
     *   [MeasurementPageTargetAll], a page that fails is reported as [ScaleChangeReportScaleFailed]
     *   instead.
     */
    public suspend fun setAreaUnit(
        pages: MeasurementPageTarget,
        unit: String,
        options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions(),
    ): List<ScaleChangeReport> = viewer.callCancellable { token -> handle.setAreaUnit(pages, unit, options, token) }

    /**
     * Sets how many decimals the pages' distances and areas show.
     *
     * The last distance format and the last area format become decimals at [precision].
     *
     * @param pages the pages to change; a page that isn't in the document throws
     *   [PdfException.Code.NOT_FOUND] before any page is written, even in a list.
     * @param precision a power of ten from 1 to 1e9: 100 shows two decimals.
     * @param options whether to re-measure the pages' annotations.
     * @return one report per page, in the order you gave the pages, or in page order for all of them.
     * @throws PdfException with [PdfException.Code.NOT_READY] when a page has no rectilinear scale
     *   yet, [PdfException.Code.OPERATION_FAILED] for a precision that isn't a power of ten in range,
     *   and the other errors [setScale] throws. With more than one page, or
     *   [MeasurementPageTargetAll], a page that fails is reported as [ScaleChangeReportScaleFailed]
     *   instead.
     */
    public suspend fun setPrecision(
        pages: MeasurementPageTarget,
        precision: Double,
        options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions(),
    ): List<ScaleChangeReport> = viewer.callCancellable { token -> handle.setPrecision(pages, precision, options, token) }

    /**
     * Writes one of the [presets] to the pages, converted for each page's user unit.
     *
     * @param pages the pages to change; a page that isn't in the document throws
     *   [PdfException.Code.NOT_FOUND] before any page is written, even in a list.
     * @param presetId a [ScalePreset]'s `id`, such as `metric-100`.
     * @param options whether to re-measure the pages' annotations.
     * @return one report per page, in the order you gave the pages, or in page order for all of them.
     * @throws PdfException with [PdfException.Code.NOT_FOUND] for an unknown preset id, and the
     *   errors [setScale] throws.
     */
    public suspend fun setPreset(
        pages: MeasurementPageTarget,
        presetId: String,
        options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions(),
    ): List<ScaleChangeReport> = viewer.callCancellable { token -> handle.setPreset(pages, presetId, options, token) }

    /** Removes EmbedPDF's scale; another producer's stays. */
    public suspend fun clearScale(
        pages: MeasurementPageTarget,
        options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions(),
    ): List<ScaleChangeReport> = viewer.callCancellable { token -> handle.clearScale(pages, options, token) }

    /**
     * Arms the calibrate tool, dropping any pending request.
     *
     * A person then draws the known length. The tool hands back to the pointer, and
     * [calibrationRequest] and [observeEvents] (as [MeasurementEventCalibrationRequested]) carry
     * the two points.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without
     *   `doc.annotate.modify`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun startCalibration() {
        viewer.call { handle.startCalibration() }
    }

    /**
     * Drops the pending calibration request. [observeEvents] delivers
     * [MeasurementEventCalibrationDismissed] when there was one; otherwise nothing happens.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun dismissCalibration() {
        viewer.call { handle.dismissCalibration() }
    }

    /**
     * Creates a measurement annotation through the annotation plugin, and
     * returns the new annotation's `AnnotationRef` record as the engine's
     * JSON. The page's layout supplies its scale.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `annotations:create`,
     *   [PdfException.Code.NOT_FOUND] for a page outside the document,
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed,
     *   or the annotation plugin's error if creation fails.
     */
    public suspend fun createMeasurement(input: CreateMeasurementInput): String =
        viewer.callCancellable { token -> handle.createMeasurement(input, token) }

    /**
     * Whether the session may change a scale: it holds `doc.annotate.modify`. Every set, clear and
     * calibrate call, and [startCalibration], needs it.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canCalibrate(): Boolean = viewer.call { handle.canCalibrate() }

    /**
     * Checks that [page] belongs to the document. The page's layout already
     * supplies its viewports, so this returns without loading anything.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] for an unknown page or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun ensureLoaded(page: PageRef) {
        viewer.callCancellable { token -> handle.ensureLoaded(page, token) }
    }

    /**
     * Scale changes and calibration requests, completions and dismissals.
     * Completes when the document closes (at once if it already has) or the
     * viewer is destroyed. Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<MeasurementEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : MeasurementEventListener {
                override fun onEvent(event: MeasurementEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The measurement capability for [document]. Throws `unsupported` when the
 * viewer was built without the measurement plugin, whatever the document's
 * state.
 */
public suspend fun PdfViewer.measurement(document: DocumentInfo): MeasurementCapability =
    MeasurementCapability(call { host.measurement(document.id) }, this)
