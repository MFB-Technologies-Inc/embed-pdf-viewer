public import EmbedPDFBindings

/// The measurement plugin's settings as they stand, every field filled in:
/// `defaultScale` and `presets`. They are shared by every document the
/// viewer opens.
public typealias MeasurementSettings = EmbedPDFBindings.MeasurementSettings

/// The measurement plugin's registration in `ViewerConfig`, and the patch
/// ``MeasurementCapability/updateSettings(_:)`` takes. A `nil`
/// `defaultScale` is metric; a `nil` `presets` is the built-in picker
/// (metric 1:1 to 1:200, imperial 1/4 in and 1/8 in to the foot).
public typealias MeasurementConfig = EmbedPDFBindings.MeasurementConfig
/// The scale a page with no viewport of its own measures in: `.metric`,
/// `.imperial`, or `.measure(measure:)` with a scale of your own.
public typealias MeasurementDefaultScale = EmbedPDFBindings.MeasurementDefaultScale
/// A PDF `/Measure` dictionary: the scale a viewport or a measurement
/// annotation carries.
///
/// `subtype` is `rectilinear` for every scale EmbedPDF writes. Any other
/// subtype, such as `geospatial`, is foreign: it reads back, but it has no
/// format lists and gives no readout. `ratio` is the scale's label, such
/// as `1 in = 100 m`. `x`, `y`, `distance`, `area`, `angle` and `slope`
/// are the ISO 32000 number-format lists; a readout writes its value with
/// the `distance` or `area` list. `cyx` relates the `y` axis to `x` when the two
/// differ.
public typealias PdfMeasurement = EmbedPDFBindings.PdfMeasurement
/// One ISO 32000 `/NumberFormat`: how a value in one unit is converted
/// and written.
///
/// `conversion` multiplies the value in the format before it. For the
/// first format of a list it depends on the list: `x` converts from PDF
/// user units, and `distance` and `area` from the `x` unit (squared, for
/// an area). `precision` is a power of ten for a decimal, or the
/// denominator for a fraction. `thousands` and `decimal` are the
/// separators, `prefixSpacing` and `suffixSpacing` the text around `unit`,
/// and `labelPosition` puts the unit before or after the number.
public typealias PdfNumberFormat = EmbedPDFBindings.PdfNumberFormat
/// `PdfMeasurement.origin`: where the scale's coordinates start.
public typealias MeasureOrigin = EmbedPDFBindings.MeasureOrigin
/// How a format writes the part of a value after the point: `.decimal`,
/// `.fraction`, or rounded or truncated to a whole number.
public typealias MeasureFraction = EmbedPDFBindings.MeasureFraction
/// Whether a format writes its unit after the number (`.suffix`) or
/// before it (`.prefix`).
public typealias MeasureLabelPosition = EmbedPDFBindings.MeasureLabelPosition
/// A scale the picker offers, as ``MeasurementCapability/setPreset(_:presetId:options:)``
/// applies it.
///
/// `paper` and `real` are the ratio (1 and 100 for 1:100; 1 and 48 for
/// 1/4 in to the foot), `unit` the unit readouts are written in, and
/// `label` what the picker shows.
public typealias ScalePreset = EmbedPDFBindings.ScalePreset
/// Options for a scale change. `recalculate` re-measures the measurement
/// annotations on the changed pages; `nil` is `true`.
public typealias MeasurementScaleChangeOptions = EmbedPDFBindings.MeasurementScaleChangeOptions
/// The pages a scale change writes: `.page(page:)`, `.pages(pages:)` or
/// `.all`.
///
/// A page that isn't in the document refuses the whole call with
/// ``PDFError/Code/notFound``.
public typealias MeasurementPageTarget = EmbedPDFBindings.MeasurementPageTarget
/// A page's resolved scale.
///
/// `measure` is `nil` for a page that isn't in the document. `source`
/// says whose scale it is. `persistent` is true when the engine writes
/// scales into the document; when false, a scale change lasts only for
/// the session. `error` is always `nil`: a page's viewports come with its
/// layout, so there is no separate read to fail.
public typealias MeasurementPageScale = EmbedPDFBindings.MeasurementPageScale
/// Whose scale a page measures in: `.owned` (a viewport EmbedPDF wrote),
/// `.foreign` (another producer's viewport), or `.default` (no viewport,
/// so the configured default scale).
public typealias MeasurementScaleSource = EmbedPDFBindings.MeasurementScaleSource
/// An engine error carried inside a result rather than thrown: `code` is
/// the kernel code (such as `not-found`) and `detail` its message.
public typealias MeasurementErrorInfo = EmbedPDFBindings.MeasurementErrorInfo
/// A measured value: `.value(readout:)`, or `.unavailable(reason:)` with
/// the reason there is none.
public typealias MeasurementReading = EmbedPDFBindings.MeasurementReading
/// A measured value and its label.
///
/// `value` is in the first format's unit, and `label` is the value written
/// by the scale's formats, such as `12.5 m`. `perimeter` is the label of an
/// area's perimeter, when the scale has a distance format.
public typealias MeasurementReadout = EmbedPDFBindings.MeasurementReadout
/// What a readout measures: a line's `.distance`, a polyline's
/// `.perimeter`, or a polygon's `.area`.
public typealias MeasurementReadoutKind = EmbedPDFBindings.MeasurementReadoutKind
/// Why there is no readout.
///
/// `.notDimension`: not a measurement annotation (also the answer for an
/// annotation that isn't there). `.noMeasure`: it carries no scale.
/// `.foreignMeasure`: its scale isn't rectilinear. `.noScale`: the scale's
/// `x` conversion (or, with a `y` list, the `y` conversion times `cyx`)
/// isn't a positive number. `.noDistanceFormat` and
/// `.noAreaFormat`: the scale has no format for this kind.
/// `.invalidFormat`: a format can't be written. `.invalidGeometry`: too few
/// points, a point that isn't finite, or a polygon that encloses nothing.
public typealias MeasurementUnavailable = EmbedPDFBindings.MeasurementUnavailable
/// Two page points the calibrate tool captured, waiting for the real
/// length between them.
///
/// `from` and `to` are in page space; `userSpaceLength` is the distance
/// between them in PDF user units. Pass the points to
/// ``MeasurementCapability/calibrate(_:options:)`` with the length the
/// person enters.
public typealias MeasurementCalibrationRequest = EmbedPDFBindings.MeasurementCalibrationRequest
/// A known length to calibrate from: two page-space points on `page`, and
/// the real distance between them, `value` in `unit` (one of
/// ``MeasurementCapability/units()``).
public typealias MeasurementCalibrateInput = EmbedPDFBindings.MeasurementCalibrateInput
/// Options for ``MeasurementCapability/calibrate(_:options:)``.
/// `recalculate` re-measures the pages' measurement annotations (`nil` is
/// `true`). `applyTo` selects the target pages. Include the input page
/// to change it too. `nil` targets only the input page.
public typealias MeasurementCalibrateOptions = EmbedPDFBindings.MeasurementCalibrateOptions
/// The measurement annotation
/// ``MeasurementCapability/createMeasurement(_:)`` makes: a `.distance`
/// line, a `.perimeter` polyline, or an `.area` polygon.
public typealias MeasurementKind = EmbedPDFBindings.MeasurementKind
/// A measurement annotation to create: its `kind`, its `page`, and its
/// page-space `points`, two for a distance and the vertices otherwise.
/// `tool` names the authoring tool whose defaults apply; `nil` is the
/// kind's own tool.
public typealias CreateMeasurementInput = EmbedPDFBindings.CreateMeasurementInput
/// What a scale change did to one page: `.recalibrated(report:)` when the
/// scale was written, or `.scaleFailed(page:error:)` when it wasn't and
/// nothing on the page was re-measured.
public typealias ScaleChangeReport = EmbedPDFBindings.ScaleChangeReport
/// One page's re-measurement after its scale changed.
///
/// `scale` is the scale written, or after a clear the default scale, also
/// where another producer's takes over. `updatedJson` has the
/// `AnnotationRef` records of the annotations re-measured, and `skipped`
/// and `failed` the ones that weren't. `error` is set, and nothing is
/// re-measured, when the document's annotations aren't loaded.
public typealias ScaleRecalibration = EmbedPDFBindings.ScaleRecalibration
/// A measurement annotation a scale change left alone, and why.
/// `annotationJson` is its `AnnotationRef` record.
public typealias ScaleSkippedAnnotation = EmbedPDFBindings.ScaleSkippedAnnotation
/// Why a scale change left a measurement annotation alone.
///
/// `.noAuthority`: the session may not update it. `.locked`: it is locked,
/// read-only, or its contents are locked. `.foreignMeasure`: it carries a
/// scale that isn't rectilinear. `.unavailable`: the new scale gives it no
/// readout.
public typealias ScaleSkipReason = EmbedPDFBindings.ScaleSkipReason
/// A measurement annotation whose re-measurement failed, with the error.
/// `annotationJson` is its `AnnotationRef` record.
public typealias ScaleFailedAnnotation = EmbedPDFBindings.ScaleFailedAnnotation
/// What ``MeasurementCapability/events`` delivers.
///
/// `.scaleChanged` comes once for each page a scale change rewrote.
/// `.calibrationRequested` comes when the calibrate tool has captured two
/// points; `.calibrationCompleted` when ``MeasurementCapability/calibrate(_:options:)``
/// returns reports, even if they include failures. `.calibrationDismissed`
/// comes when a pending request is dropped.
public typealias MeasurementEvent = EmbedPDFBindings.MeasurementEvent

