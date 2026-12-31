public import EmbedPDFBindings

/// The redaction plugin's settings as they stand, every field filled in:
/// the `fill` colour painted over a region on apply and the label's
/// `overlayText` style. They are shared by every document the viewer opens.
public typealias RedactionSettings = EmbedPDFBindings.RedactionSettings
/// The label style in ``RedactionSettings``: its CSS hex `color`, its
/// `fontFamily`, and its `fontSize` in points, where 0 fits the label to
/// the region.
public typealias RedactionTextSettings = EmbedPDFBindings.RedactionTextSettings
import Foundation

/// The redaction plugin's registration in `ViewerConfig`, and the patch
/// ``RedactionCapability/updateSettings(_:)`` takes. `fill` is a CSS hex
/// colour, black when `nil`; `overlayText` styles the label, white
/// Helvetica fitted to the region when `nil`. New marks take their look
/// from these settings.
public typealias RedactionConfig = EmbedPDFBindings.RedactionConfig
/// The label style in a ``RedactionConfig``. `color` is a CSS hex colour
/// (white when `nil`), and `fontSize` is in points, where 0 fits the label
/// to the region.
public typealias RedactionOverlayText = EmbedPDFBindings.RedactionOverlayText
/// A pending redaction: a `redact` annotation not yet applied.
///
/// A mark is a view of its annotation, so deleting the annotation removes
/// the mark. `bounds` is in page space, and `pageIndex` is `nil` when the
/// viewer's page list doesn't hold the page. `overlayText` is the label
/// the region shows once applied, and `repeat` tiles it across the region.
public typealias RedactionMark = EmbedPDFBindings.RedactionMark
/// How a mark covers its region: `.area`, a rectangle (from
/// ``RedactionCapability/markArea(_:on:)`` or ``RedactionCapability/markPage(_:)``),
/// or `.text`, per-line quads over text (from a selection or a search hit).
public typealias RedactionMarkKind = EmbedPDFBindings.RedactionMarkKind
/// The other annotations an apply is expected to remove: those whose
/// rectangle overlaps a mark's region. `count` is the length of `refs`.
///
/// It's an estimate made from the annotations the viewer has loaded. The
/// ``RedactionApplyResult`` says what the apply actually removed.
public typealias RedactionCollateral = EmbedPDFBindings.RedactionCollateral
/// A change to a mark's label. `overlayText` sets the label,
/// `clearOverlayText` removes it, and `repeat` tiles it across the region.
/// Leave `overlayText` nil and `clearOverlayText` false to keep the label.
/// `repeat: nil` keeps repetition unchanged. `false` turns it off.
/// Setting `overlayText` and `clearOverlayText` together throws
/// ``PDFError/Code/invalidInput``.
public typealias RedactionLabelPatch = EmbedPDFBindings.RedactionLabelPatch
/// What ``RedactionCapability/unmark(_:)`` and
/// ``RedactionCapability/clearPending()`` did: the marks removed
/// (`applied`), the refs that weren't pending marks (`skipped`), and the
/// marks that could not be removed (`failed`).
public typealias RedactionUnmarkResult = EmbedPDFBindings.RedactionUnmarkResult
/// A ref an unmark passed over, with the `reason`, such as
/// `not a pending redaction mark`.
public typealias RedactionSkipped = EmbedPDFBindings.RedactionSkipped
/// A mark an unmark could not remove, with the plugin error: its kernel
/// `code` (such as `permission-denied`), `message`, the `capability` that
/// refused, and the `permission` it needed, when one is named.
public typealias RedactionUnmarkFailure = EmbedPDFBindings.RedactionUnmarkFailure
/// What an apply did.
///
/// `scope` is what was applied, `results` holds one entry per page, and
/// `removedAnnotationCount` counts the annotations removed alongside the
/// marks (overlapping annotations with their popups, and detached
/// widgets), not the marks themselves. A reply outside every mark stays.
/// `opId` is the operation id of the document change.
public typealias RedactionApplyResult = EmbedPDFBindings.RedactionApplyResult
/// What an apply covered: `.pages(pages:)`, every mark on each page, or
/// `.annotations(refs:)`, exactly these marks.
public typealias RedactionApplyScope = EmbedPDFBindings.RedactionApplyScope
/// What an apply did to one page: its `status`, and
/// `removedAnnotationCount`, the annotations removed alongside the page's
/// marks.
public typealias RedactionPageResult = EmbedPDFBindings.RedactionPageResult
/// `.applied`, or `.unchanged` for a page with no marks, which is not a
/// failure. An apply is all or nothing, so there is no failed status: a
/// page that fails makes the whole apply throw.
public typealias RedactionPageStatus = EmbedPDFBindings.RedactionPageStatus
/// What ``RedactionCapability/events`` delivers: `.applied(result:)` for
/// a confirmed apply, from this session or another, and
/// `.pendingChanged(pages:)` when marks were created, changed or removed
/// on those pages.
public typealias RedactionEvent = EmbedPDFBindings.RedactionEvent

