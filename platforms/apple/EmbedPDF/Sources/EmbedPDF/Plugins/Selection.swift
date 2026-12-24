public import EmbedPDFBindings

/// The selection plugin's settings as they stand. `dragThresholdPx` is how
/// far, in viewport pixels, a press travels before it becomes a selecting
/// drag (4 by default). `color` is a CSS colour for selected text, `nil` for
/// the viewer's accent at 35%. `handles` styles the grips. They're shared by
/// every document the viewer opens.
public typealias SelectionSettings = EmbedPDFBindings.SelectionSettings
/// A change to ``SelectionSettings`` for
/// ``SelectionCapability/updateSettings(_:)``. `clearColor` sets `color` back
/// to `nil`, the accent, whatever `color` says; otherwise a `nil` field keeps
/// its value.
public typealias SelectionSettingsPatch = EmbedPDFBindings.SelectionSettingsPatch
/// The grips at a selection's ends on touch screens: `color`, a CSS colour
/// or `nil` for the viewer's accent, and `shadow`, a CSS `box-shadow`.
public typealias SelectionHandleSettings = EmbedPDFBindings.SelectionHandleSettings
/// A change to ``SelectionHandleSettings``. `clearColor` sets `color` back
/// to `nil`, whatever `color` says; otherwise a `nil` field keeps its value.
public typealias SelectionHandleSettingsPatch = EmbedPDFBindings.SelectionHandleSettingsPatch

/// A position in a page's character space: the `page`, and `index`, a
/// PDFium character index, not an offset into a Swift `String`.
public typealias SelectionTextPosition = EmbedPDFBindings.SelectionTextPosition
/// A half-open range of characters in document order, from `start` up to
/// but not including `end`. It can span pages.
public typealias SelectionTextRange = EmbedPDFBindings.SelectionTextRange
/// What `select(_:)` takes: `.range(range:)`, which can cross pages, or
/// `.span(page:start:count:)`, `count` characters from `start` on one page,
/// the shape of a ``SearchHit``.
public typealias SelectionInput = EmbedPDFBindings.SelectionInput
/// One visual line of a selection, in page space (top-left origin, y
/// down): `quad`, its corners named in the line's own frame; `rect`, the
/// quad's bounds; and `advance`, the reading direction along the baseline,
/// `1` or `-1`.
public typealias SelectionSegment = EmbedPDFBindings.SelectionSegment
/// One end of a selection, on its boundary glyph's own cell, in page space:
/// the `page`, the glyph's `glyphQuad`, `advance`, the reading direction of
/// its line (`1` is the quad frame's +x), and `rect`, the cell's bounds.
public typealias SelectionEndpoint = EmbedPDFBindings.SelectionEndpoint
/// Where floating UI for the selection, such as a copy menu, attaches: a
/// `page` and the selection's union box on it, `bounds`, in page space. The
/// page is the selection's end page, or else the last page with segments.
public typealias SelectionAnchor = EmbedPDFBindings.SelectionAnchor
/// `.forward` when the selection ends after where it began, `.backward`
/// when it ends before, as a drag back up the page does.
public typealias SelectionDirection = EmbedPDFBindings.SelectionDirection
/// One selected page in a ``SelectionSnapshot``, with its `segments`.
public typealias SelectionSnapshotPage = EmbedPDFBindings.SelectionSnapshotPage
/// Everything a selection overlay draws: the selected `pages` and their
/// segments, the `start` and `end` boundaries, the `direction`, and `range`.
///
/// `range` is `nil` with nothing selected, and otherwise a valid
/// `select(_:)` input. A boundary's index can run past its page's character
/// count until that page's geometry loads; `select(_:)` and
/// `readText(in:)` clamp it.
public typealias SelectionSnapshot = EmbedPDFBindings.SelectionSnapshot
/// What ``SelectionCapability/events`` delivers: `.changed` when the range
/// or its segments change, `.committed` when a gesture ends with a
/// selection, and `.cleared` when the selection goes from a range to
/// nothing.
public typealias SelectionEvent = EmbedPDFBindings.SelectionEvent
/// The selection changed: its `range`, `nil` with nothing selected, and the
/// `pages` that carry a segment now.
public typealias SelectionChangedEvent = EmbedPDFBindings.SelectionChangedEvent
/// A selection gesture ended with `range` selected. `select(_:)` and the
/// other select calls never fire it; only `endGesture()` does.
public typealias SelectionCommittedEvent = EmbedPDFBindings.SelectionCommittedEvent

