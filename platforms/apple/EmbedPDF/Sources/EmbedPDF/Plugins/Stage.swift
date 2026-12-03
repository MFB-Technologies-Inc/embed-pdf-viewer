public import EmbedPDFBindings

/// A destination in page space: the page it goes to and where on it, in
/// points from the page's top-left, y down.
///
/// `.xyz` puts `x`, `y` at the view's top-left at `zoom`; `.fit` shows the whole
/// page; `.fitH` the page's full width with `y` at the top; `.fitV` its full
/// height with `x` at the left; `.fitR` fills the view with the box. `.fitB`,
/// `.fitBh` and `.fitBv` are the same as `.fit`, `.fitH` and `.fitV`. A `nil`
/// coordinate or zoom keeps the view's current value, and an `.xyz` zoom of 0
/// does too.
public typealias StagePageDestination = EmbedPDFBindings.StagePageDestination
/// Where the view is: `x` and `y` are the world point at the viewport's
/// top-left corner, and `zoom` is viewport points per world unit, the zoom
/// level (1 is 100%).
public typealias Camera = EmbedPDFBindings.Camera
/// A fit mode: `.automatic` fits the page width but never zooms past 100%,
/// `.fitPage` fits the whole page, `.fitWidth` fills the width, and `.fitAll`
/// zooms out until every page shows. A fit mode keeps applying when the
/// viewport resizes.
public typealias ZoomMode = EmbedPDFBindings.ZoomMode
/// The zoom the view keeps: a fixed `.level` (1 is 100%), the width
/// (`.pageWidth`) or height (`.pageHeight`) to show the page at, in viewport
/// points, or a fit `.mode`.
public typealias ZoomSpec = EmbedPDFBindings.ZoomSpec
/// What the view is looking at: a page by `pageIndex`, and the fractions
/// `fx` across and `fy` down it. It survives re-layout and zoom, so it restores
/// correctly in a viewport of another size.
public typealias ViewAnchor = EmbedPDFBindings.ViewAnchor
/// Space reserved around each page for your own labels and buttons, in
/// viewport points, one thickness per side.
public typealias PageFrameInsets = EmbedPDFBindings.PageFrameInsets
/// A named stop on one axis: `.start`, `.center` or `.end`. On x, `.start`
/// is the reading edge, so it flips with `.rtl`; on y it's the top.
public typealias StageAlign = EmbedPDFBindings.StageAlign
/// One axis of an alignment: a named ``StageAlign`` stop, or a fraction of
/// the viewport for the subject's center.
public typealias StageAlignValue = EmbedPDFBindings.StageAlignValue
/// Where content rests on each axis, by named stop: the `fitAlign` setting.
public typealias StageAlignment = EmbedPDFBindings.StageAlignment
/// Where something sits on each axis, by named stop or viewport fraction:
/// the `zoomAlign` and `anchorAlign` settings.
public typealias StageAlignmentValue = EmbedPDFBindings.StageAlignmentValue
/// The reading direction: `.ltr`, or `.rtl`, which flips the page order and
/// spreads.
public typealias StageDirection = EmbedPDFBindings.StageDirection
/// Facing pages side by side, like a book: `.none`, `.odd` or `.even`.
public typealias StageSpreadMode = EmbedPDFBindings.StageSpreadMode
/// How pages are sized against each other: `.intrinsic` (each at its true
/// size) or `.uniform` (every page equally wide).
public typealias StageSizingMode = EmbedPDFBindings.StageSizingMode
/// The view as a native scroll view would see it, in viewport points: the
/// offset (`scrollLeft`, `scrollTop`), the content size (`scrollWidth`,
/// `scrollHeight`), the visible size (`clientWidth`, `clientHeight`), and
/// whether each axis can scroll.
public typealias StageScrollMetrics = EmbedPDFBindings.StageScrollMetrics
/// Installs the stage plugin: `ViewerConfig(stage: StageConfig())`.
///
/// `settings` overrides the defaults, and `responsive` replaces the
/// responsive rules: `nil` keeps the stage's own rules and an empty list turns
/// them off. Glides and flings run on the engine's frame clock, so a host that
/// never paints frames sees every navigation jump.
public typealias StageConfig = EmbedPDFBindings.StageConfig
/// How the pages scroll: `.continuous` (every page) or `.paged` (one page or
/// spread at a time).
public typealias StageFlow = EmbedPDFBindings.StageFlow
/// How pages are arranged: `.vertical`, `.horizontal` or `.grid`.
public typealias StageLayout = EmbedPDFBindings.StageLayout
/// Whether a move glides (`.smooth`) or jumps (`.instant`).
public typealias StageScrollBehavior = EmbedPDFBindings.StageScrollBehavior
/// Grid columns: `.square` (the square root of the page count, rounded up),
/// `.auto` (as many as fit), or a fixed `.count`.
public typealias StageGridColumns = EmbedPDFBindings.StageGridColumns
/// Space between pages: `.world` units, which grow with zoom, or `.px`, fixed
/// viewport points.
public typealias StageGap = EmbedPDFBindings.StageGap
/// One axis of where a page lands: an alignment, or `.keep` to leave this
/// axis where it is.
public typealias StageArrivalAlignValue = EmbedPDFBindings.StageArrivalAlignValue
/// Where a page lands on each axis when you go to it: the `arrivalAlign`
/// setting.
public typealias StageArrivalAlignment = EmbedPDFBindings.StageArrivalAlignment
/// A per-call override of `arrivalAlign` for some axes. A `nil` axis uses
/// the setting.
public typealias StagePartialArrivalAlignment = EmbedPDFBindings.StagePartialArrivalAlignment
/// Every stage setting.
///
/// `zoom` is the zoom intent, kept within `minZoom` and `maxZoom` (1 is 100%).
/// `padding` is viewport points around the pages, and `viewRotation` degrees
/// clockwise. `viewUnitsPerPoint` is viewport points per PDF point at 100%.
/// The four alignment settings decide where a page lands (`arrivalAlign`),
/// what stays put on a button zoom (`zoomAlign`) and on a resize
/// (`anchorAlign`), and where content rests when it all fits (`fitAlign`).
public typealias StageSettings = EmbedPDFBindings.StageSettings
/// Some stage settings, for `StageCapability.updateSettings(_:)`, a
/// ``StageConfig``, or a responsive rule. A `nil` field leaves that setting
/// alone; a value replaces it whole.
public typealias StageSettingsPatch = EmbedPDFBindings.StageSettingsPatch
/// A stage setting's name, as ``StageSettingsChangedEvent`` lists the ones
/// that changed.
public typealias StageSettingKey = EmbedPDFBindings.StageSettingKey
/// The viewport's orientation in a ``StageBoxQuery``: `.portrait` or
/// `.landscape`.
public typealias StageOrientation = EmbedPDFBindings.StageOrientation
/// A query on the viewport's size, in viewport points. Bounds are inclusive,
/// every field is optional, and all the fields you set must match.
public typealias StageBoxQuery = EmbedPDFBindings.StageBoxQuery
/// When the viewport matches `when`, apply `settings` on top of the base
/// settings. Later rules win per setting. A rule without settings is a named
/// query for `StageCapability.matchesRule(_:)`.
public typealias StageResponsiveRule = EmbedPDFBindings.StageResponsiveRule
/// A page's sizes and scales as one view shows it.
///
/// `rotation` is degrees clockwise. The view, content and device sizes are the
/// page on screen, in viewport points and device pixels. `renderScale` is
/// device pixels per PDF point, the scale to render the page at; `zoom` is the
/// zoom level.
public typealias StagePageTransform = EmbedPDFBindings.StagePageTransform
/// A laid-out page: its ref and index, its box in world space (`x`, `y`,
/// `width`, `height`), its rotation, its device-snapped origin on screen in
/// viewport points (`screenX`, `screenY`), its ``StagePageTransform``, and the
/// part on screen as `visibleRect`, in unrotated page points.
public typealias StageVisiblePage = EmbedPDFBindings.StageVisiblePage
/// What the view is looking at on a page, with the zoom intent. Pass it back
/// as ``StageGoToOptions``'s `viewpoint` to return to the same spot.
public typealias StageViewpoint = EmbedPDFBindings.StageViewpoint
/// Every setting and the position, as one value you can store.
///
/// `cursor` is the current page's index, and `nil` restores page 0. Restore it
/// with `StageCapability.applyViewState(_:)`, or from a
/// ``StageInitialViewProvider`` when the document opens.
public typealias StageViewState = EmbedPDFBindings.StageViewState
/// Scroll offsets, in viewport points: absolute for `scrollTo(_:)` and
/// relative for `scrollBy(_:)`. A `nil` axis stays where it is.
public typealias StageScrollToOptions = EmbedPDFBindings.StageScrollToOptions
/// How a page navigation moves: glide or jump (`behavior`), a ``StageViewpoint``
/// to restore instead of a fresh placement, and a per-call `arrivalAlign`.
public typealias StageGoToOptions = EmbedPDFBindings.StageGoToOptions
/// A named place on one axis for a reveal: `.keep` leaves the axis, and
/// `.start`, `.center` and `.end` place the spot there.
public typealias StageRevealWord = EmbedPDFBindings.StageRevealWord
/// One axis of a reveal's placement: a ``StageRevealWord``, or a fraction of
/// the viewport.
public typealias StageRevealAnchorValue = EmbedPDFBindings.StageRevealAnchorValue
/// Where a reveal places its spot on each axis. A `nil` axis uses the
/// default.
public typealias StageRevealAnchor = EmbedPDFBindings.StageRevealAnchor
/// The zoom a reveal lands at: `.keep`, `.fit`, `.fitWidth`, `.fitHeight`,
/// or a fixed `.level`.
public typealias StageRevealZoom = EmbedPDFBindings.StageRevealZoom
/// What `StageCapability.reveal(_:options:)` brings into view.
///
/// `rect` is a spot on the page, in page space (`nil` is the whole page). With
/// none of `rect`, `zoom` and `anchor` set, the reveal is the smallest move that
/// brings the page into view.
public typealias StageRevealOptions = EmbedPDFBindings.StageRevealOptions
/// The page under a viewport point: its ref, the point on it in page space,
/// the view's `scale` there, the page's display `rotation` in degrees, and the
/// zoom level.
public typealias StagePageHit = EmbedPDFBindings.StagePageHit
/// The zoom intent's mode: a fit `.mode`, or `.custom` for a fixed level,
/// page width or page height, as after a pinch.
public typealias StageZoomMode = EmbedPDFBindings.StageZoomMode
/// What `StageCapability.zoomTo(_:around:)` zooms to: a `.level` (1 is 100%) or
/// a ``ZoomSpec``.
public typealias StageZoomTarget = EmbedPDFBindings.StageZoomTarget
/// Supplies a document's first view, such as a saved position.
///
/// The stage asks its providers on the viewer's kernel thread when it first
/// places the document, highest priority first, and the first non-`nil`
/// ``StageViewState`` wins. A provider that throws is reported and counts as
/// `nil`.
public typealias StageInitialViewProvider = EmbedPDFBindings.StageInitialViewProvider
/// What ``StageCapability/events`` delivers: `.pageChanged`, `.zoomChanged`,
/// `.cameraChanged`, `.motionEnded`, `.settingsChanged` or `.viewportChanged`,
/// each carrying its event record.
public typealias StageEvent = EmbedPDFBindings.StageEvent
/// Another page became the current one: the page that fills most of the
/// view, and the first of a spread.
public typealias StagePageChangedEvent = EmbedPDFBindings.StagePageChangedEvent
/// The zoom level changed, from `previousLevel` to `level`, with the zoom
/// intent's mode.
public typealias StageZoomChangedEvent = EmbedPDFBindings.StageZoomChangedEvent
/// The view moved. It fires once per camera write, not once per frame.
public typealias StageCameraChangedEvent = EmbedPDFBindings.StageCameraChangedEvent
/// A glide or a fling came to rest, or was stopped: the time for anything
/// expensive.
public typealias StageMotionEndedEvent = EmbedPDFBindings.StageMotionEndedEvent
/// A setting changed, by you or by a responsive rule: the settings now, and
/// the keys that changed.
public typealias StageSettingsChangedEvent = EmbedPDFBindings.StageSettingsChangedEvent
/// The viewport changed size, in viewport points.
public typealias StageViewportChangedEvent = EmbedPDFBindings.StageViewportChangedEvent

