public import EmbedPDFBindings

/// One pane: its `id`, its tabs' `documentIds` in tab order, and the
/// `activeDocumentId` it shows, `nil` when it shows none.
public typealias PaneInfo = EmbedPDFBindings.PaneInfo
/// A pane that was created or removed, by `paneId`.
public typealias PaneEvent = EmbedPDFBindings.PaneEvent
/// The focused pane changed. `paneId` is the new one, or `nil` when no pane
/// has the focus.
public typealias PaneFocusChangedEvent = EmbedPDFBindings.PaneFocusChangedEvent
/// A document changed panes.
///
/// `fromPaneId` is `nil` for a document that just opened and wasn't in a
/// pane, and `toPaneId` is `nil` for one that left every pane, as a closed
/// document does.
public typealias DocumentMovedEvent = EmbedPDFBindings.DocumentMovedEvent
/// What ``ViewManagerCapability/events`` delivers: `.paneCreated`,
/// `.paneRemoved`, `.focusChanged` or `.documentMoved`, each carrying its
/// event record.
public typealias ViewManagerEvent = EmbedPDFBindings.ViewManagerEvent

/// Panes over the open documents: each pane is a tab strip with one active
/// document, and the panes partition the documents. Get it with
/// `PDFViewer.viewManager()`; the viewer needs
/// `ViewerConfig(viewManager: true)`. One capability for the whole viewer.
/// It keeps the viewer alive, and after `destroy` every call throws
/// `instance-closed`. Documents are `DocumentInfo`s, as every other
/// capability takes them; panes are the ids `panes()` lists. No member
/// throws for an id it doesn't know, as on the web. An unknown pane is
/// ignored. `setFocusedPane`, `createPane`, `splitPane` and `addDocument`
/// don't check documents or panes against what's open: a closed document
/// lands as a tab (or an unknown pane as the focus) until the open
/// documents next change.
public struct ViewManagerCapability: Sendable {
  let handle: ViewManagerHandle
  let viewer: PDFViewer

  /// In display order.
  public func panes() async throws(PDFError) -> [PaneInfo] {
    try await bridged { try await handle.panes() }
  }

