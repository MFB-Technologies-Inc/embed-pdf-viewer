# Measurements

Measure distances, perimeters and areas on a page, in the real units of the drawing.

A measurement is an annotation: a line, a polyline or a polygon that carries a scale and a dimension
`intent`, with its value as its text. ``MeasurementCapability`` keeps each page's scale and works out the values. Its plugin needs
interaction and annotation.

@Snippet(path: "EmbedPDF/Snippets/Measurements/SetAScaleAndMeasure")

People measure by hand with the tools `.distance`, `.perimeter` and `.area`, which
<doc:AnnotationTools> lists. A distance takes a drag and then a tap that places its line. A perimeter
and an area take a tap per corner, and in `EmbedPDFUI`'s reader they need a Done button. For the reader,
install the plugin with `PDFReaderModel(configure: { $0.measurement(MeasurementConfig()) })`.

A measurement is selected, moved and restyled like any other annotation, and other PDF apps show it with its label.
``MeasurementCapability/createMeasurement(_:)`` uses the page's scale and the defaults of the measuring tool of that kind,
such as its line, endings and leader, or of the `tool` you name. A perimeter measures the path you give and doesn't close
it. Repeat the first point to count the last side.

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

The first argument is `.page(page:)`, `.pages(pages:)` or `.all`. ``MeasurementCapability/presets()`` lists
`metric-1`, `metric-10`, `metric-20`, `metric-50`, `metric-100`, `metric-200`, `imperial-quarter`
(1/4 in = 1 ft) and `imperial-eighth`. Your own list replaces those:

```swift
try await measurement.updateSettings(
  MeasurementConfig(presets: [ScalePreset(id: "site", label: "1:500", paper: 1, real: 500, unit: "m")]))
```

A calibration sets the scale of the page it was measured on. Pass `MeasurementCalibrateOptions(applyTo: .all)` for every
page. A length or a ratio that isn't above 0 throws ``PDFError/Code/invalidInput``. A PDF can make a page's points larger
than usual (its user unit), and presets and calibrations allow for that.

A new scale recalculates the measurements already on those pages, and undoes together with them as one
step. Pass `recalculate: false` to keep their values, at the cost of a page that mixes two scales. The
call returns a ``ScaleChangeReport`` per page, with the measurements it recalculated. Read `skipped` in it: a measurement
keeps its old value when it's `.locked`, when the user may not change it (`.noAuthority`), when its scale is of another
kind (`.foreignMeasure`), or when no value can be worked out (`.unavailable`). When you name one page a failure throws. With several, or
`.all`, it comes back as `.scaleFailed`.

> Warning: `clearScale` doesn't bring back the values another app's scale gave. That scale returns, but the
> measurements on the page are recalculated with your `defaultScale`, or with `recalculate: false` keep the
> values they have now. To go back, undo the change that set your scale instead of clearing it. When it's too
> late for that, write the `measure` of ``MeasurementCapability/pageScale(_:)`` to each measurement after the
> clear, with the `measure` of its patch. On a page with several scales that's only the one in the middle.

## Calibrate from a known length

``MeasurementCapability/startCalibration()`` lets the user draw the line. Ask for its length when
`.calibrationRequested` arrives:

@Snippet(path: "EmbedPDF/Snippets/Measurements/CalibrateByHand")

The unit has to be one of ``MeasurementCapability/units()``: `pt`, `mm`, `cm`, `m`, `km`, `in`, `ft`, `yd` or
`mi`. A picker over that list is safer than the text field here. Drop a request with
``MeasurementCapability/dismissCalibration()``. A view that appears later finds the line still waiting for its length in
``MeasurementCapability/calibrationRequest()``.

## Units, precision, feet and inches

``MeasurementCapability/setUnit(_:unit:options:)`` changes the length unit and
``MeasurementCapability/setAreaUnit(_:unit:options:)`` the area unit, one of
``MeasurementCapability/areaUnits()``: a length unit with a `2`, such as `m2`, or `ha` or
`acre`. Set the length unit first: it sets the area unit to match.
``MeasurementCapability/setPrecision(_:precision:options:)`` takes a power of ten: `100` writes two decimals. An
area in `acre` needs more decimals than one in `ft2`, or a room reads `0.00 acre`.

Feet and inches need a ``PdfMeasurement`` of your own, with two distance formats:

@Snippet(path: "EmbedPDF/Snippets/Measurements/ScaleInFeetAndInches")

