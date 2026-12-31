public import EmbedPDFBindings
public import Foundation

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
/// Why a sync `apply` left a record out.
public typealias SyncDropReason = EmbedPDFBindings.SyncDropReason
/// A record an `apply` left out, and why.
///
/// `authorId` is the user id of the ``SyncAuthor`` the record was applied as,
/// in the `apply` that brought it. A later `apply` can report the refusal, when
/// the annotation the record waited for arrives. It's `nil` for a record applied
/// without an author.
public typealias SyncDrop = EmbedPDFBindings.SyncDrop
/// What one `apply` did with each record: `applied`, `waiting` for an
/// annotation it needs, `keptAside` for a local write not yet answered,
/// `superseded` by an equal or later record, or `dropped`.
public typealias SyncApplyResult = EmbedPDFBindings.SyncApplyResult
/// Who a change is applied as, and who a viewer opens every document as
/// (``ViewerConfigBuilder/identity(_:)``): a `userId` that isn't blank, and
/// the name and groups their annotations carry.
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
/// Who orders a document's sync records: each device its own (`.client`),
/// or a server (`.server`).
public typealias SyncOrder = EmbedPDFBindings.SyncOrder
/// Whether a document keeps annotation sync, as `PDFViewer.open` takes it:
/// `.client`, `.server`, or `.off` for none even when the viewer has a
/// sync of its own. A `nil` `sync:` follows the viewer's.
public typealias OpenSync = EmbedPDFBindings.OpenSync
/// A local change waiting for the server's answer, under the id it is sent
/// with. A retry sends the same id and the same change, even after later
/// edits.
public typealias SyncSubmission = EmbedPDFBindings.SyncSubmission
/// A server's answer to one ``SyncSubmission``, on the exact file and saved
/// layer. It decides every key of the submission exactly once: a record in
/// `records`, or the key in `none`.
public typealias SyncAnswer = EmbedPDFBindings.SyncAnswer
/// What ``ServerDocumentSync/answer(_:)`` did: `.settled` its submission, or
/// `.ignored` an answer no submission waited for.
public typealias SyncAnswerOutcome = EmbedPDFBindings.SyncAnswerOutcome
/// Where a storage-backed document stands: `.opening`, `.active`,
/// `.retrying` a failed store, `.failed` and waiting for
/// ``SyncRecovery/retry()``, `.reopen` (the failed edit was refused, or the
/// file changed), or `.closed`.
public typealias SyncRecoveryState = EmbedPDFBindings.SyncRecoveryState
/// How a storage-backed document's storage is doing: its `state`, and
/// whether ``SyncRecovery/retry()`` and ``SyncRecovery/downloadCopy()`` can
/// do anything now.
public typealias SyncRecoveryStatus = EmbedPDFBindings.SyncRecoveryStatus
/// What a storage failure left: `.aborted` stored nothing for certain, and
/// `.unknown` may or may not have stored the update.
public typealias SyncFailureOutcome = EmbedPDFBindings.SyncFailureOutcome

/// A document's annotation sync, in the order it was opened with.
///
/// Get one with ``PDFViewer/sync(for:)``. `.client` is a document whose
/// devices each order their own edits: changes go to its listeners and
/// records from other copies are applied. `.server` is a document whose
/// edits wait as submissions until the server's answer settles them.
/// `.disabled` is a document opened without sync.
///
/// When you know the order, ``PDFViewer/clientSync(for:)`` and
/// ``PDFViewer/serverSync(for:)`` give the case without asking; their calls
/// throw ``PDFError/Code/wrongSyncOrder`` on a document of the other order,
/// and ``PDFError/Code/syncDisabled`` on one without sync.
///
/// Adding, deleting, restoring, reordering or rotating pages pauses the
/// exchange, as does a redaction that changes the document. Undo doesn't
/// lift the pause.
/// From then on `apply` and `snapshot()` throw
/// ``PDFError/Code/needsNewBase``, and change streams give nothing more.
/// Local editing, `keyOf(_:)` and `refOf(_:)` go on working. Save the
/// document and open it again to share the edited file. Filling in a form
/// doesn't pause anything.
///
/// A completed signature moves the document to the signed file, and sync
/// starts over there: records of the file before it are refused with
/// ``PDFError/Code/otherVersion``.
///
/// Moving the records between copies, or to and from the server, is your
/// app's work. A server-order document can keep what the server hasn't
/// confirmed in a ``SyncStorage`` of yours, so an edit survives a restart.
public enum DocumentSync: Sendable {
  /// The document was opened without sync.
  case disabled
  /// Each device orders its own edits.
  case client(ClientDocumentSync)
  /// A server orders every edit.
  case server(ServerDocumentSync)

