# Measurements

Measure distances, perimeters and areas on a page, in the real units of the drawing.

A measurement is an annotation: a line, a polyline or a polygon that carries a scale and a dimension
`intent`, with its value as its text. ``MeasurementCapability`` keeps each page's scale and works out the values. Its plugin needs
interaction and annotation.

Try this on a copy of a drawing at 1:100. Setting the scale can change existing labels.
The example stops if a measurement couldn't be recalculated.

@Snippet(path: "EmbedPDF/Snippets/Measurements/SetAScaleAndMeasure")

For the reader, install the plugin with
`PDFReaderModel(configure: { $0.measurement(MeasurementConfig()) })`. Without it, hide
`.distance`, `.perimeter`, `.area` and `.calibrate`. The tools in <doc:AnnotationTools>
can still pass `canUseTool(_:)`, but drawing won't create a measurement or request a length.

For a distance, drag between the two points, then tap to place the dimension line and set the
leader length. For a perimeter or area, tap each corner. Provide a Done button in `EmbedPDFUI`.

A measurement is selected, moved and restyled like any other annotation, and other PDF apps show it with its label.
``MeasurementCapability/createMeasurement(_:)`` uses the page's scale and the defaults of the measuring tool of that kind,
such as its line, endings and leader, or of the `tool` you name. A perimeter measures the path you give and doesn't close
it. Repeat the first point to count the last side.

Check an area's vertices with `measureArea(on:vertices:)` before you create it. A path that crosses
itself or doubles back along an edge, say from (0, 0) to (80, 0) and back to (40, 0) before
turning, has no valid area. The tool leaves the draft for you to correct or dismiss. From code you
can still save the polygon without a value.

Creation returns the new annotation's reference as JSON text. Pass it straight to
`readout(annotationJSON:)`. To edit or delete the annotation, get its typed `annotationRef`
from the annotation's `.created` event or find it in `annotations.list()`.

## Set the scale

Each page has its own scale. A page without one measures in the default, 1:1 in metres, which is the size
on paper. `defaultScale` in ``MeasurementConfig`` changes that: `.metric`, `.imperial` for 1:1 in feet, or
`.measure(measure:)` with a ``PdfMeasurement`` of your own. For drawings in feet, build the viewer with
`measurement(MeasurementConfig(defaultScale: .imperial))`.

| Call | Use it when |
|---|---|
| ``MeasurementCapability/setPreset(_:presetId:options:)`` | the drawing states a ratio, such as 1:100 |
| ``MeasurementCapability/calibrate(_:options:)`` | you know the length of something on the page |
| ``MeasurementCapability/setScale(_:measure:options:)`` | you need formats of your own, such as feet and inches |
| ``MeasurementCapability/clearScale(_:options:)`` | the page should go back to its own or the default scale |

Target `.page(page:)`, `.pages(pages:)` or `.all`. For calibration, pass that target in `applyTo`.
For the other calls, it's the first argument. ``MeasurementCapability/presets()`` lists
`metric-1`, `metric-10`, `metric-20`, `metric-50`, `metric-100`, `metric-200`, `imperial-quarter`
(1/4 in = 1 ft) and `imperial-eighth`. Your own list replaces those.
Express `paper` and `real` in the same unit. For a quarter inch to a foot, use 1 and 48.
The `unit` sets what you read on the label, such as `ft`.

```swift
try await measurement.updateSettings(
  MeasurementConfig(presets: [ScalePreset(id: "site", label: "1:500", paper: 1, real: 500, unit: "m")]))
```

Calibration uses the page where you measured the line. Use `MeasurementCalibrateOptions(applyTo: .all)`
only if every sheet has the same scale per page point. Presets account for each page's user unit
(the size of a point). Calibration divides the known length by the distance in page coordinates
and copies that conversion to every target. Coincident endpoints, a nonpositive
known length or a nonpositive side of a ratio give ``PDFError/Code/invalidInput``.

A scale change and the measurements it recalculates undo together. Pass `recalculate: false` to
keep the old values, at the cost of mixing scales. To catch up, set the same scale again with
recalculation on.