  /// The pane with this id, or `nil` when there is none.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func pane(_ id: String) async throws(PDFError) -> PaneInfo? {
    try await bridged { try await handle.pane(id: id) }
  }

  /// The pane ids, in display order.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func paneOrder() async throws(PDFError) -> [String] {
    try await bridged { try await handle.paneOrder() }
  }

  /// The focused pane's id, or `nil` when no pane has the focus.
  ///
  /// A document that opens lands in the focused pane. The first document
  /// opened creates a default pane.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func focusedPaneId() async throws(PDFError) -> String? {
    try await bridged { try await handle.focusedPaneId() }
  }

  /// The pane that holds the document, if any.
  public func pane(holding document: DocumentInfo) async throws(PDFError) -> String? {
    try await bridged { try await handle.paneOfDocument(documentId: document.id) }
  }

  /// A new pane, focused. Each document moves in from wherever it was.
  public func createPane(documents: [DocumentInfo] = []) async throws(PDFError) -> String {
    try await bridged { try await handle.createPane(documentIds: documents.map(\.id)) }
  }

  /// Its documents go to `target`, else the focused pane, else the last one.
  public func removePane(_ id: String, movingDocumentsTo target: String? = nil) async throws(PDFError) {
    try await bridged { try await handle.removePane(id: id, moveDocumentsTo: target) }
  }

  /// Clamped into the order. An index below zero or past `UInt32.max`
  /// throws `invalid-input`.
  public func movePane(_ id: String, to index: Int) async throws(PDFError) {
    let index: UInt32 = try index.toWire("pane index")
    try await bridged { try await handle.movePane(id: id, toIndex: index) }
  }

  /// Moves a pane, taking the index as a `UInt32`. The index is clamped into
  /// the order, as the `Int` overload does.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  @available(*, deprecated, message: "Pass an Int: movePane(_:to:) takes an Int index.")
  @_disfavoredOverload
  public func movePane(_ id: String, to index: UInt32) async throws(PDFError) {
    try await bridged { try await handle.movePane(id: id, toIndex: index) }
  }

  /// Gives a pane the focus, or takes it from every pane when `id` is `nil`.
  ///
  /// The id isn't checked: an id no pane has becomes the focus as given.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func setFocusedPane(_ id: String?) async throws(PDFError) {
    try await bridged { try await handle.setFocusedPane(id: id) }
  }

  /// A new pane showing the document, beside `paneId` (or the focused
  /// pane), focused. Returns the new pane's id.
  public func splitPane(showing document: DocumentInfo, from paneId: String? = nil) async throws(PDFError)
    -> String
  {
    try await bridged { try await handle.splitPane(documentId: document.id, from: paneId) }
  }

  /// Shows one of the pane's tabs, or none when `document` is `nil`.
  ///
  /// A document the pane doesn't hold, or a pane that doesn't exist, is
  /// ignored.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func setActiveDocument(_ document: DocumentInfo?, in paneId: String) async throws(PDFError) {
    try await bridged { try await handle.setActiveDocument(paneId: paneId, documentId: document?.id) }
  }

  /// A document another pane holds moves. `nil` appends. An index below
  /// zero or past `UInt32.max` throws `invalid-input`.
  public func addDocument(_ document: DocumentInfo, to paneId: String, at index: Int? = nil)
    async throws(PDFError)
  {
    let index: UInt32? = try index.map { (index) throws(PDFError) in try index.toWire("tab index") }
    try await bridged { try await handle.addDocument(paneId: paneId, documentId: document.id, index: index) }
  }

  /// Adds a tab, taking the index as a `UInt32`. The index is clamped, and
  /// `nil` appends, as the `Int` overload does.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  @available(*, deprecated, message: "Pass an Int: addDocument(_:to:at:) takes an Int index.")
  @_disfavoredOverload
  public func addDocument(_ document: DocumentInfo, to paneId: String, at index: UInt32?)
    async throws(PDFError)
  {
    try await bridged { try await handle.addDocument(paneId: paneId, documentId: document.id, index: index) }
  }

  /// Takes a tab out of a pane without closing the document.
  ///
  /// When it was the pane's active tab, the tab that took its place becomes
  /// active, or the one before it when it was last. A document the pane
  /// doesn't hold is ignored.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func removeDocument(_ document: DocumentInfo, from paneId: String) async throws(PDFError) {
    try await bridged { try await handle.removeDocument(paneId: paneId, documentId: document.id) }
  }

  /// Reorder a tab inside its pane. An index below zero or past
  /// `UInt32.max` throws `invalid-input`.
  public func moveDocument(_ document: DocumentInfo, within paneId: String, to index: Int)
    async throws(PDFError)
  {
    let index: UInt32 = try index.toWire("tab index")
    try await bridged {
      try await handle.moveDocumentWithin(paneId: paneId, documentId: document.id, toIndex: index)
    }
  }

  /// Reorders a tab inside its pane, taking the index as a `UInt32`. The
  /// index is clamped, as the `Int` overload does.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  @available(*, deprecated, message: "Pass an Int: moveDocument(_:within:to:) takes an Int index.")
  @_disfavoredOverload
  public func moveDocument(_ document: DocumentInfo, within paneId: String, to index: UInt32)
    async throws(PDFError)
  {
    try await bridged {
      try await handle.moveDocumentWithin(paneId: paneId, documentId: document.id, toIndex: index)
    }
  }

  /// Drag a tab into another pane, where it becomes active. An index below
  /// zero or past `UInt32.max` throws `invalid-input`.
  public func moveDocument(
    _ document: DocumentInfo, from source: String, to destination: String, at index: Int? = nil
  ) async throws(PDFError) {
    let index: UInt32? = try index.map { (index) throws(PDFError) in try index.toWire("tab index") }
    try await bridged {
      try await handle.moveDocumentBetween(
        fromPaneId: source, toPaneId: destination, documentId: document.id, toIndex: index)
    }
  }

  /// Moves a tab into another pane, taking the index as a `UInt32`. `nil`
  /// appends, as the `Int` overload does.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  @available(*, deprecated, message: "Pass an Int: moveDocument(_:from:to:at:) takes an Int index.")
  @_disfavoredOverload
  public func moveDocument(
    _ document: DocumentInfo, from source: String, to destination: String, at index: UInt32?
  ) async throws(PDFError) {
    try await bridged {
      try await handle.moveDocumentBetween(
        fromPaneId: source, toPaneId: destination, documentId: document.id, toIndex: index)
    }
  }

  /// Pane events. Finishes when the viewer is destroyed (at once if it
  /// already has been). Each read is a new subscription.
  public var events: AsyncStream<ViewManagerEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: ViewManagerEventListener where Event == ViewManagerEvent {
  func onEvent(event: ViewManagerEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The viewer's panes: one capability for every document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.viewManager`
  ///   isn't set, or ``PDFError/Code/instanceClosed`` when the viewer is
  ///   destroyed.
  public func viewManager() async throws(PDFError) -> ViewManagerCapability {
    let handle = try await bridged { try await host.viewManager() }
    return ViewManagerCapability(handle: handle, viewer: self)
  }
}
