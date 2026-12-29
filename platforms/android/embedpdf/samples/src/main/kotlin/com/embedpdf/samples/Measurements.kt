package com.embedpdf.samples

import android.util.Log
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import com.embedpdf.AnnotationCaptionPosition
import com.embedpdf.AnnotationEventResynced
import com.embedpdf.AnnotationEventSelectionChanged
import com.embedpdf.AnnotationEventUpdated
import com.embedpdf.AnnotationLineLeader
import com.embedpdf.AnnotationRef
import com.embedpdf.CreateMeasurementInput
import com.embedpdf.DocumentInfo
import com.embedpdf.LineAnnotationPatch
import com.embedpdf.MeasureFraction
import com.embedpdf.MeasurementCalibrateInput
import com.embedpdf.MeasurementCalibrateOptions
import com.embedpdf.MeasurementCalibrationRequest
import com.embedpdf.MeasurementConfig
import com.embedpdf.MeasurementDefaultScaleImperial
import com.embedpdf.MeasurementEventCalibrationRequested
import com.embedpdf.MeasurementKind
import com.embedpdf.MeasurementPageTargetAll
import com.embedpdf.MeasurementPageTargetPage
import com.embedpdf.MeasurementReadingUnavailable
import com.embedpdf.MeasurementReadingValue
import com.embedpdf.MeasurementUnavailable
import com.embedpdf.Nullable
import com.embedpdf.PageRef
import com.embedpdf.PdfException
import com.embedpdf.PdfNumberFormat
import com.embedpdf.PdfViewer
import com.embedpdf.Point
import com.embedpdf.ScaleChangeReportRecalibrated
import com.embedpdf.ScaleChangeReportScaleFailed
import com.embedpdf.ScalePreset
import com.embedpdf.ToolId
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.annotations
import com.embedpdf.measurement
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.toolSwitcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

// Measurements: drawing them, setting a page's scale and reading values.

/** Measures in feet by default and offers an extra scale. */
fun measuringConfig(): ViewerConfig {
    // region config
    val config = ViewerConfigBuilder()
        .interaction()
        .annotation()
        .measurement(
            MeasurementConfig(
                // What a page without a scale of its own measures at: 1:1 in feet.
                defaultScale = MeasurementDefaultScaleImperial,
                // This list replaces the built-in presets. 1 mm on paper is 25 mm in the building.
                presets = listOf(
                    ScalePreset(id = "detail-25", label = "1:25", paper = 1.0, real = 25.0, unit = "mm"),
                ),
            ),
        )
        .build()
    // endregion
    return config
}

/** Starts a perimeter, and finishes it from a Done button. */
suspend fun drawAPerimeter(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region tools
    if (viewer.measurement(document).canMeasure(page)) {
        viewer.toolSwitcher(document).activateTool(ToolId.PERIMETER)
    }
    // endregion
}

/** Ends the measurement being drawn at its last corner. */
suspend fun finishThePerimeter(viewer: PdfViewer, document: DocumentInfo) {
    // region finish
    viewer.annotations(document).drafts.finishCreationDraft()
    // endregion
}

/** Puts one scale on every page and says what didn't follow. */
suspend fun setOneScale(viewer: PdfViewer, document: DocumentInfo) {
    // region preset
    val measurement = viewer.measurement(document)
    for (report in measurement.setPreset(MeasurementPageTargetAll, "metric-100")) {
        when (report) {
            is ScaleChangeReportRecalibrated -> {
                val change = report.report
                val problem = change.error
                if (problem != null) {
                    println("nothing was recalculated: ${problem.detail}")
                } else {
                    println("${change.updatedJson.size} measurements follow the new scale")
                }
                // Locked, somebody else's, or measured at a scale this can't compute.
                change.skipped.forEach { println("kept its old value: ${it.reason}") }
            }
            is ScaleChangeReportScaleFailed -> println("no scale on this page: ${report.error.detail}")
        }
    }
    // endregion
}

/** Answers each line the user draws with a scale. Launch it once for each document. */
fun CoroutineScope.calibrateFromALine(
    viewer: PdfViewer,
    document: DocumentInfo,
    askForMetres: suspend (MeasurementCalibrationRequest) -> Double?,
    onError: (String) -> Unit,
): Job =
    // region calibrate
    launch {
        val measurement = viewer.measurement(document)
        measurement.observeEvents().collect { event ->
            if (event !is MeasurementEventCalibrationRequested) return@collect
            val request = event.request
            try {
                val metres = askForMetres(request)
                if (metres == null) {
                    measurement.dismissCalibration()
                    return@collect
                }
                val reports = measurement.calibrate(
                    MeasurementCalibrateInput(request.page, request.from, request.to, metres, "m"),
                    // Leave this out to change only the page the line is on.
                    MeasurementCalibrateOptions(applyTo = MeasurementPageTargetAll),
                )
                // With MeasurementPageTargetAll, a page that fails is reported and not thrown.
                reports.filterIsInstance<ScaleChangeReportScaleFailed>().firstOrNull()
                    ?.let { onError(it.error.detail) }
            } catch (e: PdfException) {
                onError(e.detail) // a length of 0, say, or the document closed
            }
        }
    }
    // endregion