Read each ``ScaleChangeReport`` before you show the new values. Reports follow the order
of the pages you supplied, or document order for `.all`. A missing page throws `.notFound`
before any write. A scale error on a single page throws too. With multiple pages or `.all`
(even in a one-page document), check each result even when the call returns normally.

| Result | What to check |
|---|---|
| `.scaleFailed` | The page didn't get the scale. An invalid scale can rule out one page. The engine writes the remaining pages together, so a refused write fails that whole group. |
| `.recalibrated` | The page got the scale. Check `ScaleRecalibration.error` first. If present, annotations didn't load and all the old labels remain. Load them and set the scale again. |
| `failed` in the report | Check each annotation's error before you show its value as recalculated. |
| `skipped` in the report | These keep their values. Check for locks (`.locked`), permissions (`.noAuthority`), another scale type (`.foreignMeasure`) or no usable value (`.unavailable`). |

> Warning: `clearScale` doesn't bring back the values another app's scale gave. That scale returns, but the
> measurements on the page are recalculated with your `defaultScale`, or with `recalculate: false` keep the
> values they have now. To go back, undo the change that set your scale instead of clearing it. When it's too
> late for that, write the `measure` of ``MeasurementCapability/pageScale(_:)`` to each measurement after the
> clear, with the `measure` of its patch. On a page with several scales that's only the one in the middle.

## Calibrate from a known length

``MeasurementCapability/startCalibration()`` lets the user draw a temporary line. When they finish,
the line disappears and the pointer becomes active again. Ask for the length on
`.calibrationRequested`. If `calibrate` rejects the length, the request stays open. Ask again
without starting a new line. Keep one `Calibration(model: model, session: session)` as `work`
per ready session. Reuse it until the user finishes or cancels calibration so closing the panel
keeps the length and unit. Key the button by reader so a different document gets its own prompt.

```swift
CalibrateButton(work: work)
  .id(ObjectIdentifier(session.reader))
```

@Snippet(path: "EmbedPDF/Snippets/Measurements/CalibrateByHand")

The unit has to be one of ``MeasurementCapability/units()``: `pt`, `mm`, `cm`, `m`, `km`, `in`, `ft`, `yd` or
`mi`. A picker over that list is safer than the text field here. Drop a request with
``MeasurementCapability/dismissCalibration()``. A view that appears later finds the line still waiting for its length in
``MeasurementCapability/calibrationRequest()``.

Starting calibration again drops the pending line. Read `calibrationRequest()` before
starting another one. A scale change already underway can finish after you cancel its task.
Check the page's scale before asking the person to repeat it.

## Units, precision, feet and inches

Set the preset or calibrate first. Both reset the display to two decimals in the unit of the
preset or known length, with its square for area.
``MeasurementCapability/setUnit(_:unit:options:)`` changes the length unit and
``MeasurementCapability/setAreaUnit(_:unit:options:)`` the area unit, one of
``MeasurementCapability/areaUnits()``: a length unit with a `2`, such as `m2`, or `ha` or
`acre`. Set the length unit first: it sets the area unit to match.
``MeasurementCapability/setPrecision(_:precision:options:)`` takes a power of ten
from 1 through 1,000,000,000. For example, `100` writes two decimals. Other values give
`.operationFailed`. An area in `acre` needs more decimals than one in `ft2`, or a room reads `0.00 acre`.

All three calls need a rectilinear scale or give `.notReady`. If the first `x` format uses a
base unit outside `units()`, changing either unit gives `.operationFailed`. Calibrate or set a
scale with a known base unit first.

There's no separate scale builder. Read `measure` from `pageScale(_:)` after setting a scale,
or build a ``PdfMeasurement`` directly. Set a custom feet-and-inches format last. `setUnit`
replaces both distance formats with one, and `setPrecision` turns fractional inches into decimals.
This example assumes 72 page points per inch.

@Snippet(path: "EmbedPDF/Snippets/Measurements/ScaleInFeetAndInches")

