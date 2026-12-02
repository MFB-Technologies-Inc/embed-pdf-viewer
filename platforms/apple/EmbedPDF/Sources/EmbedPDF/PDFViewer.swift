public import EmbedPDFBindings
import Foundation

/// The viewer engine: the documents it has open, their tabs, and the plugins
/// you installed through its ``ViewerConfig``.
///
/// You create one viewer per workspace, call ``start()`` once, and open
/// documents into it. Each open document is a tab, identified by
/// ``DocumentInfo``'s `id`, and a tab can be loading, locked, ready or failed.
/// You reach a plugin's features through its typed capability, such as
/// `search(for:)` for a ``SearchCapability``.
///
/// ```swift
/// let viewer = try PDFViewer(ViewerConfigBuilder().render(RenderConfig()).search(SearchConfig()))
/// try await viewer.start()
/// let document = try await viewer.open(pdfData)
/// let search = try await viewer.search(for: document)
/// ```
///
/// Every document call is `async` and safe to call from any task or actor.
/// The engine starts calls on its own thread in the order you make them,
/// but a call that waits on document work, such as an open, a save or a
/// close, can finish after a later call. Capabilities keep their viewer
/// alive. When you're done, call
/// ``destroy()``: it closes every document and finishes the viewer's
/// streams, and every later call throws ``PDFError/Code/instanceClosed``.
/// Releasing the last reference without `destroy()` stops the engine thread
/// and finishes the streams, but skips the orderly close, so no `.closed`
/// document events arrive.
public final class PDFViewer: Sendable {
  let host: ViewerHost
  let registry = StreamRegistry()
  private let stateContinuation: AsyncStream<UInt64>.Continuation
  private let errorContinuation: AsyncStream<PDFError>.Continuation
  private let revisionHub: StateRevisionHub
  private let errorHub: ReportedErrorHub
  private let storedReportedErrors: AsyncStream<PDFError>
  private let storedStateRevisions: AsyncStream<UInt64>

  /// Errors the kernel reports rather than throws. Keeps the newest 16. The
  /// stream supports a single consumer: a second `for await` gets nothing.
  @available(*, deprecated, message: "Supports one consumer. Use observeReportedErrors(), which gives every caller its own stream.")
  public var reportedErrors: AsyncStream<PDFError> { storedReportedErrors }

  /// Revisions of the viewer's state. The stream supports a single consumer:
  /// a second `for await` gets nothing.
  @available(*, deprecated, message: "Supports one consumer. Use observeStateRevisions(), which gives every caller its own stream.")
  public var stateRevisions: AsyncStream<UInt64> { storedStateRevisions }

  /// A fresh subscription installed before this method returns. Read an initial
  /// snapshot after subscribing; subsequent revisions invalidate that snapshot.
  /// Revisions coalesce, cancellation affects this consumer only, and the stream
  /// finishes when the viewer is destroyed.
  public func observeStateRevisions() -> AsyncStream<UInt64> { revisionHub.stream() }

  /// A fresh subscription to the errors the kernel reports rather than throws:
  /// a listener that failed, a foreign handler that threw (`HostError`). It is
  /// installed before this method returns and sees only errors reported after
  /// that, so subscribe before the call that might report one. Each consumer
  /// keeps the newest 16, cancellation affects this consumer only, and the
  /// stream finishes when the viewer is destroyed.
  public func observeReportedErrors() -> AsyncStream<PDFError> { errorHub.stream() }