  /// The order the document was opened with, or `nil` without sync.
  public var order: SyncOrder? {
    switch self {
    case .disabled: nil
    case .client: .client
    case .server: .server
    }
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

  /// The text form of a snapshot, its bytes included: what
  /// ``parseSnapshot(_:)`` reads.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for a snapshot past the size
  ///   limits: split it first with ``splitSnapshot(_:)``.
  public static func stringifySnapshot(_ snapshot: SyncSnapshot) throws(PDFError) -> String {
    do { return try stringifySyncSnapshot(snapshot: snapshot) } catch { throw PDFError(error) }
  }

  /// The snapshot a text holds, checked whole.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for any other text.
  public static func parseSnapshot(_ text: String) throws(PDFError) -> SyncSnapshot {
    do { return try parseSyncSnapshot(text: text) } catch { throw PDFError(error) }
  }

  /// `snapshot` as ordered parts that each fit the size limits, each part
  /// holding its records' bytes. An empty snapshot gives one empty part.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when one record and its bytes
  ///   can't fit, before any part is returned.
  public static func splitSnapshot(_ snapshot: SyncSnapshot) throws(PDFError) -> [SyncSnapshot] {
    do { return try splitSyncSnapshot(snapshot: snapshot) } catch { throw PDFError(error) }
  }

  /// The text form of a server's answer: what ``parseAnswer(_:)`` reads.
  /// Bytes the submission carried need not travel twice.
  public static func stringifyAnswer(_ answer: SyncAnswer) throws(PDFError) -> String {
    do { return try stringifySyncAnswer(answer: answer) } catch { throw PDFError(error) }
  }

  /// The answer a text holds, checked whole. Bytes it leaves out are
  /// checked against the submission when ``ServerDocumentSync/answer(_:)``
  /// settles it.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for any other text, or bytes
  ///   that don't match their ids.
  public static func parseAnswer(_ text: String) throws(PDFError) -> SyncAnswer {
    do { return try parseSyncAnswer(text: text) } catch { throw PDFError(error) }
  }

  /// What `apply` sends. A `nil` author is the trusted restore, so only the
  /// public overloads without an author pass one.
  @_spi(Testing) public static func applyOptions(author: SyncAuthor?, origin: SyncApplyOrigin) -> SyncApplyOptions {
    SyncApplyOptions(author: author, origin: origin)
  }
}

/// The calls both orders share, on one document.
struct SyncCalls: Sendable {
  let documentID: String
  let viewer: PDFViewer

  func apply(_ change: SyncChange, _ options: SyncApplyOptions) async throws(PDFError) -> SyncApplyResult {
    try await bridgedCancellable { token in
      try await viewer.host.syncApply(documentId: documentID, change: change, options: options, cancel: token)
    }
  }

  func apply(_ snapshot: SyncSnapshot, _ options: SyncApplyOptions) async throws(PDFError) -> SyncApplyResult {
    try await bridgedCancellable { token in
      try await viewer.host.syncApplySnapshot(documentId: documentID, snapshot: snapshot, options: options, cancel: token)
    }
  }