/** Lets the user draw the line: call it from a Calibrate button. */
suspend fun startCalibrating(viewer: PdfViewer, document: DocumentInfo) {
    // region start-calibration
    val measurement = viewer.measurement(document)
    if (measurement.canCalibrate()) measurement.startCalibration()
    // endregion
}

/** Shows centimetres, with areas in square metres, to one decimal. */
suspend fun changeTheUnits(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region units
    val measurement = viewer.measurement(document)
    val here = MeasurementPageTargetPage(page)
    measurement.setUnit(here, "cm") // areas become cm²
    measurement.setAreaUnit(here, "m2")
    measurement.setPrecision(here, 10.0) // 10 is one decimal, 100 is two
    // endregion
}

/** Sets a quarter-inch scale that reads in feet, inches and sixteenths. */
suspend fun measureInFeetAndInches(viewer: PdfViewer, document: DocumentInfo, page: PageRef) {
    // region feet
    val measurement = viewer.measurement(document)
    val here = MeasurementPageTargetPage(page)
    // 1/4 in = 1 ft. The preset works out how many feet one point on the page is.
    measurement.setPreset(here, "imperial-quarter")
    val scale = measurement.pageScale(page).measure ?: return
    measurement.setScale(
        here,
        scale.copy(
            // Whole feet first, then what's left in inches, to the nearest 1/16.
            distance = listOf(
                PdfNumberFormat(unit = "ft", conversion = 1.0),
                PdfNumberFormat(
                    unit = "in",
                    conversion = 12.0,
                    fraction = MeasureFraction.FRACTION,
                    precision = 16.0,
                ),
            ),
        ),
    )
    // endregion
}

/** Draws a room's outline as an area measurement and reads it back. */
suspend fun measureARoom(viewer: PdfViewer, document: DocumentInfo, page: PageRef, corners: List<Point>): String? {
    // region create
    val measurement = viewer.measurement(document)
    val room = measurement.createMeasurement(
        CreateMeasurementInput(kind = MeasurementKind.AREA, page = page, points = corners),
    )
    val label = when (val reading = measurement.readout(room)) {
        // Such as "12.50 m²", with the outline's length beside it.
        is MeasurementReadingValue -> "${reading.readout.label}, around: ${reading.readout.perimeter}"
        is MeasurementReadingUnavailable -> when (reading.reason) {
            MeasurementUnavailable.INVALID_GEOMETRY -> "The outline crosses itself"
            else -> null
        }
    }
    // endregion
    return label
}

/** The distance between two points, without drawing anything. */
suspend fun distanceSoFar(viewer: PdfViewer, document: DocumentInfo, page: PageRef, from: Point, to: Point): String? {
    // region live
    val reading = viewer.measurement(document).measureDistance(page, from, to)
    val label = (reading as? MeasurementReadingValue)?.readout?.label
    // endregion
    return label
}

/** Moves a distance's label off the line, and the line off what it measures. */
suspend fun moveTheCaption(viewer: PdfViewer, document: DocumentInfo, distance: AnnotationRef) {
    // region caption
    viewer.annotations(document).update(
        distance,
        LineAnnotationPatch(
            captionEnabled = true,
            captionPosition = AnnotationCaptionPosition.TOP,
            // The line stands 20 points off the points it measures.
            leader = Nullable.Value(AnnotationLineLeader(length = 20.0, extension = 5.0, offset = 2.0)),
        ),
    )
    // endregion
}

/** The value of the selected measurement, kept right while people edit. */
// region selected-value
@Composable
fun SelectedValue(session: PdfReaderModel.Session) {
    val label by produceState<String?>(null, session) {
        try {
            val annotations = session.viewer.annotations(session.document)
            val measurement = session.viewer.measurement(session.document)
            suspend fun read() {
                val reading = annotations.selection.refs().singleOrNull()?.let { measurement.readout(it) }
                value = (reading as? MeasurementReadingValue)?.readout?.label
            }
            coroutineScope {
                launch(start = CoroutineStart.UNDISPATCHED) {
                    annotations.observeEvents().collect { event ->
                        when (event) {
                            // A new scale updates the measurements too, so it needs no event of its own.
                            is AnnotationEventSelectionChanged, is AnnotationEventUpdated, is AnnotationEventResynced -> read()
                            else -> Unit
                        }
                    }
                }
                read()
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail)
        }
    }
    Text(label ?: "Select a measurement")
}
// endregion