/// A document's page scales, calibration and measurement readouts. Get one
/// with `PDFViewer.measurement(for:)`; the viewer needs
/// `ViewerConfig(interaction: true, annotation: "", measurement:
/// MeasurementConfig())`. It keeps the viewer alive. After its
/// document closes, every call throws `instance-closed`.
public struct MeasurementCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> MeasurementSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: MeasurementConfig) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: MeasurementHandle
  let viewer: PDFViewer

  /// Whether the session may measure on a page: it holds
  /// `annotations:create` and the page is in the document.
  ///
  /// - Parameter page: The page to measure on.
  /// - Returns: `false` without the permission or for a page that isn't
  ///   there.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func canMeasure(_ page: PageRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canMeasure(page: page) }
  }

  /// `ready` is `true` for every page of the open document, whose layout
  /// carries its viewports, and `false` only for a page that isn't there.
  public func pageScale(_ page: PageRef) async throws(PDFError) -> MeasurementPageScale {
    try await bridged { try await handle.pageScale(page: page) }
  }

  /// Whether a scale change, from any of the set, clear or calibrate
  /// calls, is still running.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func isBusy() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isBusy() }
  }

  /// The latest reports, one per target in the requested order or in document
  /// order for `.all`. Empty before the first change. A change that fails
  /// without producing reports leaves the previous reports in place.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func lastReports() async throws(PDFError) -> [ScaleChangeReport] {
    try await bridged { try await handle.lastReports() }
  }

  /// The scales the picker offers: the `presets` setting, or the built-in
  /// list when the registration left it `nil`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func presets() async throws(PDFError) -> [ScalePreset] {
    try await bridged { try await handle.presets() }
  }

  /// The distance units a scale can be written in: `pt`, `mm`, `cm`, `m`,
  /// `km`, `in`, `ft`, `yd` and `mi`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func units() async throws(PDFError) -> [String] {
    try await bridged { try await handle.units() }
  }

  /// The area units a scale can be written in: each of ``units()``
  /// squared (`m2`, `ft2`), then `ha` and `acre`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func areaUnits() async throws(PDFError) -> [String] {
    try await bridged { try await handle.areaUnits() }
  }

  /// A measurement annotation's value in its own scale. `annotationJSON`
  /// is the engine's `AnnotationRef` record.
  public func readout(annotationJSON: String) async throws(PDFError) -> MeasurementReading {
    try await bridged { try await handle.readout(annotationJson: annotationJSON) }
  }

  /// A measurement annotation's value in its own scale, from the
  /// annotation's ref: the one `AnnotationCapability.create` returns, or an
  /// `AnnotationInfo.annotationRef`. The engine reads nothing else of the
  /// annotation from the caller.
  public func readout(_ ref: AnnotationRef) async throws(PDFError) -> MeasurementReading {
    try await readout(annotationJSON: AnnotationPosition.json(ref))
  }

  /// A measurement annotation's value in its own scale, from the
  /// annotation as `AnnotationCapability` reads it. It forwards the
  /// annotation's ref to the overload that takes an `AnnotationRef`.
  public func readout(_ annotation: AnnotationInfo) async throws(PDFError) -> MeasurementReading {
    try await readout(annotation.annotationRef)
  }

  /// The distance between two points in the page's scale, without making
  /// an annotation.
  ///
  /// - Parameters:
  ///   - page: The page whose scale converts the distance.
  ///   - from: One end, in page space.
  ///   - to: The other end, in page space.
  /// - Returns: A `.distance` readout, or `.unavailable(reason:)` when the
  ///   page's scale can't measure. A page that isn't in the document has no
  ///   scale, so its answer is `.unavailable(reason: .noMeasure)`.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func measureDistance(on page: PageRef, from: Point, to: Point) async throws(PDFError)
    -> MeasurementReading
  {
    try await bridged { try await handle.measureDistance(page: page, from: from, to: to) }
  }

  /// The area of a polygon in the page's scale, without making an
  /// annotation.
  ///
  /// - Parameters:
  ///   - page: The page whose scale converts the area.
  ///   - vertices: The polygon's corners in page space, at least three. The
  ///     polygon closes itself.
  /// - Returns: An `.area` readout, with the perimeter when the scale has a
  ///   distance format, or `.unavailable(reason:)` when the page's scale
  ///   can't measure or the polygon encloses nothing.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func measureArea(on page: PageRef, vertices: [Point]) async throws(PDFError)
    -> MeasurementReading
  {
    try await bridged { try await handle.measureArea(page: page, vertices: vertices) }
  }

  /// The points the calibrate tool captured and is waiting on, or `nil`
  /// when no calibration is pending.
  ///
  /// ``startCalibration()`` arms the tool. Once a person has drawn the
  /// known length, ``calibrate(_:options:)`` clears the request if its input
  /// page matches and it returns reports, even if some writes failed.
  /// ``dismissCalibration()`` drops the request without calibrating.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func calibrationRequest() async throws(PDFError) -> MeasurementCalibrationRequest? {
    try await bridged { try await handle.calibrationRequest() }
  }

  /// One report per page. Cancelling the task stops waiting; a page write
  /// already sent still lands.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.annotate.modify`; ``PDFError/Code/notFound`` for a page that
  ///   isn't in the document; ``PDFError/Code/operationCancelled`` when the
  ///   task is cancelled; ``PDFError/Code/instanceClosed`` after the document
  ///   closes. A single-page target can throw ``PDFError/Code/invalidInput`` for an
  ///   unwritable measure or the write's own error. `.all` (even in a one-page PDF)
  ///   and targets spanning several pages report per-page failures as `.scaleFailed`.
  public func setScale(
    _ pages: MeasurementPageTarget, measure: PdfMeasurement,
    options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions()
  ) async throws(PDFError) -> [ScaleChangeReport] {
    try await bridgedCancellable { token in
      try await handle.setScale(pages: pages, measure: measure, options: options, cancel: token)
    }
  }

  /// Derives a scale from a known length and writes it.
  ///
  /// The scale makes the distance between `input.from` and `input.to`
  /// read as `input.value` in `input.unit`. It goes to the input's page,
  /// or to `options.applyTo`, as ``setScale(_:measure:options:)`` writes a
  /// scale. A pending ``calibrationRequest()`` on the input's page is
  /// cleared, and ``MeasurementEvent`` delivers `.calibrationCompleted`.
  ///
  /// - Parameters:
  ///   - input: The two page points and the real length between them.
  ///   - options: Whether to re-measure, and which pages take the scale.
  /// - Returns: One report per target in the order requested.
  /// - Throws: ``PDFError/Code/invalidInput`` for points that coincide or
  ///   a length that isn't positive;
  ///   ``PDFError/Code/notFound`` for a page that isn't in the document;
  ///   ``PDFError/Code/permissionDenied`` without `doc.annotate.modify`;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; and
  ///   the write's own error for a single-page target. `.all` and targets spanning
  ///   several pages report per-page failures as `.scaleFailed`.
  public func calibrate(
    _ input: MeasurementCalibrateInput,
    options: MeasurementCalibrateOptions = MeasurementCalibrateOptions()
  ) async throws(PDFError) -> [ScaleChangeReport] {
    try await bridgedCancellable { token in
      try await handle.calibrate(input: input, options: options, cancel: token)
    }
  }

  /// Writes the pages' distances in another unit, and their areas in its
  /// square, keeping each page's scale and precision.
  ///
  /// - Parameters:
  ///   - pages: The pages to change. A page that isn't in the document
  ///     throws ``PDFError/Code/notFound`` before any page is written, even
  ///     in a list.
  ///   - unit: One of ``units()``.
  ///   - options: Whether to re-measure the pages' annotations.
  /// - Returns: One report per target in the order requested.
  /// - Throws: ``PDFError/Code/notReady`` when a page has no rectilinear
  ///   scale yet, and the other errors ``setScale(_:measure:options:)``
  ///   throws. With more than one page, or `.all`, a page that fails is
  ///   reported as `.scaleFailed` instead.
  public func setUnit(
    _ pages: MeasurementPageTarget, unit: String, options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions()
  ) async throws(PDFError) -> [ScaleChangeReport] {
    try await bridgedCancellable { token in
      try await handle.setUnit(pages: pages, unit: unit, options: options, cancel: token)
    }
  }

  /// Writes the pages' areas in another unit, keeping their distance
  /// formats.
  ///
  /// - Parameters:
  ///   - pages: The pages to change. A page that isn't in the document
  ///     throws ``PDFError/Code/notFound`` before any page is written, even
  ///     in a list.
  ///   - unit: One of ``areaUnits()``.
  ///   - options: Whether to re-measure the pages' annotations.
  /// - Returns: One report per target in the order requested.
  /// - Throws: ``PDFError/Code/notReady`` when a page has no rectilinear
  ///   scale yet, and the other errors ``setScale(_:measure:options:)``
  ///   throws. With more than one page, or `.all`, a page that fails is
  ///   reported as `.scaleFailed` instead.
  public func setAreaUnit(
    _ pages: MeasurementPageTarget, unit: String, options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions()
  ) async throws(PDFError) -> [ScaleChangeReport] {
    try await bridgedCancellable { token in
      try await handle.setAreaUnit(pages: pages, unit: unit, options: options, cancel: token)
    }
  }

  /// Sets how many decimals the pages' distances and areas show.
  ///
  /// The last distance format and the last area format become decimals at
  /// `precision`.
  ///
  /// - Parameters:
  ///   - pages: The pages to change. A page that isn't in the document
  ///     throws ``PDFError/Code/notFound`` before any page is written, even
  ///     in a list.
  ///   - precision: A power of ten from 1 to 1e9: 100 shows two decimals.
  ///   - options: Whether to re-measure the pages' annotations.
  /// - Returns: One report per target in the order requested.
  /// - Throws: ``PDFError/Code/notReady`` when a page has no rectilinear
  ///   scale yet; ``PDFError/Code/operationFailed`` for a precision that
  ///   isn't a power of ten in range; and the other errors ``setScale(_:measure:options:)`` throws.
  ///   With more than one page, or `.all`, a page that fails is reported as
  ///   `.scaleFailed` instead.
  public func setPrecision(
    _ pages: MeasurementPageTarget, precision: Double,
    options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions()
  ) async throws(PDFError) -> [ScaleChangeReport] {
    try await bridgedCancellable { token in
      try await handle.setPrecision(pages: pages, precision: precision, options: options, cancel: token)
    }
  }

  /// Writes one of the ``presets()`` to the pages, converted for each
  /// page's user unit.
  ///
  /// - Parameters:
  ///   - pages: The pages to change. A page that isn't in the document
  ///     throws ``PDFError/Code/notFound`` before any page is written, even
  ///     in a list.
  ///   - presetId: A ``ScalePreset``'s `id`, such as `metric-100`.
  ///   - options: Whether to re-measure the pages' annotations.
  /// - Returns: One report per target in the order requested.
  /// - Throws: ``PDFError/Code/notFound`` for an unknown preset id, and the
  ///   errors ``setScale(_:measure:options:)`` throws.
  public func setPreset(
    _ pages: MeasurementPageTarget, presetId: String,
    options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions()
  ) async throws(PDFError) -> [ScaleChangeReport] {
    try await bridgedCancellable { token in
      try await handle.setPreset(pages: pages, presetId: presetId, options: options, cancel: token)
    }
  }

  /// Removes EmbedPDF's scale; another producer's stays.
  ///
  /// Measurements on the pages are recalculated with the settings' default
  /// scale, also where another producer's scale takes over. Pass
  /// `recalculate: false` in `options` to keep the values they have now.
  public func clearScale(
    _ pages: MeasurementPageTarget, options: MeasurementScaleChangeOptions = MeasurementScaleChangeOptions()
  ) async throws(PDFError) -> [ScaleChangeReport] {
    try await bridgedCancellable { token in
      try await handle.clearScale(pages: pages, options: options, cancel: token)
    }
  }

  /// Arms the calibrate tool, dropping any pending request.
  ///
  /// A person then draws the known length. The tool hands back to the
  /// pointer, and ``calibrationRequest()`` and ``events`` (as
  /// `.calibrationRequested`) carry the two points.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.annotate.modify`, or ``PDFError/Code/instanceClosed`` after the
  ///   document closes.
  public func startCalibration() async throws(PDFError) {
    try await bridged { try await handle.startCalibration() }
  }

  /// Drops the pending calibration request. ``events`` delivers
  /// `.calibrationDismissed` when there was one; otherwise nothing happens.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func dismissCalibration() async throws(PDFError) {
    try await bridged { try await handle.dismissCalibration() }
  }

  /// Create a measurement annotation through the annotation plugin.
  /// Resolves the new annotation's `AnnotationRef` record as the engine's
  /// JSON.
  public func createMeasurement(_ input: CreateMeasurementInput) async throws(PDFError) -> String {
    try await bridgedCancellable { token in
      try await handle.createMeasurement(input: input, cancel: token)
    }
  }

  /// Whether the session may change a scale: it holds
  /// `doc.annotate.modify`. Every set, clear and calibrate call, and
  /// ``startCalibration()``, needs it.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func canCalibrate() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canCalibrate() }
  }

  /// Waits until the page's scale is known. A page's viewports come with
  /// its layout, so this returns at once for a page in the document.
  ///
  /// - Parameter page: The page to wait for.
  /// - Throws: ``PDFError/Code/notFound`` for a page that isn't in the
  ///   document, or ``PDFError/Code/instanceClosed`` after it closes.
  public func ensureLoaded(_ page: PageRef) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.ensureLoaded(page: page, cancel: token) }
  }

  /// Finishes when the document closes (at once if it already has) or the
  /// viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<MeasurementEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: MeasurementEventListener where Event == MeasurementEvent {
  func onEvent(event: MeasurementEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The measurement capability for an open document.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the measurement plugin, ``PDFError/Code/notFound`` for a
  ///   document the viewer doesn't hold, ``PDFError/Code/notReady`` when
  ///   it hasn't finished opening, or ``PDFError/Code/instanceClosed``
  ///   after the viewer shuts down.
  public func measurement(for document: DocumentInfo) async throws(PDFError) -> MeasurementCapability {
    let handle = try await bridged { try await host.measurement(documentId: document.id) }
    return MeasurementCapability(handle: handle, viewer: self)
  }
}