  func snapshot() async throws(PDFError) -> SyncSnapshot {
    try await bridgedCancellable { token in
      try await viewer.host.syncSnapshot(documentId: documentID, cancel: token)
    }
  }

  func keyOf(_ annotation: AnnotationRef) async throws(PDFError) -> SyncKey? {
    try await bridged { try await viewer.host.syncKeyOf(documentId: documentID, annotationRef: annotation) }
  }

  func refOf(_ key: SyncKey) async throws(PDFError) -> AnnotationRef? {
    try await bridged { try await viewer.host.syncRefOf(documentId: documentID, key: key) }
  }
}

/// The sync of a document whose devices each order their own edits: the
/// records each local write makes, to send to other copies of the same file,
/// and the records they send back.
///
/// Open the document with `sync: .client`, or in a viewer whose
/// ``ViewerConfigBuilder/sync(_:connect:)`` is `.client`. On a document
/// opened without sync every call throws ``PDFError/Code/syncDisabled``. A
/// change of another file throws ``PDFError/Code/otherVersion``.
/// ``DocumentSync`` says what pauses the exchange.
public struct ClientDocumentSync: Sendable {
  let calls: SyncCalls

  /// Each change a local write of the document makes after this returns.
  ///
  /// A write that came before isn't sent: ``snapshot()`` covers it. Every
  /// call subscribes again, so each consumer gets its own stream. The stream
  /// buffers every change until you read it, ends when you cancel the task
  /// that iterates it, and finishes when the document closes or the viewer
  /// is destroyed. A close doesn't wait for what you send from here: use
  /// ``observeSends()`` for that.
  ///
  /// > Important: A paused exchange (see ``DocumentSync``) doesn't end the
  /// > stream or throw here, not even for a new call. The stream stays open
  /// > and later edits never arrive on it. To notice, watch for
  /// > `.pagesChanged` on ``PDFViewer/documentEvents`` and `.applied` on
  /// > ``RedactionCapability/events``, then call ``snapshot()``: it throws
  /// > ``PDFError/Code/needsNewBase`` while the exchange is paused.
  ///
  /// - Throws: ``PDFError/Code/syncDisabled`` for a document opened without
  ///   sync, ``PDFError/Code/wrongSyncOrder`` in server order, or
  ///   ``PDFError/Code/permissionDenied`` without `doc.annotate.read` and
  ///   `doc.download`.
  public func observeChanges() async throws(PDFError) -> AsyncStream<SyncChange> {
    let calls = calls
    return try await calls.viewer.registry.stream(awaiting: { (relay) async throws(PDFError) in
      try await bridged { try await calls.viewer.host.subscribeSync(documentId: calls.documentID, listener: relay) }
    })
  }