/// A document's viewport lens: camera, zoom, scroll, layout and
/// navigation. Get one with `PDFViewer.stage(for:)`; the viewer needs
/// `ViewerConfig(stage: StageConfig())`. It keeps the viewer alive. After
/// its document closes, every call throws `instance-closed`.
///
/// `setCamera`, `panBy`, `scrollBy` and `zoomAround` return at once and run
/// in order; their errors arrive on `PDFViewer.observeReportedErrors()`.
public struct StageCapability: Sendable {
  /// The number of pages the stage lays out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pageCount() async throws(PDFError) -> Int {
    try await bridged { try await handle.pageCount() }.toInt("page count")
  }

  /// The number of pages as a `UInt32`, from before `pageCount()` returned an
  /// `Int`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "pageCount() returns an Int.")
  @_disfavoredOverload
  public func pageCount() async throws(PDFError) -> UInt32 {
    try await bridged { try await handle.pageCount() }
  }

  /// Where the view is now, as a destination that keeps the zoom, or `nil`
  /// before a page is on screen.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentDestination() async throws(PDFError) -> StagePageDestination? {
    try await bridged { try await handle.currentDestination() }
  }

  /// Goes where a destination says, as a link or a bookmark does. It can
  /// change the zoom when the destination asks.
  ///
  /// - Parameters:
  ///   - destination: Where to go: a page and, if it has one, a spot and a
  ///     zoom on it.
  ///   - behavior: Glide or jump. `nil` uses the `scrollBehavior` setting.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func goToDestination(_ destination: StagePageDestination, behavior: StageScrollBehavior? = nil) async throws(PDFError) {
    try await bridged { try await handle.goToDestination(destination: destination, behavior: behavior) }
  }

  /// Whether the zoom is below `maxZoom`, so `zoomIn()` moves.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canZoomIn() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canZoomIn() }
  }

  /// Whether the zoom is above `minZoom`, so `zoomOut()` moves.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canZoomOut() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canZoomOut() }
  }

  let handle: StageHandle
  let viewer: PDFViewer

  // MARK: Read

  /// The camera: the world point at the viewport's top-left corner, and the
  /// zoom.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func camera() async throws(PDFError) -> Camera { try await bridged { try await handle.camera() } }
  /// The viewport's size in viewport points, as last reported with
  /// `setViewportSize(_:)`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func viewportSize() async throws(PDFError) -> Size { try await bridged { try await handle.viewportSize() } }
  /// The view as a native scroll view would see it, in viewport points.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func scrollMetrics() async throws(PDFError) -> StageScrollMetrics { try await bridged { try await handle.scrollMetrics() } }
  /// The pages on screen, each with where it sits and the part of it that
  /// shows.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func visiblePages() async throws(PDFError) -> [StageVisiblePage] { try await bridged { try await handle.visiblePages() } }
  /// Whether any part of the page is on screen. `false` for a page the
  /// document doesn't have.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isPageVisible(_ page: PageRef) async throws(PDFError) -> Bool { try await bridged { try await handle.isPageVisible(page: page) } }
  /// The current page's zero-based index: the page that fills most of the
  /// view, and the first of a spread.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentPageIndex() async throws(PDFError) -> Int {
    try await bridged { try await handle.currentPageIndex() }.toInt("current page index")
  }
  /// The current page's index as a `UInt32`, from before
  /// `currentPageIndex()` returned an `Int`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "currentPageIndex() returns an Int.")
  @_disfavoredOverload
  public func currentPageIndex() async throws(PDFError) -> UInt32 { try await bridged { try await handle.currentPageIndex() } }
  /// The current page, or `nil` before the document has pages.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentPage() async throws(PDFError) -> PageRef? { try await bridged { try await handle.currentPage() } }
  /// The pages of the spread the current page is in, or the current page
  /// alone, at any zoom.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentItemPages() async throws(PDFError) -> [PageInfo] { try await bridged { try await handle.currentItemPages() } }
  /// Pages navigation steps past: the current item when it fits across
  /// the viewport, otherwise the current page alone.
  public func currentPages() async throws(PDFError) -> [PageInfo] { try await bridged { try await handle.currentPages() } }

  /// Start the zoom tool's box in viewport points.
  public func beginZoomDrag(at point: Point) async throws(PDFError) {
    try await bridged { try await handle.beginZoomDrag(point: point) }
  }

  /// Moves the zoom tool's box to a point, in viewport points.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func moveZoomDrag(to point: Point) async throws(PDFError) {
    try await bridged { try await handle.moveZoomDrag(point: point) }
  }

  /// Zoom into the box, or one step for a click (out with `zoomOut`).
  /// Leaving `zoomOut` out is `false`, as in the engine
  /// (`StageCapability::end_zoom_drag` in
  /// `crates/plugins/stage/src/navigation/zoom_drag.rs`).
  public func endZoomDrag(zoomOut: Bool = false) async throws(PDFError) {
    try await bridged { try await handle.endZoomDrag(zoomOut: zoomOut) }
  }

  /// `nil` is `false`.
  @available(*, deprecated, message: "Pass a Bool: leave zoomOut out for nil, which is false.")
  public func endZoomDrag(zoomOut: Bool?) async throws(PDFError) {
    try await bridged { try await handle.endZoomDrag(zoomOut: zoomOut) }
  }

  /// Drops the zoom tool's box without zooming.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func cancelZoomDrag() async throws(PDFError) {
    try await bridged { try await handle.cancelZoomDrag() }
  }

  /// The zoom tool's box in viewport points, or `nil` before the drag passes
  /// its threshold.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomBox() async throws(PDFError) -> Rect? {
    try await bridged { try await handle.zoomBox() }
  }
  /// Where a page is laid out, on screen or not, or `nil` before placement or
  /// for a page the document doesn't have.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pageFrame(_ page: PageRef) async throws(PDFError) -> StageVisiblePage? { try await bridged { try await handle.pageFrame(page: page) } }
  /// The page under a viewport point, with the point on that page, or `nil`
  /// over the space between pages.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func page(at point: Point) async throws(PDFError) -> StagePageHit? { try await bridged { try await handle.pageAt(point: point) } }
  /// Converts a viewport point to a point on the page, in page space. The
  /// result isn't clamped to the page.
  ///
  /// Returns `nil` when the page isn't on screen or isn't in the document.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func viewportToPage(_ page: PageRef, _ point: Point) async throws(PDFError) -> Point? { try await bridged { try await handle.viewportToPage(page: page, point: point) } }
  /// Converts a page-space point to world space, or `nil` when the page isn't
  /// laid out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pageToWorld(_ page: PageRef, _ point: Point) async throws(PDFError) -> Point? { try await bridged { try await handle.pageToWorld(page: page, point: point) } }
  /// Converts a page-space box to its bounding box in viewport points, or
  /// `nil` when the page isn't laid out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pageRectToViewport(_ page: PageRef, _ rect: Rect) async throws(PDFError) -> Rect? { try await bridged { try await handle.pageRectToViewport(page: page, rect: rect) } }
  /// Converts a world point to viewport points through the camera.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func worldToViewport(_ point: Point) async throws(PDFError) -> Point { try await bridged { try await handle.worldToViewport(point: point) } }
  /// Converts a viewport point to world space through the camera.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func viewportToWorld(_ point: Point) async throws(PDFError) -> Point { try await bridged { try await handle.viewportToWorld(point: point) } }
  /// Converts a page-space point to viewport points, or `nil` when the page
  /// isn't laid out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pageToViewport(_ page: PageRef, _ point: Point) async throws(PDFError) -> Point? { try await bridged { try await handle.pageToViewport(page: page, point: point) } }
  /// How the view is turned, in degrees clockwise: 0, 90, 180 or 270.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func viewRotation() async throws(PDFError) -> Double { try await bridged { try await handle.viewRotation() } }
  /// The zoom as a number: 1 is 100%.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomLevel() async throws(PDFError) -> Double { try await bridged { try await handle.zoomLevel() } }
  /// The zoom intent's mode: a fit mode, or `.custom` after a pinch or an
  /// exact level.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomMode() async throws(PDFError) -> StageZoomMode { try await bridged { try await handle.zoomMode() } }
  /// What the view is looking at on the current page, with the zoom, to pass
  /// back through ``StageGoToOptions``'s `viewpoint`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func viewpoint() async throws(PDFError) -> StageViewpoint { try await bridged { try await handle.viewpoint() } }

  // MARK: Motion

  /// Starts momentum from a release velocity.
  ///
  /// - Parameters:
  ///   - velocityX: Viewport points per second across.
  ///   - velocityY: Viewport points per second down.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fling(velocityX: Double, velocityY: Double) async throws(PDFError) { try await bridged { try await handle.fling(velocityX: velocityX, velocityY: velocityY) } }
  /// Whether a glide or a fling is running.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isMoving() async throws(PDFError) -> Bool { try await bridged { try await handle.isMoving() } }
  /// Pans by a wheel delta in viewport points, signed like `panBy`.
  /// Pass `timeMs` from a monotonic clock. Returns `false` when
  /// `scrollChaining` hands the wheel to the surrounding view
  /// (`StageCapability::wheel_by` in `crates/plugins/stage/src/camera/wheel.rs`).
  public func wheelBy(dx: Double, dy: Double, timeMs: Double) async throws(PDFError) -> Bool { try await bridged { try await handle.wheelBy(dx: dx, dy: dy, timeMs: timeMs) } }
  /// Stops a running glide or fling where it is.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func stopMotion() async throws(PDFError) { try await bridged { try await handle.stopMotion() } }
  /// Moves the view to `camera` at once.
  ///
  /// It returns at once and runs in order with the other calls. An error
  /// arrives on `PDFViewer.observeReportedErrors()`.
  public func setCamera(_ camera: Camera) { handle.setCamera(camera: camera) }
  /// Moves the view by `dx` and `dy` viewport points.
  ///
  /// It returns at once and runs in order with the other calls. An error
  /// arrives on `PDFViewer.observeReportedErrors()`.
  public func panBy(dx: Double, dy: Double) { handle.panBy(dx: dx, dy: dy) }
  /// Scrolls to absolute offsets in the scroll range, in viewport points. It
  /// jumps unless `options.behavior` is `.smooth`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func scrollTo(_ options: StageScrollToOptions) async throws(PDFError) { try await bridged { try await handle.scrollTo(options: options) } }
  /// Scrolls by relative offsets, in viewport points.
  ///
  /// It returns at once and runs in order with the other calls. An error
  /// arrives on `PDFViewer.observeReportedErrors()`.
  public func scrollBy(_ options: StageScrollToOptions) { handle.scrollBy(options: options) }
  /// Multiplies the zoom by `factor`, holding `point`, in viewport points,
  /// where it is.
  ///
  /// It returns at once and runs in order with the other calls. An error
  /// arrives on `PDFViewer.observeReportedErrors()`.
  public func zoomAround(_ point: Point, factor: Double) { handle.zoomAround(point: point, factor: factor) }
  /// Open a direct-manipulation bracket. `elastic` turns on rubber-band
  /// overscroll for it; leaving it out is `false`, as in the engine
  /// (`StageCapability::begin_gesture` in
  /// `crates/plugins/stage/src/camera/gestures.rs`).
  public func beginGesture(elastic: Bool = false) async throws(PDFError) { try await bridged { try await handle.beginGesture(elastic: elastic) } }
  /// `nil` is `false`.
  @available(*, deprecated, message: "Pass a Bool: leave elastic out for nil, which is false.")
  public func beginGesture(elastic: Bool?) async throws(PDFError) { try await bridged { try await handle.beginGesture(elastic: elastic) } }
  /// Closes the bracket `beginGesture(elastic:)` opened. Without an open
  /// bracket it does nothing.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func endGesture() async throws(PDFError) { try await bridged { try await handle.endGesture() } }

  // MARK: Navigation

  /// An index below zero or past `UInt32.max` throws `invalid-input`.
  public func goToPageIndex(_ index: Int, options: StageGoToOptions? = nil) async throws(PDFError) {
    let index: UInt32 = try index.toWire("page index")
    try await bridged { try await handle.goToPageIndex(index: index, options: options) }
  }
  /// Goes to a page by index, taking the index as a `UInt32`. A past-the-end
  /// index lands on the last page.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass an Int: goToPageIndex(_:options:) takes an Int index.")
  @_disfavoredOverload
  public func goToPageIndex(_ index: UInt32, options: StageGoToOptions? = nil) async throws(PDFError) { try await bridged { try await handle.goToPageIndex(index: index, options: options) } }
  /// Goes to a page. The page lands where `arrivalAlign` says, or where
  /// `options` says for this call.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func goToPage(_ page: PageRef, options: StageGoToOptions? = nil) async throws(PDFError) { try await bridged { try await handle.goToPage(page: page, options: options) } }
  /// Goes to the first page.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func goToFirstPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await bridged { try await handle.goToFirstPage(options: options) } }
  /// Goes to the last page.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func goToLastPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await bridged { try await handle.goToLastPage(options: options) } }
  /// Whether there's a page after the pages you're on.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canGoNext() async throws(PDFError) -> Bool { try await bridged { try await handle.canGoNext() } }
  /// Whether there's a page before the pages you're on.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canGoPrevious() async throws(PDFError) -> Bool { try await bridged { try await handle.canGoPrevious() } }
  /// Goes past the pages you're on to the next one: the next page, or the
  /// next spread while a spread fits across the view.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func nextPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await bridged { try await handle.nextPage(options: options) } }
  /// Goes back past the pages you're on: the previous page, or the previous
  /// spread while a spread fits across the view.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func previousPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await bridged { try await handle.previousPage(options: options) } }
  /// Goes back to the first page, keeping the zoom intent.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func resetView() async throws(PDFError) { try await bridged { try await handle.resetView() } }
  /// Brings a page, or a spot on it, into view.
  ///
  /// Without `rect`, `zoom` or `anchor` in `options`, it scrolls only when the
  /// page is off screen and leaves the current page alone. With any of them, it
  /// lands on that spot and the current page follows.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func reveal(_ page: PageRef, options: StageRevealOptions? = nil) async throws(PDFError) { try await bridged { try await handle.reveal(page: page, options: options) } }
  /// An index below zero or past `UInt32.max` throws `invalid-input`.
  public func revealIndex(_ index: Int, options: StageRevealOptions? = nil) async throws(PDFError) {
    let index: UInt32 = try index.toWire("page index")
    try await bridged { try await handle.revealIndex(index: index, options: options) }
  }
  /// Reveals a page by index, taking the index as a `UInt32`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass an Int: revealIndex(_:options:) takes an Int index.")
  @_disfavoredOverload
  public func revealIndex(_ index: UInt32, options: StageRevealOptions? = nil) async throws(PDFError) { try await bridged { try await handle.revealIndex(index: index, options: options) } }

  // MARK: Settings

  /// The settings in effect, responsive rules included.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func settings() async throws(PDFError) -> StageSettings { try await bridged { try await handle.settings() } }
  /// Goes back to the settings the plugin was registered with, and fires
  /// `.settingsChanged` on ``events``.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func resetSettings() async throws(PDFError) { try await bridged { try await handle.resetSettings() } }
  /// Changes some settings in one update that keeps the view on the same
  /// page. A responsive rule that matches still wins on the settings it names.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func updateSettings(_ patch: StageSettingsPatch) async throws(PDFError) { try await bridged { try await handle.updateSettings(patch: patch) } }
  /// Replaces the responsive rules and applies them again.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func setResponsiveRules(_ rules: [StageResponsiveRule]) async throws(PDFError) { try await bridged { try await handle.setResponsiveRules(rules: rules) } }
  /// Whether the named responsive rule matches the viewport now.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func matchesRule(_ name: String) async throws(PDFError) -> Bool { try await bridged { try await handle.matchesRule(name: name) } }
  /// The names of the responsive rules that match now, in order.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activeRules() async throws(PDFError) -> [String] { try await bridged { try await handle.activeRules() } }
  /// Restores a saved ``StageViewState``: its settings, with the responsive
  /// rules applied on top, then its position.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func applyViewState(_ view: StageViewState) async throws(PDFError) { try await bridged { try await handle.applyViewState(view: view) } }

  // MARK: Zoom

  /// Steps the double-tap zoom ladder around a viewport point: automatic, fit
  /// width, then 2.5 times automatic, and around again.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func doubleTapZoom(_ point: Point) async throws(PDFError) { try await bridged { try await handle.doubleTapZoom(point: point) } }
  /// Zooms in to the next round level, around the `zoomAlign` point.
  ///
  /// - Throws: A ``PDFError`` in paged flow when the document has no page, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomIn() async throws(PDFError) { try await bridged { try await handle.zoomIn() } }
  /// Zooms out to the next round level, around the `zoomAlign` point.
  ///
  /// - Throws: A ``PDFError`` in paged flow when the document has no page, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomOut() async throws(PDFError) { try await bridged { try await handle.zoomOut() } }
  /// Zooms to a level or a zoom spec.
  ///
  /// - Parameters:
  ///   - target: A zoom level, or a zoom spec such as fit width.
  ///   - around: For a zoom level, this viewport point stays fixed. With `nil`, the level
  ///     updates the zoom intent. A zoom spec ignores `around`.
  ///
  /// - Throws: A ``PDFError`` when `around` is set, the target is a zoom
  ///   level, and the document has no page in paged flow, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomTo(_ target: StageZoomTarget, around: Point? = nil) async throws(PDFError) { try await bridged { try await handle.zoomTo(target: target, around: around) } }
  /// Multiplies the zoom: 1.25 is 25% closer.
  ///
  /// - Parameters:
  ///   - factor: What to multiply the zoom by.
  ///   - around: A viewport point that stays put. `nil` is the `zoomAlign`
  ///     point.
  ///
  /// - Throws: A ``PDFError`` in paged flow when the document has no page, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomBy(_ factor: Double, around: Point? = nil) async throws(PDFError) { try await bridged { try await handle.zoomBy(factor: factor, around: around) } }
  /// Switches to the fit-width mode, which keeps applying when the viewport
  /// resizes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fitWidth() async throws(PDFError) { try await bridged { try await handle.fitWidth() } }
  /// Switches to the fit-page mode, which keeps the whole page in view when
  /// the viewport resizes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fitPage() async throws(PDFError) { try await bridged { try await handle.fitPage() } }
  /// Switches to the fit-all mode, which keeps every page in view.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fitAll() async throws(PDFError) { try await bridged { try await handle.fitAll() } }
  /// Switches to the automatic mode: fit the width, but never past 100%.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fitAutomatic() async throws(PDFError) { try await bridged { try await handle.fitAutomatic() } }
  /// Turns how the pages are shown, without changing the file.
  ///
  /// - Parameter degrees: Clockwise: 0, 90, 180 or 270.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func setViewRotation(_ degrees: Double) async throws(PDFError) { try await bridged { try await handle.setViewRotation(degrees: degrees) } }
  /// Turns the view a quarter turn: clockwise for 90, counterclockwise for any
  /// other value.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func rotateViewBy(_ delta: Double) async throws(PDFError) { try await bridged { try await handle.rotateViewBy(delta: delta) } }

  // MARK: Lifecycle

  /// Reports the viewport's size, in viewport points.
  ///
  /// The first size with both sides positive places the document, once it
  /// has pages. After
  /// that, a size with no area, or the same size, keeps the view, and a real
  /// resize keeps the anchored spot and applies fit modes again.
  ///
  /// - Throws: A ``PDFError`` on a real resize when the stage can't resolve the
  ///   anchored spot to a page, or ``PDFError/Code/instanceClosed`` when the document
  ///   is closed.
  public func setViewportSize(_ size: Size) async throws(PDFError) { try await bridged { try await handle.setViewportSize(size: size) } }
  /// Reports the device pixels per viewport point, such as the screen's
  /// scale. A ratio that isn't positive, or doesn't change, is ignored.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func setDevicePixelRatio(_ ratio: Double) async throws(PDFError) { try await bridged { try await handle.setDevicePixelRatio(ratio: ratio) } }
  /// Applies the zoom intent to the current layout again, keeping the
  /// anchored spot. Before the first placement it does nothing.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func refit() async throws(PDFError) { try await bridged { try await handle.refit() } }
  /// Every setting and the position, as one value you can store and pass to
  /// ``applyViewState(_:)``.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func viewState() async throws(PDFError) -> StageViewState { try await bridged { try await handle.viewState() } }
  /// This view's id: the stage plugin id it registered under. Pointer
  /// samples carry it as `source`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func lensId() async throws(PDFError) -> String { try await bridged { try await handle.lensId() } }

  /// `provider` is asked on the viewer's kernel thread when the stage
  /// first places this document.
  public func provideInitialView(_ provider: some StageInitialViewProvider, priority: Double = 0)
    async throws(PDFError) -> Registration
  {
    Registration(handle: try await bridged { try await handle.provideInitialView(priority: priority, provider: provider) })
  }

  /// Places the document now: asks the initial-view providers, highest
  /// priority first, then lands any navigation asked for before placement.
  ///
  /// The first `setViewportSize(_:)` with a real size places the document for
  /// you.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func placeInitial() async throws(PDFError) { try await bridged { try await handle.placeInitial() } }

  /// Let a pan tool drag this lens: registers the stage's pan-scroll
  /// handler with the document's pointer hub, scoped to `lensId()`, as the
  /// web's `<Stage>` does. `panFallback` lets any other tool pan over the
  /// gaps between pages; leaving it out is `true`, as in the engine
  /// (`create_scroll_handler` in `crates/plugins/stage/src/scroll_handler.rs`).
  /// Throws `unsupported` without `ViewerConfig(interaction: true)`.
  public func registerScrollHandler(panFallback: Bool = true) async throws(PDFError) -> Registration {
    Registration(handle: try await bridged { try await handle.registerScrollHandler(panFallback: panFallback) })
  }

  /// `nil` is `true`.
  @available(*, deprecated, message: "Pass a Bool: leave panFallback out for nil, which is true.")
  public func registerScrollHandler(panFallback: Bool?) async throws(PDFError) -> Registration {
    Registration(handle: try await bridged { try await handle.registerScrollHandler(panFallback: panFallback) })
  }

  /// Finishes when the document closes (at once if it already has) or the
  /// viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<StageEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: StageEventListener where Event == StageEvent {
  func onEvent(event: StageEvent) { continuation.yield(event) }
  func onEnd() { continuation.finish() }
}

extension PDFViewer {
  /// The viewport of an open document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.stage` isn't
  ///   set, ``PDFError/Code/notFound`` when the viewer has no such document,
  ///   ``PDFError/Code/notReady`` when it hasn't finished opening, or
  ///   ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func stage(for document: DocumentInfo) async throws(PDFError) -> StageCapability {
    let handle = try await bridged { try await host.stage(documentId: document.id) }
    return StageCapability(handle: handle, viewer: self)
  }
}
