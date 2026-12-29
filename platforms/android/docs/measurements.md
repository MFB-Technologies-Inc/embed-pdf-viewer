# Measure on a page

A measurement is a line, a polyline or a polygon that carries a scale and shows its value as a
label. Use `viewer.measurement(document)` to get the [`MeasurementCapability`], and enable
`interaction`, `annotation` and `measurement` in the
[viewer config](plugins.md#build-a-viewer-config). The ready-made reader doesn't add `measurement`
on its own: add it in the `configure` block of `PdfReaderModel`.

[`MeasurementCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-measurement-capability/index.html

## Let people measure

Three tools draw measurements:

| Tool | How the user draws it | What it measures |
| --- | --- | --- |
| `ToolId.DISTANCE` | Drags from one point to the other, then taps where the dimension line should stand | The straight line between them |
| `ToolId.PERIMETER` | Taps each corner | The length along the path. It isn't closed: the way back to the start doesn't count. |
| `ToolId.AREA` | Taps each corner | The area inside |

<!-- sample: Measurements.kt#tools -->
```kotlin
if (viewer.measurement(document).canMeasure(page)) {
    viewer.toolSwitcher(document).activateTool(ToolId.PERIMETER)
}
```

A distance is saved by that second tap. Until then it's only a drawing, and nothing is in the document.
A perimeter or an area goes on until it's finished, so give the user a Done button:

<!-- sample: Measurements.kt#finish -->
```kotlin
viewer.annotations(document).drafts.finishCreationDraft()
```

`finishCreationDraft` returns `null` even when it saved the shape: take the new measurement from
`AnnotationEventCreated`. It doesn't finish a distance. A perimeter with fewer than two corners, or an area
with fewer than three, is dropped. An area that crosses itself isn't saved and stays on the screen;
`drafts.cancel()` drops it.

[Tool defaults](annotations.md#set-tool-defaults-and-build-a-style-panel) set the color and line
width of new measurements, as for any other tool. A measurement is moved, restyled and deleted like any other annotation,
and Acrobat shows the same label.

## Set the scale

The scale belongs to the page. Until you set one, a page uses the default scale from the config,
which is 1:1 in meters: a line as long as a meter on paper reads one meter. That's right for a
sheet drawn at full size and wrong for a floor plan.

A drawing with a stated scale, such as 1:100, takes a preset:

<!-- sample: Measurements.kt#preset -->
```kotlin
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
```

Some PDFs have pages whose units are larger than a point. Presets and calibrations allow for that.

`presets()` lists what you can offer. The built-in ones are `metric-1`, `metric-10`, `metric-20`,
`metric-50`, `metric-100` and `metric-200`, which read in meters, and `imperial-quarter`
(1/4 in = 1 ft) and `imperial-eighth` (1/8 in = 1 ft), which read in feet. For another ratio, add a
preset of your own:

<!-- sample: Measurements.kt#config -->
```kotlin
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
```

`MeasurementDefaultScaleMeasure(measure)` takes a scale of your own as the default.

The page targets are `MeasurementPageTargetPage(page)`, `MeasurementPageTargetPages(pages)` and
`MeasurementPageTargetAll`.

Changing a scale also recalculates every measurement already on those pages, in one step to undo with
the scale itself. Pass `MeasurementScaleChangeOptions(recalculate = false)` to leave them with the
values they have. To measure those again later, set the page's scale once more.

You get one report per page. If its `error` is set, the page has the new scale but nothing on it was
recalculated, because the annotations hadn't loaded yet. Set the scale again once they have. A
`skipped` measurement keeps its old value:

| Reason | Why it was skipped |
| --- | --- |
| `NO_AUTHORITY` | The user may not change it |
| `LOCKED` | It's locked |
| `FOREIGN_MEASURE` | It has a scale from another app that can't be recalculated |
| `UNAVAILABLE` | Its value can't be worked out |

For one page, a scale that can't be written throws. For several, or `MeasurementPageTargetAll` even
in a file of one page, a page whose scale isn't valid gets a `ScaleChangeReportScaleFailed` and the
others go ahead. When the engine refuses the write itself, every page in it gets one.

`clearScale(pages)` takes the scale off again. It removes only a scale set here, not one another app
wrote, so the page goes back to that one if it covers the middle of the page, and otherwise to the
default. The measurements already on the page are recalculated at the default either way. To leave them
as they are, pass `recalculate = false`.

## Calibrate from a known length

A scan or a photo has no scale you can look up. Have the user draw a line over something whose
length they know, such as a door, and type that length:

<!-- sample: Measurements.kt#calibrate -->
```kotlin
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
```

Launch that once for each document: a second collector would ask for the length twice. The Calibrate
button only starts the tool:

<!-- sample: Measurements.kt#start-calibration -->
```kotlin
val measurement = viewer.measurement(document)
if (measurement.canCalibrate()) measurement.startCalibration()
```

The drawn line only marks the two points; it doesn't become an annotation. After it's drawn, the
tool goes back to the pointer. `calibrationRequest()` returns the request that's waiting, for a
dialog you rebuild after a rotation. Points that coincide and a length of 0 or less throw
`invalid-input`. The request is still waiting after that, so you can ask for the length again.

Pages in one file can be drawn at different scales. Apply a calibration to all of them only when you
know they match.

## Change units and precision

These keep the page's scale and change how values read:

<!-- sample: Measurements.kt#units -->
```kotlin
val measurement = viewer.measurement(document)
val here = MeasurementPageTargetPage(page)
measurement.setUnit(here, "cm") // areas become cm²
measurement.setAreaUnit(here, "m2")
measurement.setPrecision(here, 10.0) // 10 is one decimal, 100 is two
```

| | Units |
| --- | --- |
| Length, from `units()` | `pt`, `mm`, `cm`, `m`, `km`, `in`, `ft`, `yd`, `mi` |
| Area, from `areaUnits()` | The square of each, such as `m2`, plus `ha` and `acre` |

They also recalculate every measurement on the page at that one scale. A measurement that was at
another scale, in a region of its own or left behind by `recalculate = false`, gets a new value and not
only a new unit. Pass `MeasurementScaleChangeOptions(recalculate = false)` to change only what's
measured from now on.

Each of these also counts as setting the page's scale, so new measurements in an enlarged detail use the
[page's scale](#scales-already-in-the-file) too, even with `recalculate = false`.

`setPrecision` takes a power of ten. A label shows every digit it asks for, so 3 meters at two
decimals reads `3.00 m`. Setting a scale or calibrating starts over at two decimals, so set the
units and precision afterwards.

Feet and inches take a format of your own, because a value then has two parts:

<!-- sample: Measurements.kt#feet -->
```kotlin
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
```

A whole number of feet usually reads `2 ft 0 in`, one that's exactly whole reads `2 ft`, and a length just short of one
can read `1 ft 12 in`. `setUnit` replaces this format and
`setPrecision` turns its inches into decimals, so set it last.

In a scale, `x` turns page points into the first unit. `distance` and `area` list the units a value is split into, and
each `conversion` counts from the unit before it. `ratio` is only the text people see, such as `1:100`, and no value is
worked out from it. For a badge, show `pageScale(page).measure?.ratio`, and read it again on `MeasurementEventScaleChanged`.

## Read a value

`readout` takes a measurement's ref, its `AnnotationInfo`, or the ref's JSON as
`createMeasurement` returns it.
[Measure a distance](annotations.md#measure-a-distance) shows it for a distance.

`MeasurementReadingValue` has a `label` to show and a `value` to calculate with, in the unit of the
label's first part. For an area, `perimeter` is the label for the length around it.
`MeasurementReadingUnavailable` says why there's no value:

| `reason` | What it means |
| --- | --- |
| `NOT_DIMENSION` | It's an ordinary line or shape, not a measurement |
| `NO_MEASURE` | It carries no scale |
| `FOREIGN_MEASURE` | Its scale is of a kind that can't be calculated, such as a map's |
| `NO_SCALE` | Its scale doesn't say how page points convert |
| `NO_DISTANCE_FORMAT`, `NO_AREA_FORMAT` | Its scale has no unit for this kind of value |
| `INVALID_FORMAT` | A unit in its scale is malformed |
| `INVALID_GEOMETRY` | It has too few points, or an area's edges cross, overlap or enclose nothing |

This shows the value of the selected measurement:

<!-- sample: Measurements.kt#selected-value -->
```kotlin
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
```

## Measure from code

`createMeasurement` draws one in the style of its tool, at the page's scale. A distance takes
exactly two points. Unlike a drawn one, an area that crosses itself is saved, without a value. Check the
corners with `measureArea` first, or delete the area when its readout says `INVALID_GEOMETRY`.

<!-- sample: Measurements.kt#create -->
```kotlin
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
```

To show a value without drawing anything, for instance next to your own crosshair, use
`measureDistance` or `measureArea`:

<!-- sample: Measurements.kt#live -->
```kotlin
val reading = viewer.measurement(document).measureDistance(page, from, to)
val label = (reading as? MeasurementReadingValue)?.readout?.label
```

The label is the one that gets saved if you create the measurement there. There's no such call for a perimeter. Add up the `value` of each segment.

Nor does a call format a number of your own, such as that sum, the way the scale does. Write the text yourself. The
units are in the scale's `distance` and `area` lists, and a `value` is in the first one of its list. For `measureDistance` and
`measureArea` the scale is `pageScale(page).measure`. A measurement on the page has its own, such as
`info.line?.measure`, and that can differ from the page's. So add up only values that are in the same unit.

## Work with labels

The label is the annotation's `contents`, and it's written for you: it follows the points and the
scale, and any text you put there is replaced. A new color, width or flag leaves it alone, so a label another app wrote
stays until the points or the scale change. It keeps its trailing zeros, as in Acrobat. `threads.setText` on a measurement throws
`invalid-input`. To let people comment on one, let them [reply to it](comments.md#reply-and-resolve).

<!-- sample: Measurements.kt#caption -->
```kotlin
viewer.annotations(document).update(
    distance,
    LineAnnotationPatch(
        captionEnabled = true,
        captionPosition = AnnotationCaptionPosition.TOP,
        // The line stands 20 points off the points it measures.
        leader = Nullable.Value(AnnotationLineLeader(length = 20.0, extension = 5.0, offset = 2.0)),
    ),
)
```

| Field | On | What it does |
| --- | --- | --- |
| `captionEnabled` | All | Shows the label |
| `captionPosition` | Distance | `INLINE`, in a gap in the line, or `TOP`, beside it: above a line drawn from left to right, below one drawn from right to left |
| `captionOffset` | Distance | Moves the label along the line and away from it, in points |
| `leader` | Distance | The lines from the measured points: their `length`, how far they run past the line (`extension`) and the gap at the points (`offset`) |
| `captionCenter` | Perimeter, area | Puts the label's middle at a point, or back to `Automatic` |

A positive `leader` length, and a positive `perpendicular` in `captionOffset`, go to the left of the line as
you travel from its start to its end: above a line drawn from left to right. A negative one goes to the other
side. `along` counts from the start toward the end.

A line, polyline or polygon you create yourself has no label shown, no offset and no leader. The measuring tools and
`createMeasurement` turn the label on. `captionOffset = Nullable.Clear` puts a distance's label back in its automatic
place. A label the user placed moves and turns with the whole shape, and stays where it is when single points change.

Perimeters and areas take a `PolylineAnnotationPatch` and a `PolygonAnnotationPatch`. On those,
`captionEnabled = Nullable.Value(false)` hides the label and remembers where it was, while
`Nullable.Clear` removes the label and its place. Without a label they read `null`, and a distance reads `false`.

## Scales already in the file

A scale is saved in the PDF, on the page and in each measurement, so other PDF apps read it too. A
file can also arrive with one. In the PDF, a measurement's `/IT` is `LineDimension`, `PolyLineDimension` or
`PolygonDimension`. `pageScale(page)` answers for every page as soon as the document is open, with the scale and its
`source`:

- `OWNED`: set by this library.
- `FOREIGN`: written by another app.
- `DEFAULT`: nothing was set here and no other scale covers the middle of the page, so the default from
  your config applies.

A page can hold several scales, each for a region, such as a plan with an enlarged detail. Setting
the page's scale recalculates the measurements in all of them.
Until you set one, a measurement the user draws takes the scale of the region its first point is in, the last one in the
page where two overlap.
After that the page's own scale applies everywhere on it, enlarged details included. `pageScale`
returns one of them: the one set here, or else another app's that covers the middle of the page.
There's no call that lists the regions.

One case is different. When another app adds a region after you set the page's scale, new measurements in it
keep using that region's scale, whatever you set later. To put yours on top again, call `clearScale` with
`recalculate = false`, and then set the page's scale.

Map software writes scales in geographic coordinates. Those are kept when you save, but nothing can
be measured with them here: the readout is unavailable with `FOREIGN_MEASURE`, and `setUnit` or
`setPrecision` on such a page throws `not-ready`. Setting a scale of your own works. You can send back the `measure` you
read in a patch, but a new one of such a kind throws `invalid-input`.

A scale from another app can also be in a unit that `units()` doesn't list. On such a page `setUnit` and
`setAreaUnit` throw `operation-failed` until you calibrate it or set a scale.

## Check permissions and progress

| Check | True when |
| --- | --- |
| `canMeasure(page)` | The user may create annotations (`annotations:create`) |
| `canCalibrate()` | The user may change every annotation (`doc.annotate.modify`). Every scale change needs it. |

`isBusy()` is true while a scale change is being written, and `lastReports()` returns the reports of
the last one. `observeEvents()` delivers `MeasurementEventScaleChanged` for each page, with the report the call returns. For a
calibration it delivers `MeasurementEventCalibrationRequested` once the line is drawn, then
`MeasurementEventCalibrationCompleted` or `MeasurementEventCalibrationDismissed`. Starting one sends no
event.
