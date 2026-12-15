public import EmbedPDFBindings

/// The file a sync change belongs to: its SHA-256 and size in bytes, and the
/// SHA-256 of the saved layer it was opened with, or `nil` for none.
public typealias SyncBase = EmbedPDFBindings.SyncBase
/// The name of an annotation that is the same on every copy of one file.
///
/// `.named(page:name:)` is a name minted for an annotation, or the `/NM` it
/// had in the file, on its page. `.base(annotationRef:)` is an annotation
/// that came with the file without a name, by its ref in that file.
public typealias SyncKey = EmbedPDFBindings.SyncKey
/// One annotation's state in a ``SyncChange`` or a ``SyncSnapshot``.
///
/// `json` is the whole record, and what `apply` reads: pass it on unchanged.
/// `key` and `deleted` are read out of it for you.
public typealias SyncRecord = EmbedPDFBindings.SyncRecord
/// The records one local write made, and the bytes they name.
public typealias SyncChange = EmbedPDFBindings.SyncChange
/// Everything that differs from the file as opened, or records your app
/// loaded from its own store.
public typealias SyncSnapshot = EmbedPDFBindings.SyncSnapshot
/// Why ``DocumentSync`` left a record out of an `apply`.
public typealias SyncDropReason = EmbedPDFBindings.SyncDropReason
/// A record an `apply` left out, and why.
public typealias SyncDrop = EmbedPDFBindings.SyncDrop
/// What one `apply` did with each record: `applied`, `waiting` for an
/// annotation it needs, `keptAside` for a local write not yet answered,
/// `superseded` by an equal or later record, or `dropped`.
public typealias SyncApplyResult = EmbedPDFBindings.SyncApplyResult
/// Who a change is applied as: a `userId` that isn't blank, and the name and
/// groups their annotations carry.
public typealias SyncIdentity = EmbedPDFBindings.SyncIdentity
/// The person whose rights a change is checked against, and their `scope`,
/// in the grammar `ViewerConfig.scope` takes.
///
/// Take the identity, the scope and `namePrefix` from your app's
/// authenticated session for the sender, never from the records: a sender
/// could otherwise name anyone. `namePrefix` is the `annotationNamePrefix`
/// the author opened the document with.
public typealias SyncAuthor = EmbedPDFBindings.SyncAuthor
/// Where a change came from, for the events its writes publish. A `nil`
/// `sessionId` is each record's own session, and a `nil` `at` is now.
public typealias SyncApplyOrigin = EmbedPDFBindings.SyncApplyOrigin

/// A document's annotation sync: the records each local write makes, to send
/// to other copies of the same file, and the records they send back.
///
/// Open the document with `sync: true`; otherwise every call throws
/// ``PDFError/Code/syncDisabled``. A change of another file throws
/// ``PDFError/Code/otherVersion``. Get one with ``PDFViewer/sync(for:)``.
///
/// Adding, deleting, restoring, reordering or rotating pages, flattening, and
/// applying redactions pause the exchange, and undo doesn't lift the pause.
/// From then on `apply` and ``snapshot()`` throw
/// ``PDFError/Code/needsNewBase``, and ``observeChanges()`` gives nothing more.
/// Local editing, ``keyOf(_:)`` and ``refOf(_:)`` go on working. Save the
/// document and open it again to share the edited file. Filling in a form
/// doesn't pause anything.
///
/// A completed signature moves the document to the signed file, and sync
/// starts over there: records of the file before it are refused with
/// ``PDFError/Code/otherVersion``.
///
/// Moving the records between copies is your app's work: there's no server
/// transport and no offline store here.
public struct DocumentSync: Sendable {
  let documentID: String
  let viewer: PDFViewer

  /// Each change a local write of the document makes after this returns.
  ///
  /// A write that came before isn't sent: ``snapshot()`` covers it. Every
  /// call subscribes again, so each consumer gets its own stream. The stream
  /// buffers every change until you read it, ends when you cancel the task
  /// that iterates it, and finishes when the document closes or the viewer
  /// is destroyed.
  ///
  /// > Important: A paused exchange (see ``DocumentSync``) doesn't end the
  /// > stream or throw here, not even for a new call. The stream stays open
  /// > and later edits never arrive on it. To notice, watch for
  /// > `.pagesChanged` on ``PDFViewer/documentEvents`` and `.applied` on
  /// > ``RedactionCapability/events``, then call ``snapshot()``: it throws
  /// > ``PDFError/Code/needsNewBase`` while the exchange is paused.
  ///
  /// - Throws: ``PDFError/Code/syncDisabled`` for a document opened without
  ///   sync, or ``PDFError/Code/permissionDenied`` without
  ///   `doc.annotate.read` and `doc.download`.
  public func observeChanges() async throws(PDFError) -> AsyncStream<SyncChange> {
    try await viewer.registry.stream(awaiting: { (relay) async throws(PDFError) in
      try await bridged { try await viewer.host.subscribeSync(documentId: documentID, listener: relay) }
    })
  }