  /// Builds a viewer with the plugins `config` installs.
  ///
  /// The viewer starts its engine thread here but runs no plugin setup until
  /// you call ``start()``.
  ///
  /// - Parameters:
  ///   - config: The plugins to install and the capability scope every
  ///     document opens with. ``ViewerConfigBuilder`` builds one.
  ///   - documentFetcher: The transport for documents opened from a URL.
  ///     The default is a ``URLSessionDocumentFetcher`` on `URLSession.shared`.
  /// - Throws: ``PDFError`` when the config is inconsistent, such as a
  ///   plugin installed without one it needs (`selection` without
  ///   `interaction`).
  public init(_ config: ViewerConfig, documentFetcher: any DocumentFetcher = URLSessionDocumentFetcher()) throws(PDFError) {
    let (stream, continuation) = AsyncStream<UInt64>.makeStream(bufferingPolicy: .bufferingNewest(1))
    let (errors, errorContinuation) = AsyncStream<PDFError>.makeStream(bufferingPolicy: .bufferingNewest(16))
    let revisions = StateRevisionHub()
    let reported = ReportedErrorHub()
    do {
      host = try ViewerHost.newWithFetcher(
        config: config,
        delegate: StateRelay(continuation, revisions: revisions, errors: errorContinuation, errorHub: reported),
        fetcher: documentFetcher
      )
    } catch {
      throw PDFError(error)
    }
    storedStateRevisions = stream
    stateContinuation = continuation
    storedReportedErrors = errors
    self.errorContinuation = errorContinuation
    revisionHub = revisions
    errorHub = reported
  }

  /// Runs every workspace plugin's setup, in dependency order.
  ///
  /// Call it once, before you open documents. A second call waits on the
  /// first and returns its result, except after a failed start: then every
  /// later call throws.
  ///
  /// - Throws: ``PDFError`` when a plugin's setup fails, which leaves the
  ///   viewer unusable, or when the viewer was already destroyed.
  public func start() async throws(PDFError) {
    try await bridged { try await host.start() }
  }

  /// Closes every document, disposes the plugins and finishes every stream
  /// the viewer handed out.
  ///
  /// Call it once. After it returns, every call on the viewer, `destroy()`
  /// included, throws ``PDFError/Code/instanceClosed``.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer was already
  ///   destroyed.
  public func destroy() async throws(PDFError) {
    try await bridged { try await host.destroy() }
    host.shutdown()
    finishStreams()
  }

  /// Bytes that are not a PDF fail the open (`operation-failed`, "failed to
  /// open base document") and leave a `.failed` tab. A wrong `password`
  /// does not fail it: the document opens `.locked`, and its `.locked`
  /// event says a password was given.
  public func open(_ data: Data, name: String? = nil, password: String? = nil, activate: Bool = true) async throws(PDFError) -> DocumentInfo {
    try await measured("open") { () async throws(PDFError) in
      try await bridged {
        try await host.openDocument(bytes: data, options: OpenDocumentOptions(name: name, password: password, activate: activate))
      }
    }
  }


  /// Opens a URL through the kernel's loading tab using the native fetcher.
  /// Cancellation closes the tab and cancels its transport. HTTP failures and
  /// non-PDF responses leave a failed tab that can be retried.
  public func open(_ url: URL, name: String? = nil, password: String? = nil, activate: Bool = true) async throws(PDFError) -> DocumentInfo {
    try await bridgedCancellable { token in
      try await host.openUrl(url: url.absoluteString, options: OpenDocumentOptions(name: name, password: password, activate: activate), cancel: token)
    }
  }

  /// Restores a saveLayer artifact over its original PDF base. Cancelling the
  /// task closes its loading tab. The engine validates the artifact and base.
  public func open(base: Data, layer: Data, name: String? = nil, password: String? = nil, activate: Bool = true) async throws(PDFError) -> DocumentInfo {
    try await bridgedCancellable { token in
      try await host.openLayerDocument(base: base, artifact: layer, options: OpenDocumentOptions(name: name, password: password, activate: activate), cancel: token)
    }
  }

  /// Retries a failed source in its tab position without activating it. Use
  /// the returned ready identity: the engine may replace the pending tab id.
  /// Close its loading tab to cancel; task cancellation does not cancel retry.
  public func retry(_ document: DocumentInfo) async throws(PDFError) -> DocumentInfo {
    try await bridged { try await host.retryDocument(documentId: document.id) }
  }