In each list the first `conversion` starts from the unit of `x`, and each next one from the format before
it. `fraction` and `precision` say how the last one is written. `precision` is a power of ten for decimals, 100 if you leave
it out, and the denominator for a fraction: 16 is sixteenths. The factors in `x` and `distance` do the work. `ratio` is only
the text people see for the scale.

Give the badge a new identity when you open another document. Two PDFs can use the same page
reference.

```swift
ScaleBadge(measurement: measurement, history: history, page: page)
  .id(ObjectIdentifier(session.reader))
```

@Snippet(path: "EmbedPDF/Snippets/Measurements/ScaleBadge")

## Read a value

``MeasurementCapability/measureDistance(on:from:to:)`` and ``MeasurementCapability/measureArea(on:vertices:)``
give a value without creating anything, for a label that follows a drag. The label is the one that's saved when you create
the measurement. There's none for a perimeter: measure each segment and add up the values. For an existing annotation, call
``MeasurementCapability/readout(_:)-(AnnotationInfo)``. A ``MeasurementReadout`` has a `kind` (`.distance`, `.perimeter`
or `.area`), a numeric `value` and a formatted `label`. For an area, `perimeter` gives the
perimeter label when the scale can format distances.

Give the panel a separate identity for each document so it subscribes to the new document's
annotations and scale.

```swift
SelectedMeasurement(annotations: annotations, measurement: measurement)
  .id(ObjectIdentifier(session.reader))
```

@Snippet(path: "EmbedPDF/Snippets/Measurements/ShowSelectedValue")

No call writes a number of your own, such as the total of several walls, the way a scale does. Add up the `value`s
and write the text yourself, but only for measurements with the same unit. Each `value` is in the first unit of that
measurement's own scale, not the page's, and one page can mix them. The unit is in the `measure` of the
``AnnotationInfo``'s `line`, `polyline` or `polygon`: the `unit` of the first `distance` format, or of the first
`area` format for an area.

A ``MeasurementReading`` with no value says why:

| Reason | What it means |
|---|---|
| `.notDimension` | not a measurement, such as a plain line, or not there |
| `.noMeasure` | it carries no scale |
| `.foreignMeasure` | its scale isn't a plain ratio, such as a map's geographic one |
| `.noScale` | the scale has no usable conversion |
| `.noDistanceFormat`, `.noAreaFormat` | the scale can't write this kind of value |
| `.invalidFormat` | a number format is broken |
| `.invalidGeometry` | too few points, zero area, crossing or overlapping edges |

## Labels

The engine writes the value into the annotation's `contents` and ignores a value you supply.
For a measurement, `canEditText` is false and ``AnnotationThreadsCapability/setText(_:of:)``
throws `.invalidInput`. Reply in the thread to add a remark. In a comments list, leave out
text box roots or hide Edit for them too. Editing that text changes what appears on the page.

A label shows every decimal of its precision, as in `2.00 ft`. Feet and inches stop at a whole foot, `2 ft`, but
only when the value is exactly that. One a little over reads `2 ft 0 in`, and one a little under
`1 ft 12 in`. The engine writes a label again when the
points, the scale or the `intent` change. A new style leaves it alone, so a label from another app stays as it was written.
If the scale is missing, geographic or unknown, even changing the points leaves the old label in place.

A caption draws the value on the page. The measuring tools turn it on. Change it with a patch:

| Field | On | What it does |
|---|---|---|
| `captionEnabled` | all | draws the value. `false` hides it and keeps its place |
| `captionPosition` | a distance | `.inline` in the line or `.top` beside it, normally to the left as you travel from start to end |
| `captionOffset` | a distance | positive `along` moves toward the end, negative toward the start |
| `captionCenter` | a perimeter or an area | the label's centre in page coordinates before the shape's rotation, like its vertices |
| `leader` | a distance | the lines from the measured points to the drawn line |