  /// Each change a local write makes after this returns, with a way to say
  /// it was sent.
  ///
  /// It works as ``observeChanges()``, and on a document the viewer's
  /// ``ViewerConfigBuilder/sync(_:connect:)`` connected, the close waits for
  /// every ``SyncSend`` you haven't answered, up to its deadline (10 seconds
  /// for the whole close), before the connection's ``SyncConnection``
  /// aborts and its cleanup runs. So send from here, then call
  /// ``SyncSend/sent()``. A send you fail or drop unanswered is reported on
  /// ``PDFViewer/observeReportedErrors()``. On any other document nothing
  /// waits for the answer.
  ///
  /// - Throws: As ``observeChanges()``.
  public func observeSends() async throws(PDFError) -> AsyncStream<SyncSend> {
    let calls = calls
    return try await calls.viewer.registry.stream(awaiting: { (relay) async throws(PDFError) in
      try await bridged { try await calls.viewer.host.subscribeSyncSends(documentId: calls.documentID, listener: relay) }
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
    try await calls.apply(change, DocumentSync.applyOptions(author: nil, origin: origin))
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
    try await calls.apply(change, DocumentSync.applyOptions(author: author, origin: origin))
  }

  /// Restores a snapshot, or records your app loaded from its own store,
  /// trusting them as `apply(_:origin:)` trusts a change: nobody's rights
  /// are checked.
  public func apply(_ snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await calls.apply(snapshot, DocumentSync.applyOptions(author: nil, origin: origin))
  }

  /// Applies a snapshot as `author`'s, each record checked against the
  /// author's scope. Take `author` from your app's authenticated session,
  /// never from the incoming records.
  public func apply(_ snapshot: SyncSnapshot, author: SyncAuthor, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await calls.apply(snapshot, DocumentSync.applyOptions(author: author, origin: origin))
  }

  /// Every annotation that differs from the file as opened, as records.
  ///
  /// - Throws: ``PDFError`` as ``observeChanges()`` does, or
  ///   ``PDFError/Code/needsNewBase`` while the exchange is paused, as
  ///   ``DocumentSync`` describes.
  public func snapshot() async throws(PDFError) -> SyncSnapshot {
    try await calls.snapshot()
  }

  /// The key of an annotation, the same on every copy of the file, or `nil`
  /// when the document has no such annotation or it's a form widget.
  public func keyOf(_ annotation: AnnotationRef) async throws(PDFError) -> SyncKey? {
    try await calls.keyOf(annotation)
  }

  /// The annotation this copy shows under `key`, or `nil` when it shows
  /// none.
  public func refOf(_ key: SyncKey) async throws(PDFError) -> AnnotationRef? {
    try await calls.refOf(key)
  }
}

/// One local change from ``ClientDocumentSync/observeSends()``, and its
/// answer: call ``sent()`` once your transport has it, or ``failed(_:)``.
/// The first answer wins.
public struct SyncSend: Sendable {
  /// What the local write changed.
  public let change: SyncChange
  let completion: SyncSendCompletion

  /// The change is sent.
  public func sent() { completion.finish() }

  /// Sending failed. The failure is reported, keeping `error`'s code.
  public func failed(_ error: any Error) { completion.failWith(failure: HostFailure(error)) }
}

/// The sync of a document whose server orders every edit: each local edit
/// waits as a ``SyncSubmission`` until the server's ``SyncAnswer`` settles
/// it.
///
/// Open the document with `sync: .server`, or in a viewer whose
/// ``ViewerConfigBuilder/sync(_:connect:)`` is `.server`. Send what
/// ``pending()`` lists, in order, and pass each answer to ``answer(_:)``.
/// ``observePending()`` tells you when there is something new to send. On
/// a client-order document every call throws
/// ``PDFError/Code/wrongSyncOrder``, and on one without sync
/// ``PDFError/Code/syncDisabled``.
///
/// While submissions wait, a page edit or a signing is refused with
/// ``PDFError/Code/pendingSubmissions``. A server-order document's close
/// doesn't wait for listeners: what is still waiting stays in ``pending()``,
/// and, with a ``SyncStorage``, in storage for the next open.
public struct ServerDocumentSync: Sendable {
  let calls: SyncCalls

  /// Restores rows the server confirmed, or loaded from its store, trusting
  /// them. A server's rows are the record, so there's no overload that
  /// checks an author.
  ///
  /// - Throws: As ``ClientDocumentSync/apply(_:origin:)-(SyncChange,_)``.
  public func apply(_ change: SyncChange, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await calls.apply(change, DocumentSync.applyOptions(author: nil, origin: origin))
  }

  /// Restores a snapshot of the server's rows, trusting them, as
  /// `apply(_:origin:)` restores a change.
  public func apply(_ snapshot: SyncSnapshot, origin: SyncApplyOrigin = SyncApplyOrigin()) async throws(PDFError) -> SyncApplyResult {
    try await calls.apply(snapshot, DocumentSync.applyOptions(author: nil, origin: origin))
  }

  /// The rows the server confirmed, as records.
  public func snapshot() async throws(PDFError) -> SyncSnapshot {
    try await calls.snapshot()
  }

  /// The key of an annotation, the same on every copy of the file, or `nil`
  /// when the document has no such annotation.
  public func keyOf(_ annotation: AnnotationRef) async throws(PDFError) -> SyncKey? {
    try await calls.keyOf(annotation)
  }

  /// The annotation this copy shows under `key`, or `nil` when it shows
  /// none.
  public func refOf(_ key: SyncKey) async throws(PDFError) -> AnnotationRef? {
    try await calls.refOf(key)
  }

  /// A copy of every submission the server hasn't answered, in the order
  /// they were made, edits from before any listener included.
  ///
  /// - Throws: ``PDFError/Code/wrongSyncOrder`` in client order,
  ///   ``PDFError/Code/syncDisabled`` without sync, or
  ///   ``PDFError/Code/permissionDenied`` without `doc.annotate.read` and
  ///   `doc.download`.
  public func pending() async throws(PDFError) -> [SyncSubmission] {
    let calls = calls
    return try await bridgedCancellable { token in
      try await calls.viewer.host.syncPending(documentId: calls.documentID, cancel: token)
    }
  }

  /// The server's answer to one submission, taken in one write. A refused
  /// edit's annotation goes back to the server's row, or away when the
  /// server has none.
  ///
  /// - Returns: `.settled` when it settled a waiting submission, `.ignored`
  ///   when none waited under its id.
  /// - Throws: ``PDFError/Code/wrongSyncOrder`` in client order,
  ///   ``PDFError/Code/invalidInput`` for an answer not of its shape, or
  ///   ``PDFError/Code/permissionDenied`` without `doc.annotate.modify` and
  ///   `doc.annotate.import`.
  public func answer(_ answer: SyncAnswer) async throws(PDFError) -> SyncAnswerOutcome {
    let calls = calls
    return try await bridgedCancellable { token in
      try await calls.viewer.host.syncAnswer(documentId: calls.documentID, answer: answer, cancel: token)
    }
  }

  /// A hint each time a local edit commits a submission, and one soon after
  /// you subscribe when one already waits. Read ``pending()`` when it comes.
  /// The stream finishes when the document closes or the viewer is
  /// destroyed.
  ///
  /// - Throws: As ``pending()``.
  public func observePending() async throws(PDFError) -> AsyncStream<Void> {
    let calls = calls
    return try await calls.viewer.registry.stream(awaiting: { (relay) async throws(PDFError) in
      try await bridged { try await calls.viewer.host.subscribeSyncPending(documentId: calls.documentID, listener: relay) }
    })
  }

  /// How the document's ``SyncStorage`` is doing, or `nil` for a document
  /// opened without one.
  public func recovery() async throws(PDFError) -> SyncRecovery? {
    let calls = calls
    let status = try await bridged { try await calls.viewer.host.syncRecovery(documentId: calls.documentID) }
    return status.map { _ in SyncRecovery(calls: calls) }
  }
}

/// What a storage failure leaves you to do on a server-order document opened
/// with a ``SyncStorage``. Get one with ``ServerDocumentSync/recovery()``.
public struct SyncRecovery: Sendable {
  let calls: SyncCalls

  /// Where the storage stands now.
  ///
  /// - Throws: ``PDFError/Code/notFound`` once the document is gone, or
  ///   ``PDFError/Code/unsupported`` if it no longer keeps anything in
  ///   storage.
  public func status() async throws(PDFError) -> SyncRecoveryStatus {
    let calls = calls
    let status = try await bridged { try await calls.viewer.host.syncRecovery(documentId: calls.documentID) }
    guard let status else {
      throw PDFError(.unsupported, detail: "the document keeps nothing in storage")
    }
    return status
  }

  /// Stores the failed update again without repeating the edit. In
  /// `.failed` a success resumes the waiting edit and the document; in
  /// `.reopen` it only saves the update, since the edit was already
  /// refused. Cancelling stops the wait, not the store.
  ///
  /// - Throws: ``PDFError/Code/noStorageRetry`` when the status's
  ///   `canRetry` is `false`.
  public func retry() async throws(PDFError) {
    let calls = calls
    try await bridgedCancellable { token in
      try await calls.viewer.host.syncRecoveryRetry(documentId: calls.documentID, cancel: token)
    }
  }

  /// The local file as a separate copy, unsaved fields and possibly
  /// unconfirmed edits included, after a storage failure left the document
  /// to reopen. It neither retries storage nor publishes the refused edit.
  ///
  /// - Throws: ``PDFError/Code/noRecoveryCopy`` when the status's
  ///   `canDownloadCopy` is `false`, or ``PDFError/Code/permissionDenied``
  ///   without `doc.download`.
  public func downloadCopy() async throws(PDFError) -> Data {
    let calls = calls
    return try await bridgedCancellable { token in
      try await calls.viewer.host.syncRecoveryDownloadCopy(documentId: calls.documentID, cancel: token)
    }
  }

  /// Each storage failure an edit meets after its automatic retry. While a
  /// stream is open, the failed edit waits for ``retry()`` (up to the
  /// storage's `retryDecisionTimeoutMs`) instead of being refused, so
  /// subscribe before editing. The stream finishes when the document
  /// closes.
  public func failures() async throws(PDFError) -> AsyncStream<SyncFailureOutcome> {
    let calls = calls
    return try await calls.viewer.registry.stream(awaiting: { (relay) async throws(PDFError) in
      try await bridged { try await calls.viewer.host.subscribeSyncFailures(documentId: calls.documentID, listener: relay) }
    })
  }
}

extension EventRelay: SyncChangeListener where Event == SyncChange {
  func onChange(change: SyncChange) { continuation.yield(change) }
  func onEnd() { continuation.finish() }
}

extension EventRelay: SyncSendListener where Event == SyncSend {
  func onChange(change: SyncChange, sent: SyncSendCompletion) throws {
    continuation.yield(SyncSend(change: change, completion: sent))
  }

  func onEnd() throws { continuation.finish() }
}

extension EventRelay: SyncPendingListener where Event == Void {
  func onPending() { continuation.yield(()) }
  func onEnd() { continuation.finish() }
}

extension EventRelay: SyncFailureListener where Event == SyncFailureOutcome {
  func onFailure(outcome: SyncFailureOutcome) { continuation.yield(outcome) }
  func onEnd() { continuation.finish() }
}

extension PDFViewer {
  /// The annotation sync of an open document, in the order it was opened
  /// with.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: `.client`, `.server`, or `.disabled` for a document opened
  ///   without sync. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/notFound`` for a document the viewer
  ///   doesn't hold, or ``PDFError/Code/notReady`` while it's loading or
  ///   locked.
  public func sync(for document: DocumentInfo) async throws(PDFError) -> DocumentSync {
    let calls = SyncCalls(documentID: document.id, viewer: self)
    let order = try await bridged { try await host.syncOrder(documentId: document.id) }
    return switch order {
    case nil: .disabled
    case .client: .client(ClientDocumentSync(calls: calls))
    case .server: .server(ServerDocumentSync(calls: calls))
    }
  }

  /// The client-order sync of a document, without asking its order. Its
  /// calls throw ``PDFError/Code/wrongSyncOrder`` on a server-order
  /// document and ``PDFError/Code/syncDisabled`` on one opened without
  /// sync.
  public func clientSync(for document: DocumentInfo) -> ClientDocumentSync {
    ClientDocumentSync(calls: SyncCalls(documentID: document.id, viewer: self))
  }

  /// The server-order sync of a document, without asking its order. Its
  /// calls throw ``PDFError/Code/wrongSyncOrder`` on a client-order
  /// document and ``PDFError/Code/syncDisabled`` on one opened without
  /// sync.
  public func serverSync(for document: DocumentInfo) -> ServerDocumentSync {
    ServerDocumentSync(calls: SyncCalls(documentID: document.id, viewer: self))
  }
}