/// A document's text selection: select by range, span, word, line or
/// page; read its geometry and its text. Get one with
/// `PDFViewer.selection(for:)`; the viewer needs
/// `ViewerConfig(interaction: true, selection: true)`. It keeps the viewer
/// alive. After its document closes, every call throws `instance-closed`.
///
/// Indices are PDFium character indices, the space search hits use, not
/// offsets into a Swift `String`.
public struct SelectionCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> SelectionSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: SelectionSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: SelectionHandle
  let viewer: PDFViewer

  /// Whether selection geometry is served (`doc.text.select`).
  public func canSelect() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canSelect() }
  }

  /// Whether text extraction is served (`doc.text.copy`).
  public func canCopy() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canCopy() }
  }

  /// Selects a range, or a span on one page. An empty range clears the
  /// selection.
  ///
  /// - Parameter input: A range, which can cross pages, or a span of
  ///   characters on one page.
  /// - Throws: ``PDFError/Code/permissionDenied`` without `doc.text.select`,
  ///   ``PDFError/Code/notFound`` for a page that isn't in the document, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func select(_ input: SelectionInput) async throws(PDFError) {
    try await bridged { try await handle.select(input: input) }
  }

  /// Select a search hit's characters.
  public func select(_ hit: SearchHit) async throws(PDFError) {
    try await select(.span(page: hit.page, start: Int64(hit.start), count: Int64(hit.count)))
  }

  /// Selects every character of the document.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` without `doc.text.select`, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func selectAll() async throws(PDFError) {
    try await bridged { try await handle.selectAll() }
  }

  /// Selects every character on one page.
  ///
  /// - Parameter page: The page to select.
  /// - Throws: ``PDFError/Code/permissionDenied`` without `doc.text.select`,
  ///   ``PDFError/Code/notFound`` for a page that isn't in the document, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func selectPage(_ page: PageRef) async throws(PDFError) {
    try await bridged { try await handle.selectPage(page: page) }
  }

  /// False when the point has no selectable text.
  public func selectWord(at point: Point, on page: PageRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.selectWordAt(page: page, point: point) }
  }

  /// Selects the visual line under a point.
  ///
  /// - Parameters:
  ///   - point: A point in page space (top-left origin, y down).
  ///   - page: The page the point is on.
  /// - Returns: `false` when the point has no selectable text, including when
  ///   the page's text geometry hasn't loaded yet.
  /// - Throws: ``PDFError/Code/permissionDenied`` without `doc.text.select`,
  ///   ``PDFError/Code/notFound`` for a page that isn't in the document, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func selectLine(at point: Point, on page: PageRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.selectLineAt(page: page, point: point) }
  }

  /// Moves the selection's far end to a point, keeping where it began. With
  /// nothing selected, or off text, it does nothing. On a page whose text
  /// geometry hasn't loaded, it starts the load and returns. Call again once
  /// the geometry is ready to extend the selection.
  ///
  /// - Parameters:
  ///   - point: A point in page space (top-left origin, y down).
  ///   - page: The page the point is on.
  /// - Throws: ``PDFError/Code/permissionDenied`` without `doc.text.select`,
  ///   ``PDFError/Code/notFound`` for a page that isn't in the document, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func extend(to point: Point, on page: PageRef) async throws(PDFError) {
    try await bridged { try await handle.extendTo(page: page, point: point) }
  }

  /// Clears the selection. It needs no permission.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func clear() async throws(PDFError) {
    try await bridged { try await handle.clear() }
  }

  /// Whether anything is selected.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func hasSelection() async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasSelection() }
  }

  /// Everything an overlay draws for the selection: per-page segments, the
  /// two ends, the direction and the range.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func snapshot() async throws(PDFError) -> SelectionSnapshot {
    try await bridged { try await handle.snapshot() }
  }

  /// The selected character range, or `nil` with nothing selected.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func range() async throws(PDFError) -> SelectionTextRange? {
    try await bridged { try await handle.range() }
  }

  /// The pages with at least one selected segment, in document order.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func selectedPages() async throws(PDFError) -> [PageRef] {
    try await bridged { try await handle.selectedPages() }
  }

  /// The selection's visual lines on one page, in page space.
  ///
  /// - Parameter page: The page to read.
  /// - Returns: The page's segments, empty for a page with none, a page whose
  ///   text isn't loaded (see ``ensureLoaded(_:)``) or one that isn't in the
  ///   document.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func segments(on page: PageRef) async throws(PDFError) -> [SelectionSegment] {
    try await bridged { try await handle.segments(page: page) }
  }

  /// The bounds of each of the selection's segments on one page, in page
  /// space.
  ///
  /// - Parameter page: The page to read.
  /// - Returns: The boxes, empty for a page with no segments, a page whose
  ///   text isn't loaded (see ``ensureLoaded(_:)``) or one that isn't in the
  ///   document.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func rects(on page: PageRef) async throws(PDFError) -> [Rect] {
    try await bridged { try await handle.rects(page: page) }
  }

  /// Where floating UI for the selection attaches, or `nil` with nothing
  /// selected or while the text of no selected page is loaded (see
  /// ``ensureLoaded(_:)``). While only the text of the page the selection ends
  /// on is missing, it's on the last selected page that has its text.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func anchor() async throws(PDFError) -> SelectionAnchor? {
    try await bridged { try await handle.anchor() }
  }

  /// The selected text, pages joined with a newline. Throws
  /// `permission-denied` without `doc.text.copy`, `conflict` if the content
  /// changes during the read, and `operation-cancelled` when the task is cancelled.
  public func readText() async throws(PDFError) -> String {
    try await bridgedCancellable { token in try await handle.readText(cancel: token) }
  }

  /// Text for any range, leaving the selection alone.
  public func readText(in range: SelectionTextRange) async throws(PDFError) -> String {
    try await bridgedCancellable { token in try await handle.readTextInRange(range: range, cancel: token) }
  }

  /// Loads a page's text geometry, which hit-testing and drawing need.
  /// It returns once the geometry is loaded, and at once without
  /// `doc.text.select` or for a page that isn't in the document. A failed read
  /// doesn't throw; a later call tries again.
  ///
  /// - Parameter page: The page to load.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func ensureLoaded(_ page: PageRef) async throws(PDFError) {
    try await bridged { try await handle.ensureLoaded(page: page) }
  }

  /// Whether a page's text geometry is loaded and current.
  ///
  /// - Parameter page: The page to check.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isLoaded(_ page: PageRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isLoaded(page: page) }
  }

  /// Whether a point is on or near text, for an I-beam cursor. `false` until
  /// the page's text geometry loads.
  ///
  /// - Parameters:
  ///   - point: A point in page space (top-left origin, y down).
  ///   - page: The page the point is on.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isOverText(_ point: Point, on page: PageRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isOverText(page: page, point: point) }
  }

  /// Marks a pointer gesture that drives the selection as open:
  /// `isSelecting()` is `true` until `endGesture()`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func beginGesture() async throws(PDFError) {
    try await bridged { try await handle.beginGesture() }
  }

  /// False off text.
  public func beginGesture(at point: Point, on page: PageRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.beginGestureAt(page: page, point: point) }
  }

  /// Closes the selecting gesture. `isSelecting()` turns `false` first, and
  /// then, when something is selected, ``SelectionCapability/events``
  /// delivers `.committed`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func endGesture() async throws(PDFError) {
    try await bridged { try await handle.endGesture() }
  }

  /// Whether a selecting gesture is in flight.
  public func isSelecting() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isSelecting() }
  }

  /// Hides or shows the default highlight of selected text, for an app that
  /// draws its own.
  ///
  /// - Parameter visible: `false` hides the highlight; `true` shows it again.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func setHighlightVisible(_ visible: Bool) async throws(PDFError) {
    try await bridged { try await handle.setHighlightVisible(visible: visible) }
  }

  /// Whether the default highlight of selected text shows.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isHighlightVisible() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isHighlightVisible() }
  }

  /// Finishes when the document closes (at once if it already has) or the
  /// viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<SelectionEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: SelectionEventListener where Event == SelectionEvent {
  func onEvent(event: SelectionEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The selection capability for an open document. The viewer needs
  /// `ViewerConfig(interaction: true, selection: true)`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the selection plugin, ``PDFError/Code/notFound`` for a document
  ///   the viewer doesn't hold, ``PDFError/Code/notReady`` when it hasn't
  ///   finished opening, or ``PDFError/Code/instanceClosed`` after the viewer
  ///   shuts down.
  public func selection(for document: DocumentInfo) async throws(PDFError) -> SelectionCapability {
    let handle = try await bridged { try await host.selection(documentId: document.id) }
    return SelectionCapability(handle: handle, viewer: self)
  }
}
