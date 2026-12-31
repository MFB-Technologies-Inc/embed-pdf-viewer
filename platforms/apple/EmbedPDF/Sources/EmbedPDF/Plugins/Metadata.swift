public import EmbedPDFBindings

/// The Info dictionary's custom keys, key to value: every key but the
/// standard ones ``DocumentMetadata`` holds.
public typealias CustomMetadata = [String: String]
/// A confirmed change of the custom keys, whoever made it: the keys after
/// it (`custom`), the keys before it (`previous`, `nil` when none had been
/// read), and `changedKeys`, the keys added, changed or removed.
public typealias CustomMetadataUpdatedEvent = EmbedPDFBindings.CustomMetadataUpdatedEvent
/// The Info dictionary's standard fields as the engine reports them, each
/// `nil` when the file doesn't set it. `createdAt` (`/CreationDate`) and
/// `modifiedAt` (`/ModDate`) are ISO 8601 text. `trapped` is always
/// present.
public typealias DocumentMetadata = EmbedPDFBindings.DocumentMetadata
/// The `/Trapped` field: `.true`, `.false` or `.unknown`. A patch can set it
/// but can't clear it.
public typealias DocumentMetadataTrapped = EmbedPDFBindings.DocumentMetadataTrapped
/// A change to the standard fields for ``MetadataCapability/update(_:)``.
/// A `nil` field is left alone, a value sets it, and a field named in
/// `clear` is removed. Setting a field you also name in `clear` throws
/// ``PDFError/Code/invalidInput``. The custom keys change through
/// ``MetadataCapability/updateCustom(_:)``.
public typealias MetadataPatch = EmbedPDFBindings.MetadataPatch
/// A text field of ``DocumentMetadata``, for a ``MetadataPatch``'s
/// `clear`.
public typealias MetadataField = EmbedPDFBindings.MetadataField
/// A confirmed change of the standard fields, whoever caused it: the fields
/// after it (`metadata`), before it (`previous`, `nil` when none had been
/// read), and `changedKeys`, the fields that changed.
public typealias MetadataUpdatedEvent = EmbedPDFBindings.MetadataUpdatedEvent
/// Whether something the viewer reads on demand has been read: `.idle`
/// until something asks, then `.loading` and `.ready`, or `.forbidden` when
/// the session may not read it, or `.error` after the read failed.
public typealias ResourceStatus = EmbedPDFBindings.ResourceStatus
/// What ``MetadataCapability/events`` delivers: `.updated` and
/// `.resynced` for the standard fields, and `.customUpdated` and
/// `.customResynced` for the custom keys. A resync means the values were
/// read from the engine, first or again.
public typealias MetadataEvent = EmbedPDFBindings.MetadataEvent

/// A document's Info dictionary, read and edited. Get one with
/// `PDFViewer.metadata(for:)`; the viewer needs `ViewerConfig(metadata: true)`.
/// It keeps the viewer alive. After its document closes, every call throws
/// `instance-closed`.
public struct MetadataCapability: Sendable {
  /// The custom keys, `nil` until a read or update supplies them.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func customSnapshot() async throws(PDFError) -> CustomMetadata? {
    try await bridged { try await handle.customSnapshot() }
  }

  /// Whether the custom keys are read: `.idle` until `ensureLoaded()` asks,
  /// then `.loading` and `.ready`, or `.forbidden` or `.error`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func customStatus() async throws(PDFError) -> ResourceStatus {
    try await bridged { try await handle.customStatus() }
  }

  /// Sets and removes custom keys. It returns once the change is confirmed:
  /// by then the snapshot shows it and ``events`` has delivered
  /// `.customUpdated`.
  ///
  /// - Parameter patch: A value sets its key and `nil` removes it. A key you
  ///   leave out stays.
  /// - Returns: The custom keys after the change.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.metadata.modify`, ``PDFError/Code/invalidInput`` for a standard
  ///   key or one a PDF name can't hold (nothing is written then),
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func updateCustom(_ patch: [String: String?]) async throws(PDFError) -> CustomMetadata {
    try await bridgedCancellable { token in try await handle.updateCustom(patch: patch, cancel: token) }
  }

  /// Reads the custom keys again. You rarely need it: ``events`` keeps the
  /// snapshot current.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func refreshCustom() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.refreshCustom(cancel: token) }
  }

  let handle: MetadataHandle
  let viewer: PDFViewer

  /// The current metadata, `nil` until a read or update supplies it.
  /// Check `status()` to see whether reading was forbidden.
  public func snapshot() async throws(PDFError) -> DocumentMetadata? {
    try await bridged { try await handle.snapshot() }
  }

  /// Whether the standard fields are read: `.idle` until `ensureLoaded()`
  /// asks, then `.loading` and `.ready`, or `.forbidden` or `.error`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func status() async throws(PDFError) -> ResourceStatus {
    try await bridged { try await handle.status() }
  }

  /// Whether this caller may change the Info dict (`doc.metadata.modify`).
  public func canUpdate() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canUpdate() }
  }

  /// Read the fields unless they are loaded or loading. Nothing reads them
  /// until this or `refresh()` asks. Cancelling throws here; the shared
  /// read still lands.
  public func ensureLoaded() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.ensureLoaded(cancel: token) }
  }

  /// Returns once the confirmed change has reached the snapshot and `events`.
  ///
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.metadata.modify`, ``PDFError/Code/invalidInput`` for a patch
  ///   that sets and clears the same field,
  ///   ``PDFError/Code/operationFailed`` for a date the engine can't read,
  ///   ``PDFError/Code/operationCancelled`` when the
  ///   task is cancelled, or ``PDFError/Code/instanceClosed`` when the
  ///   document is closed.
  public func update(_ patch: MetadataPatch) async throws(PDFError) -> DocumentMetadata {
    try await bridgedCancellable { token in try await handle.update(patch: patch, cancel: token) }
  }

  /// Reads the standard fields again. You rarely need it: ``events`` keeps
  /// the snapshot current. During a read in flight, this joins it and queues
  /// one more read.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func refresh() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.refresh(cancel: token) }
  }

  /// Confirmed changes, whoever made them. Finishes when the document closes
  /// (at once if it already has) or the viewer is destroyed.
  /// Each read is a new subscription.
  public var events: AsyncStream<MetadataEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: MetadataEventListener where Event == MetadataEvent {
  func onEvent(event: MetadataEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The metadata capability for an open document. The viewer needs
  /// `ViewerConfig(metadata: true)`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the metadata plugin, ``PDFError/Code/notFound`` for a document
  ///   the viewer doesn't hold, ``PDFError/Code/notReady`` when it hasn't
  ///   finished opening, or ``PDFError/Code/instanceClosed`` after the viewer
  ///   shuts down.
  public func metadata(for document: DocumentInfo) async throws(PDFError) -> MetadataCapability {
    let handle = try await bridged { try await host.metadata(documentId: document.id) }
    return MetadataCapability(handle: handle, viewer: self)
  }
}