  /// Restores a change another copy of the file sent, in one write,
  /// trusting it.
  ///
  /// The records are applied as they are, with the attribution they carry,
  /// and nobody's rights are checked. Use it for changes your app already
  /// checked, such as its own server's. For a change that is one person's,
  /// pass their ``SyncAuthor`` to `apply(_:author:origin:)`. That parameter
  /// isn't optional, so a lookup that found nobody can't end up here.
  ///
  /// The writes are published as another session's and keep no undo.
  ///
  /// - Parameters:
  ///   - change: The change, as the other copy sent it.
  ///   - origin: Where it came from. An empty origin, the default, is each
  ///     record's own session, now.
  /// - Returns: What became of each record. A record the document can't take
  ///   is listed in `dropped` rather than thrown.
  /// - Throws: ``PDFError/Code/otherVersion`` for a change of another file,
  ///   ``PDFError/Code/needsNewBase`` or ``PDFError/Code/syncDisabled`` as
  ///   ``DocumentSync`` describes, or ``PDFError/Code/permissionDenied``
  ///   without `doc.annotate.modify` and `doc.annotate.import`.
  public func apply(_ change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await applyChange(change, Self.applyOptions(author: nil, origin: origin))
  }

  /// Applies a change as `author`'s.
  ///
  /// Each record is checked against the author's scope. The ones it doesn't
  /// allow are left out and listed in the result's `dropped`. Otherwise it
  /// works as `apply(_:origin:)`.
  ///
  /// Take `author` from your app's authenticated session for the sender,
  /// never from the incoming records.
  public func apply(_ change: SyncChange, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await applyChange(change, Self.applyOptions(author: author, origin: origin))
  }

  /// Restores a snapshot, or records your app loaded from its own store,
  /// trusting them as `apply(_:origin:)` trusts a change: nobody's rights
  /// are checked.
  public func apply(_ snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await applySnapshot(snapshot, Self.applyOptions(author: nil, origin: origin))
  }

  /// Applies a snapshot as `author`'s, each record checked against the
  /// author's scope. Take `author` from your app's authenticated session,
  /// never from the incoming records.
  public func apply(_ snapshot: SyncSnapshot, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await applySnapshot(snapshot, Self.applyOptions(author: author, origin: origin))
  }

  private func applyChange(_ change: SyncChange, _ options: SyncApplyOptions) async throws(PDFError) -> SyncApplyResult {
    try await bridgedCancellable { token in
      try await viewer.host.syncApply(documentId: documentID, change: change, options: options, cancel: token)
    }
  }

  private func applySnapshot(_ snapshot: SyncSnapshot, _ options: SyncApplyOptions) async throws(PDFError) -> SyncApplyResult {
    try await bridgedCancellable { token in
      try await viewer.host.syncApplySnapshot(documentId: documentID, snapshot: snapshot, options: options, cancel: token)
    }
  }

  /// Every annotation that differs from the file as opened, as records.
  ///
  /// - Throws: ``PDFError`` as ``observeChanges()`` does, or
  ///   ``PDFError/Code/needsNewBase`` while the exchange is paused, as
  ///   ``DocumentSync`` describes.
  public func snapshot() async throws(PDFError) -> SyncSnapshot {
    try await bridgedCancellable { token in
      try await viewer.host.syncSnapshot(documentId: documentID, cancel: token)
    }
  }

  /// The key of an annotation, the same on every copy of the file, or `nil`
  /// when the document has no such annotation or it's a form widget.
  public func keyOf(_ annotation: AnnotationRef) async throws(PDFError) -> SyncKey? {
    try await bridged { try await viewer.host.syncKeyOf(documentId: documentID, annotationRef: annotation) }
  }

  /// The annotation this copy shows under `key`, or `nil` when it shows
  /// none.
  public func refOf(_ key: SyncKey) async throws(PDFError) -> AnnotationRef? {
    try await bridged { try await viewer.host.syncRefOf(documentId: documentID, key: key) }
  }

  /// The text form of a change, for sending it: what ``parseChange(_:)``
  /// reads. The bytes its records name are in it.
  public static func stringifyChange(_ change: SyncChange) throws(PDFError) -> String {
    do { return try stringifySyncChange(change: change) } catch { throw PDFError(error) }
  }

  /// The change a text holds, checked whole.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for any other text.
  public static func parseChange(_ text: String) throws(PDFError) -> SyncChange {
    do { return try parseSyncChange(text: text) } catch { throw PDFError(error) }
  }

  /// What `apply` sends. A `nil` author is the trusted restore, so only the
  /// public overloads without an author pass one.
  @_spi(Testing) public static func applyOptions(author: SyncAuthor?, origin: SyncApplyOrigin) -> SyncApplyOptions {
    SyncApplyOptions(author: author, origin: origin)
  }
}

extension EventRelay: SyncChangeListener where Event == SyncChange {
  func onChange(change: SyncChange) { continuation.yield(change) }
  func onEnd() { continuation.finish() }
}

extension PDFViewer {
  /// The annotation sync of an open document. It throws nothing itself; its
  /// calls throw ``PDFError/Code/syncDisabled`` when the document was opened
  /// without `sync: true`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: The document's sync. It keeps the viewer alive.
  public func sync(for document: DocumentInfo) -> DocumentSync {
    DocumentSync(documentID: document.id, viewer: self)
  }
}