In each list the first `conversion` starts from the unit of `x`, and each next one from the format before
it. `fraction` and `precision` say how the last one is written. `precision` is a power of ten for decimals, 100 if you leave
it out, and the denominator for a fraction: 16 is sixteenths. The factors in `x` and `distance` do the work. `ratio` is only
the text people see for the scale, as in this badge:

@Snippet(path: "EmbedPDF/Snippets/Measurements/ScaleBadge")

## Read a value

``MeasurementCapability/measureDistance(on:from:to:)`` and ``MeasurementCapability/measureArea(on:vertices:)``
give a value without creating anything, for a label that follows a drag. The label is the one that's saved when you create
the measurement. There's none for a perimeter: measure each segment and add up the values. For an existing annotation, call
``MeasurementCapability/readout(_:)-(AnnotationInfo)``. A ``MeasurementReadout`` has the `value`, the written
`label`, and for an area the label of its `perimeter`. This panel shows the selected one:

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
| `.invalidGeometry` | too few points, or an outline that encloses nothing, as when it crosses itself |

## Labels

The value is the annotation's `contents`, and the engine writes it. A `contents` you set is ignored, and
``AnnotationThreadsCapability/setText(_:of:)`` throws `invalid-input`. Reply in the thread to add a remark.

A label shows every decimal of its precision, as Acrobat's do: `2.00 ft`. Feet and inches stop at a whole foot, `2 ft`, but
only when the value is exactly that. One a little over reads `2 ft 0 in`, and one a little under
`1 ft 12 in`. The engine writes a label again when the
points, the scale or the `intent` change. A new style leaves it alone, so a label from another app stays as it was written.

A caption draws the value on the page. The measuring tools turn it on. Change it with a patch:

| Field | On | What it does |
|---|---|---|
| `captionEnabled` | all | draws the value. `false` hides it and keeps its place |
| `captionPosition` | a distance | `.inline`, in the line, or `.top`, above it |
| `captionOffset` | a distance | moves it along the line and away from it |
| `captionCenter` | a perimeter or an area | the middle of the label on the page |
| `leader` | a distance | the lines from the measured points to the drawn line |

A distance without a caption reads `false`. A perimeter or an area that never had one reads `nil`, and `.null` in a patch
removes its caption along with the place it had. A distance is `.inline`, with no offset and no leader, unless a tool or a
patch says otherwise. `.null` for `captionOffset` or `captionCenter` puts the label back in its automatic place. One you
placed moves and turns with the whole shape, and stays where it is when single points change.

A leader's `extension` is how far its lines run past the drawn line, and its `offset` the gap between the measured points and
where they start.

A positive `length` of the `leader`, and a positive `perpendicular` of the `captionOffset`, go to the left of the line as you
travel from its start to its end. For a line drawn from left to right, that's above it.

## Where the scale is kept

The scale is saved in the PDF as a viewport on the page, the standard form, so other apps can read it and you
read theirs. ``MeasurementCapability/pageScale(_:)`` says whose it is:

| `source` | Whose scale |
|---|---|
| `.owned` | one set here. Clearing it uncovers what was there before |
| `.foreign` | one another app wrote, whose viewport covers the middle of the page |
| `.default` | none of these, so your `defaultScale`. The page can still have viewports elsewhere |

``MeasurementCapability/pageScale(_:)`` answers for every page as soon as the document is open.
``MeasurementCapability/ensureLoaded(_:)`` loads nothing, and only throws for a page that doesn't exist.

Each measurement also carries a copy of its scale, so it keeps its value in another file.

A map's geographic scale, or one of an unknown kind, stays in the file untouched and gives no value. You can send back the
`measure` you read, but not write a new one of that kind. Set a scale for the page and new measurements work.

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
> with the scale at the middle of the page. When you have to, because the sheet has no viewports
> or you measure from code, set the scale of one detail at a time and pass `recalculate: false`.

## Follow changes

``MeasurementCapability/events`` delivers `.scaleChanged` for each page rewritten, with its ``ScaleChangeReport``.
`.calibrationRequested` comes when the user has drawn a length, `.calibrationCompleted` when its scale is written, and
`.calibrationDismissed` when the request is dropped.
An undo or redo of a scale doesn't send it, so read the scale again on history's `.undone` too.
``MeasurementCapability/isBusy()`` is `true` while a change runs, and
``MeasurementCapability/lastReports()`` has the latest reports.

## Permissions

| Ask | Needs |
|---|---|
| ``MeasurementCapability/canMeasure(_:)`` | `annotations:create` |
| ``MeasurementCapability/canCalibrate()`` | `doc.annotate.modify`, for every call that sets or clears a scale |

See <doc:Permissions>.