  /// Changes the tab's display name. It doesn't touch the PDF's own title.
  ///
  /// A loading tab takes the name too. A document the viewer doesn't have is
  /// ignored.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func rename(_ document: DocumentInfo, to name: String) async throws(PDFError) {
    try await bridged { try await host.renameDocument(documentId: document.id, name: name) }
  }

  /// Closes every tab, one at a time in tab order, and returns when the last
  /// has closed.
  ///
  /// - Throws: ``PDFError`` when a close fails, which stops the ones after
  ///   it, or when the viewer is destroyed.
  public func closeAll() async throws(PDFError) {
    try await bridged { try await host.closeAllDocuments() }
  }

  /// Includes loading, failed and locked tabs; nil selects the active tab.
  public func document(id: String? = nil) async throws(PDFError) -> DocumentInfo? {
    try await bridged { try await host.document(documentId: id) }
  }

  /// Whether the viewer has a tab with this document id.
  ///
  /// - Parameter id: A ``DocumentInfo`` `id`.
  /// - Returns: `true` for a tab in any state: loading, locked, ready or
  ///   failed.
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func hasDocument(id: String) async throws(PDFError) -> Bool {
    try await bridged { try await host.hasDocument(documentId: id) }
  }

  /// The number of tabs, in any state.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func documentCount() async throws(PDFError) -> Int {
    try await bridged { try await host.documentCount() }.toInt("document count")
  }

  /// The number of tabs as a `UInt64`, from before `documentCount()`
  /// returned an `Int`.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  @available(*, deprecated, message: "documentCount() returns an Int.")
  @_disfavoredOverload
  public func documentCount() async throws(PDFError) -> UInt64 {
    try await bridged { try await host.documentCount() }
  }

  /// The tab the viewer treats as current, or `nil` when there is none.
  ///
  /// Calls that take an optional document, such as `page(at:in:)` and
  /// `allows(_:in:)`, act on this one when you pass `nil`.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func activeDocument() async throws(PDFError) -> DocumentInfo? {
    try await bridged { try await host.activeDocument() }
  }

  /// The id of ``activeDocument()``, without reading the rest of its record.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func activeDocumentID() async throws(PDFError) -> String? {
    try await bridged { try await host.activeDocumentId() }
  }

  /// Makes `document` the active tab. A loading tab can be active.
  ///
  /// A document the viewer doesn't have is ignored, and the active tab stays
  /// as it was.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func setActive(_ document: DocumentInfo) async throws(PDFError) {
    try await bridged { try await host.setActiveDocument(documentId: document.id) }
  }

  /// Every tab's document id, in tab order.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func documentOrder() async throws(PDFError) -> [String] {
    try await bridged { try await host.documentOrder() }
  }

  /// Must be a permutation of the current order, or throws invalid-input.
  public func setDocumentOrder(_ ids: [String]) async throws(PDFError) {
    try await bridged { try await host.setDocumentOrder(documentIds: ids) }
  }

  /// Clamped into the order.
  public func move(_ document: DocumentInfo, to index: Int) async throws(PDFError) {
    let index: Int64 = try index.toWire("document index")
    try await bridged { try await host.moveDocument(documentId: document.id, toIndex: index) }
  }

  /// Moves a tab, taking the index as an `Int64`. The index is clamped into
  /// the order, as the `Int` overload does.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  @available(*, deprecated, message: "Pass an Int: move(_:to:) takes an Int index.")
  @_disfavoredOverload
  public func move(_ document: DocumentInfo, to index: Int64) async throws(PDFError) {
    try await bridged { try await host.moveDocument(documentId: document.id, toIndex: index) }
  }

  /// Exchanges the tab positions of two documents.
  ///
  /// When either document isn't in the order, nothing moves.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func swap(_ first: DocumentInfo, _ second: DocumentInfo) async throws(PDFError) {
    try await bridged { try await host.swapDocuments(first: first.id, second: second.id) }
  }

  /// Uses the active document when none is supplied. Missing or closed refs
  /// return nil, rather than the list-pages not-found error.
  public func page(_ page: PageRef, in document: DocumentInfo? = nil) async throws(PDFError) -> PageInfo? {
    try await bridged { try await host.page(page: page, documentId: document?.id) }
  }

  /// `nil` for an index past the last page, or below zero.
  public func page(at index: Int, in document: DocumentInfo? = nil) async throws(PDFError) -> PageInfo? {
    let index: Int64 = try index.toWire("page index")
    return try await bridged { try await host.pageAt(index: index, documentId: document?.id) }
  }

  /// The page at a zero-based index, taking the index as an `Int64`. `nil`
  /// past the last page or below zero, as the `Int` overload answers.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  @available(*, deprecated, message: "Pass an Int: page(at:in:) takes an Int index.")
  @_disfavoredOverload
  public func page(at index: Int64, in document: DocumentInfo? = nil) async throws(PDFError) -> PageInfo? {
    try await bridged { try await host.pageAt(index: index, documentId: document?.id) }
  }

  /// Returns -1 for a missing page or document.
  public func index(of page: PageRef, in document: DocumentInfo? = nil) async throws(PDFError) -> Int {
    try await bridged { try await host.pageIndex(page: page, documentId: document?.id) }.toInt("page index")
  }

  /// The page's zero-based index as an `Int64`, or -1 for a missing page or
  /// document, from before the `Int` overload.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  @available(*, deprecated, message: "index(of:in:) returns an Int.")
  @_disfavoredOverload
  public func index(of page: PageRef, in document: DocumentInfo? = nil) async throws(PDFError) -> Int64 {
    try await bridged { try await host.pageIndex(page: page, documentId: document?.id) }
  }

  /// Page-list revision, or -1 when the document is absent.
  public func pageRevision(in document: DocumentInfo? = nil) async throws(PDFError) -> Int64 {
    try await bridged { try await host.pageRevision(documentId: document?.id) }
  }

  /// Whether the document grants `permission`.
  ///
  /// The answer is the document's security as the engine enforces it: the
  /// viewer's `scope`, and the PDF's own permission flags where the scope
  /// grants through `pdf.permissions`. Use it to enable or hide chrome; the
  /// engine checks the same permission again when you make the call.
  ///
  /// - Parameters:
  ///   - permission: The permission to ask about.
  ///   - document: The document to ask about, or `nil` for the active one.
  /// - Returns: `false` when the document isn't open, is locked, or failed.
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func allows(_ permission: DocumentPermission, in document: DocumentInfo? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await host.allows(capability: permission.rawValue, documentId: document?.id) }
  }

  /// Whether the document grants the permission spelled as its wire string,
  /// such as `"doc.download"`.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  @available(*, deprecated, message: "Pass a DocumentPermission: .download for \"doc.download\", or a string literal.")
  @_disfavoredOverload
  public func allows(_ capability: String, in document: DocumentInfo? = nil) async throws(PDFError) -> Bool {
    try await allows(DocumentPermission(rawValue: capability), in: document)
  }

  /// Whether `save(_:mode:)` and ``saveLayer(_:)`` may hand out the
  /// document's bytes: `allows(_:in:)` for ``DocumentPermission/download``.
  ///
  /// - Parameter document: The document to ask about, or `nil` for the
  ///   active one.
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func canDownload(_ document: DocumentInfo? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await host.canDownload(documentId: document?.id) }
  }

  /// An editing-layer artifact, requiring its original base to restore.
  /// Use save for a standalone PDF. Requires doc.download.
  public func saveLayer(_ document: DocumentInfo) async throws(PDFError) -> Data {
    try await bridgedCancellable { token in
      try await host.saveLayer(documentId: document.id, cancel: token)
    }
  }

  /// Presentation hints for native chrome. CSS strings are returned for the
  /// app to interpret; they do not paint UI or change engine authorization.
  public func settings() async throws(PDFError) -> ViewerSettings {
    try await bridged { try await host.viewerSettings() }
  }

  /// Omitted fields stay unchanged; clear writes null. Observe changes through
  /// observeStateRevisions(). Engine scope is fixed when the viewer is created.
  public func updateSettings(_ patch: ViewerSettingsPatch) async throws(PDFError) {
    try await bridged { try await host.updateViewerSettings(patch: patch) }
  }

  /// Puts every viewer setting back to the value it had when the viewer was
  /// built, undoing every ``updateSettings(_:)``.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await host.resetViewerSettings() }
  }

  /// Unlock a document that opened `.locked` (password-protected and opened
  /// or with a wrong one). Throws `permission-denied` for a wrong password,
  /// with the engine's own message ("incorrect document password"); the tab
  /// stays locked.
  public func unlock(_ document: DocumentInfo, password: String) async throws(PDFError) {
    try await bridged { try await host.unlockDocument(documentId: document.id, password: password) }
  }

  /// Closes the document's tab, whatever state it's in.
  ///
  /// Closing a loading tab cancels its load. Unsaved edits are gone: call
  /// `save(_:mode:)` first to keep them. The tab's capabilities answer
  /// ``PDFError/Code/instanceClosed`` afterwards, and ``documentEvents``
  /// delivers `.closed`.
  ///
  /// - Throws: ``PDFError`` when the close fails or the viewer is destroyed.
  public func close(_ document: DocumentInfo) async throws(PDFError) {
    try await bridged { try await host.closeDocument(documentId: document.id) }
  }

  /// Every tab, in tab order: ready, loading, locked and failed alike.
  ///
  /// Only a ready document has a meaningful `pageCount`.
  ///
  /// - Throws: ``PDFError`` when the viewer is destroyed.
  public func documents() async throws(PDFError) -> [DocumentInfo] {
    try await bridged { try await host.documents() }
  }

  /// Throws `not-found` for a document the viewer doesn't have.
  public func pages(of document: DocumentInfo) async throws(PDFError) -> [PageInfo] {
    try await measured("pages") { () async throws(PDFError) in
      try await bridged { try await host.pages(documentId: document.id) }
    }
  }

  /// The complete document as PDF bytes, for the app to write wherever it
  /// keeps files. `.incremental` (the default) appends the edits after the
  /// original bytes and keeps every signature valid; `.rewrite` writes a
  /// fresh, smaller file without the revision history, and a signed
  /// document refuses it with `permission-denied`. Needs `doc.download` in
  /// `ViewerConfig.scope`. Cancelling the task throws `operation-cancelled`.
  public func save(_ document: DocumentInfo, mode: SaveMode = .incremental) async throws(PDFError) -> Data {
    try await measured("save") { () async throws(PDFError) in
      try await bridgedCancellable { token in
        try await host.save(documentId: document.id, mode: mode, cancel: token)
      }
    }
  }

  /// A fresh subscription to tab lifecycle events: opened, open failed,
  /// locked, closed, active changed and pages changed.
  ///
  /// Each read of this property subscribes again, so every consumer gets its
  /// own stream. Subscribe before the call whose events you need. The stream
  /// buffers every event until you read it, ends when you cancel the task
  /// that iterates it, and finishes when the viewer is destroyed.
  ///
  /// ```swift
  /// for await event in viewer.documentEvents {
  ///   if case let .locked(documentId, passwordProvided) = event, !passwordProvided {
  ///     // Ask for a password, then call unlock(_:password:).
  ///   }
  /// }
  /// ```
  public var documentEvents: AsyncStream<DocumentEvent> {
    registry.stream { host.subscribeDocuments(listener: $0) }
  }

  func finishStreams() {
    registry.finishAll()
    revisionHub.finish()
    errorHub.finish()
    stateContinuation.finish()
    errorContinuation.finish()
  }

  deinit {
    host.shutdown()
    finishStreams()
  }
}