/// A document's redactions: mark regions, review them, apply them. Get one
/// with `PDFViewer.redaction(for:)`; the viewer needs `ViewerConfig(
/// interaction: true, annotation: "", redaction: RedactionConfig())`. It keeps the viewer alive. After its document
/// closes, every call throws `instance-closed`.
public struct RedactionCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> RedactionSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: RedactionConfig) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  /// Whether ``unmark(_:)`` would remove this mark: it is a pending mark,
  /// and the annotation plugin would delete it (it isn't locked or hidden,
  /// and the session may delete it and what goes with it).
  ///
  /// - Parameter ref: The mark's annotation.
  /// - Returns: `false` for a ref that isn't a pending mark.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func canUnmark(_ ref: AnnotationRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canUnmark(annotationRef: ref) }
  }

  /// Whether ``updateLabel(_:_:)`` would change this mark: it is a pending
  /// mark, and the annotation plugin would update it (it isn't locked or
  /// hidden, and the session may update it).
  ///
  /// - Parameter ref: The mark's annotation.
  /// - Returns: `false` for a ref that isn't a pending mark.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func canUpdateLabel(_ ref: AnnotationRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canUpdateLabel(annotationRef: ref) }
  }

  let handle: RedactionHandle
  let viewer: PDFViewer

  /// The marks waiting to be applied, in page order.
  ///
  /// - Parameter page: One page to list, or `nil` for the whole document. A
  ///   page that isn't in the document has none.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func pending(on page: PageRef? = nil) async throws(PDFError) -> [RedactionMark] {
    try await bridged { try await handle.pending(page: page) }
  }

  /// The pending mark for an annotation, or `nil` when the ref isn't a
  /// pending mark.
  ///
  /// - Parameter ref: The mark's annotation.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func pendingItem(_ ref: AnnotationRef) async throws(PDFError) -> RedactionMark? {
    try await bridged { try await handle.pendingItem(annotationRef: ref) }
  }

  /// How many marks wait to be applied.
  ///
  /// - Parameter page: One page to count, or `nil` for the whole document.
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func pendingCount(on page: PageRef? = nil) async throws(PDFError) -> Int {
    try await bridged { try await handle.pendingCount(page: page) }.toInt("pending count")
  }

  /// What applying `refs` (every pending mark when `nil`) would also remove.
  public func estimateCollateral(_ refs: [AnnotationRef]? = nil) async throws(PDFError) -> RedactionCollateral {
    try await bridged { try await handle.estimateCollateral(refs: refs) }
  }

  /// Marks the current text selection, one mark per page, then clears the
  /// selection.
  ///
  /// The marks cover the selected text's exact quads, so what is marked is
  /// what an apply removes. Each mark takes its look from the redact tool's
  /// defaults.
  ///
  /// It marks only the pages whose text is loaded, and skips the others
  /// without an error. Call ``SelectionCapability/ensureLoaded(_:)`` for each
  /// page before you mark a selection made in code.
  ///
  /// - Returns: The new marks; empty when nothing is selected, or when no
  ///   selected page's text is loaded. With dozens of pages it can leave out
  ///   marks that were made, so read ``pending(on:)`` for all of them.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `annotations:create`; ``PDFError/Code/unsupported`` when the viewer
  ///   has no selection plugin; ``PDFError/Code/operationCancelled`` when
  ///   the task is cancelled; or the annotation plugin's error when a mark
  ///   can't be created.
  public func markSelection() async throws(PDFError) -> [RedactionMark] {
    try await bridgedCancellable { token in try await handle.markSelection(cancel: token) }
  }

  /// Marks a rectangle on a page.
  ///
  /// - Parameters:
  ///   - bounds: The region, in page space.
  ///   - page: The page to mark.
  /// - Returns: The new `.area` mark.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `annotations:create`; ``PDFError/Code/notFound`` for a page that
  ///   isn't in the document; ``PDFError/Code/operationCancelled`` when the
  ///   task is cancelled; or the annotation plugin's error when the mark
  ///   can't be created.
  public func markArea(_ bounds: Rect, on page: PageRef) async throws(PDFError) -> RedactionMark {
    try await bridgedCancellable { token in try await handle.markArea(page: page, bounds: bounds, cancel: token) }
  }

  /// Marks a whole page.
  ///
  /// - Parameter page: The page to mark. Each call adds a new mark, so
  ///   marking a page twice gives it two.
  /// - Returns: The new `.area` mark, covering the page's full size.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `annotations:create`; ``PDFError/Code/notFound`` for a page that
  ///   isn't in the document; ``PDFError/Code/operationCancelled`` when the
  ///   task is cancelled; or the annotation plugin's error when the mark
  ///   can't be created.
  public func markPage(_ page: PageRef) async throws(PDFError) -> RedactionMark {
    try await bridgedCancellable { token in try await handle.markPage(page: page, cancel: token) }
  }

  /// Mark every match of `query`, on `pages` or the whole document.
  ///
  /// Cancelling the task aborts the search, or stops between marks and
  /// keeps the marks already made. A cancel after the call starts but
  /// before the search finds a match returns an empty array rather than
  /// throwing. A cancel after it found one throws `operation-cancelled`, and
  /// so does a task that is already cancelled when `markMatches` is called.
  public func markMatches(_ query: SearchQuery, on pages: [PageRef]? = nil) async throws(PDFError) -> [RedactionMark] {
    try await bridgedCancellable { token in try await handle.markMatches(query: query, pages: pages, cancel: token) }
  }

  /// Removes marks without applying them.
  ///
  /// A ref that isn't a pending mark is skipped. A mark the session may not
  /// delete, or whose delete fails, is reported in `failed` and the rest go
  /// on.
  ///
  /// - Parameter refs: The marks' annotations.
  /// - Returns: What was removed, skipped and refused.
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled; the marks removed by then stay removed.
  ///   ``PDFError/Code/instanceClosed`` after the document closes.
  public func unmark(_ refs: [AnnotationRef]) async throws(PDFError) -> RedactionUnmarkResult {
    try await bridgedCancellable { token in try await handle.unmark(refs: refs, cancel: token) }
  }

  /// Removes every pending mark without applying it, as ``unmark(_:)``
  /// removes them.
  ///
  /// - Returns: What was removed and refused.
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled; the marks removed by then stay removed.
  ///   ``PDFError/Code/instanceClosed`` after the document closes.
  public func clearPending() async throws(PDFError) -> RedactionUnmarkResult {
    try await bridgedCancellable { token in try await handle.clearPending(cancel: token) }
  }

  /// Changes the label a mark shows once it's applied. The mark keeps its
  /// font and colours.
  ///
  /// - Parameters:
  ///   - ref: The mark's annotation.
  ///   - patch: The label change.
  /// - Returns: The mark as it now is.
  /// - Throws: ``PDFError/Code/notFound`` for a ref that isn't a redaction
  ///   mark; ``PDFError/Code/permissionDenied`` when ``canUpdateLabel(_:)``
  ///   is false; ``PDFError/Code/invalidInput`` for a patch that both sets
  ///   and clears the text; ``PDFError/Code/operationCancelled`` when the
  ///   task is cancelled; or the annotation plugin's error when the update
  ///   fails.
  @discardableResult
  public func updateLabel(_ ref: AnnotationRef, _ patch: RedactionLabelPatch) async throws(PDFError)
    -> RedactionMark
  {
    try await bridgedCancellable { token in
      try await handle.updateLabel(annotationRef: ref, patch: patch, cancel: token)
    }
  }

  /// Apply these pending marks. Irreversible.
  ///
  /// ``canApply()`` tells beforehand whether the session may.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.pages.modify`, `doc.annotate.modify` and `doc.redact`, or when a
  ///   signature forbids the change;
  ///   ``PDFError/Code/notFound`` when none of `refs` is a pending
  ///   mark; ``PDFError/Code/unsupported`` when the engine has no redaction
  ///   service;
  ///   ``PDFError/Code/operationCancelled`` if cancelled before starting
  ///   (an apply in progress can still return its result), or
  ///   ``PDFError/Code/instanceClosed`` after the document closes.
  public func apply(_ refs: [AnnotationRef]) async throws(PDFError) -> RedactionApplyResult {
    try await bridgedCancellable { token in try await handle.apply(refs: refs, cancel: token) }
  }

  /// Apply every mark on these pages. Irreversible.
  ///
  /// ``canApply()`` tells beforehand whether the session may.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.pages.modify`, `doc.annotate.modify` and `doc.redact`, or when a
  ///   signature forbids the change;
  ///   ``PDFError/Code/invalidInput`` for an empty `pages`;
  ///   ``PDFError/Code/notFound`` for a page that isn't in the document;
  ///   ``PDFError/Code/unsupported`` when the engine has no redaction
  ///   service;
  ///   ``PDFError/Code/operationCancelled`` if cancelled before starting
  ///   (an apply in progress can still return its result), or
  ///   ``PDFError/Code/instanceClosed`` after the document closes.
  public func apply(pages: [PageRef]) async throws(PDFError) -> RedactionApplyResult {
    try await bridgedCancellable { token in try await handle.applyPages(pages: pages, cancel: token) }
  }

  /// Apply every redaction in the document. Irreversible.
  ///
  /// ``canApply()`` tells beforehand whether the session may.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.pages.modify`, `doc.annotate.modify` and `doc.redact`, or when a
  ///   signature forbids the change;
  ///   ``PDFError/Code/notReady`` when the document has no pages;
  ///   ``PDFError/Code/unsupported`` when the engine has no redaction
  ///   service;
  ///   ``PDFError/Code/operationCancelled`` if cancelled before starting
  ///   (an apply in progress can still return its result), or
  ///   ``PDFError/Code/instanceClosed`` after the document closes.
  public func applyAll() async throws(PDFError) -> RedactionApplyResult {
    try await bridgedCancellable { token in try await handle.applyAll(cancel: token) }
  }

  /// Whether the session may create marks: it holds `annotations:create`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func canMark() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canMark() }
  }

  /// Whether an apply can run: the engine has a redaction service, and the
  /// session holds `doc.redact`, `doc.pages.modify` and
  /// `doc.annotate.modify`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func canApply() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canApply() }
  }

  /// Whether an apply from this session is running at the engine. Applies
  /// run one at a time, in call order.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func isApplying() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isApplying() }
  }

  /// The last confirmed apply, from this session or another, or `nil`
  /// before the first.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` after the document closes.
  public func lastResult() async throws(PDFError) -> RedactionApplyResult? {
    try await bridged { try await handle.lastResult() }
  }

  /// Applies and pending-mark changes. Finishes when the document closes
  /// (at once if it already has) or the viewer is destroyed.
  /// Each read is a new subscription.
  public var events: AsyncStream<RedactionEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: RedactionEventListener where Event == RedactionEvent {
  func onEvent(event: RedactionEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The redaction capability for an open document.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the redaction plugin, ``PDFError/Code/notFound`` for a
  ///   document the viewer doesn't hold, ``PDFError/Code/notReady`` when
  ///   it hasn't finished opening, or ``PDFError/Code/instanceClosed``
  ///   after the viewer shuts down.
  public func redaction(for document: DocumentInfo) async throws(PDFError) -> RedactionCapability {
    let handle = try await bridged { try await host.redaction(documentId: document.id) }
    return RedactionCapability(handle: handle, viewer: self)
  }
}