A distance without a caption reads `false`. A perimeter or an area that never had one reads `nil`, and `.null` in a patch
removes its caption along with the place it had. A distance is `.inline`, with no offset and no leader, unless a tool or a
patch says otherwise. `.null` for `captionOffset` or `captionCenter` puts the label back in its automatic place. One you
placed moves and turns with the whole shape, and stays where it is when single points change.
A `captionCenter` in the same patch as new vertices takes precedence. An imported perimeter or
area with no caption keeps its drawing until you change its appearance, for example by enabling
the caption.

The distance tool starts with a 12-point leader, a 5-point extension and zero offset.

A leader's `extension` is how far its lines run past the drawn line, and its `offset` the gap between the measured points and
where they start. A negative extension or offset throws `.invalidInput`.

A positive `length` of the `leader` and a positive `perpendicular` of the `captionOffset` go to the
left as you travel from start to end. That's above a line drawn from left to right and below one
drawn from right to left. `.top` normally puts the caption on that side too.

If the label won't fit, it sits outside the line even with `.inline`. With a negative leader
length, a label that won't fit goes on the opposite side.

## Where the scale is kept

When `persistent` is true, the PDF stores the scale in a page viewport so other apps can read it
and you can read theirs. Otherwise the change lasts only for this session. ``MeasurementCapability/pageScale(_:)`` says whose it is:

| `source` | Whose scale |
|---|---|
| `.owned` | one set here. Clearing it uncovers what was there before |
| `.foreign` | one another app wrote, whose viewport covers the middle of the page |
| `.default` | none of these, so your `defaultScale`. The page can still have viewports elsewhere |

``MeasurementCapability/pageScale(_:)`` answers as soon as the document opens. Its `ready`
is `true` for a page in the document and `false` for a missing page.
``MeasurementCapability/ensureLoaded(_:)`` loads nothing. It returns immediately for an
existing page and throws `.notFound` for a missing one.

Each measurement also carries a copy of its scale, so it keeps its value in another file.

Check `PdfMeasurement.subtype`. Only `rectilinear` gives a value. A map's `geospatial` scale
and an `unknown` one stay in the file. You can send back the unchanged `measure` on its
annotation. Writing a new one of either kind gives `.invalidInput`. Set a rectilinear page
scale for new measurements.

For readers who know PDF: the intents of the three kinds are `/LineDimension`, `/PolyLineDimension` and
`/PolygonDimension`.

### A sheet with several scales

A drawing can hold details at different scales, each in its own viewport. The tools handle that: a
measurement drawn by hand uses the viewport under its first point, the last one in the page where they overlap, or your
`defaultScale` where there is none. Calls from code don't. `pageScale(_:)`,
`measureDistance`, `measureArea` and `createMeasurement` use one scale for the whole page, the one in the table,
and nothing says when that's the wrong one. No call lists the viewports.

> Important: Don't set a scale on a page whose viewports are right. Yours covers the whole page, for the tools
> too, and recalculates the measurements already there. `setUnit`, `setAreaUnit` and `setPrecision` do the same
> with the scale from `pageScale(_:)`. When you have to, because the sheet has no viewports
> or you measure from code, set the scale of one detail at a time and pass `recalculate: false`.

If another app adds a viewport after yours, its scale wins there when drawing by hand.
Updating your scale keeps its place in the list. To put it last, clear it with
`recalculate: false` and set it again, also with recalculation off to preserve existing values.

## Follow changes

``MeasurementCapability/events`` delivers `.scaleChanged` for each page rewritten, with its ``ScaleChangeReport``.
`.calibrationRequested` carries the drawn line and `.calibrationDismissed` signals a dropped request.
`.calibrationCompleted` identifies only the page where you drew the line. It can arrive even when
the engine refused some or all pages. Use the returned reports for that call, or check
``MeasurementCapability/lastReports()`` before another change replaces them.
Undo and redo don't send `.scaleChanged`. Read the scale again on history's `.undone` too.
``MeasurementCapability/isBusy()`` is `true` while a change runs.

## Permissions

| Ask | Needs |
|---|---|
| ``MeasurementCapability/canMeasure(_:)`` | `annotations:create` and an existing page |
| ``MeasurementCapability/canCalibrate()`` | `doc.annotate.modify`, for every call that sets or clears a scale |

See <doc:Permissions>.
