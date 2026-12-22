public import EmbedPDFBindings
import Foundation

/// The viewer's annotation sync, as ``ViewerConfigBuilder/sync(_:connect:)``
/// sets it: the `order` every document keeps unless its open says
/// otherwise, and the `connector` that connects each one.
public typealias ViewerSyncConfig = EmbedPDFBindings.ViewerSyncConfig

/// Connects one document to your app's transport: what
/// ``ViewerConfigBuilder/sync(_:connect:)`` calls for each document opened in
/// the viewer's order, before the viewer creates the document's plugins and
/// so before any write.
///
/// The document stays loading until it returns, so wait only for the
/// initial setup: a connection that waits for the document to open never
/// finishes. Its task is cancelled when the open is cancelled or rolled
/// back. A throw fails the open with ``PDFError/Code/operationFailed``.
/// Return a ``SyncCleanup`` to end what it started, such as leaving a room.
public typealias SyncConnect = @Sendable (SyncConnection) async throws -> SyncCleanup?

/// Ends what a ``SyncConnect`` started, once, when the document closes or its
/// open is rolled back. The close waits for it up to its deadline (10
/// seconds for the whole close). A throw is reported on
/// ``PDFViewer/observeReportedErrors()``, and the document closes anyway.
public typealias SyncCleanup = @Sendable () async throws -> Void

/// One document a ``SyncConnect`` connects.
public struct SyncConnection: Sendable {
  /// The document's id, as its ``DocumentInfo`` will carry it.
  public let documentID: String
  /// The document's sync, in the viewer's order. Its calls answer from now
  /// on. For a client-order document, send from
  /// ``ClientDocumentSync/observeSends()``: the close waits for each send
  /// you haven't answered before the connection aborts.
  public let sync: DocumentSync
  let signal: SyncConnectSignal
  let waiters = AbortWaiters()

  /// Whether the connection is over: its setup failed or was cancelled, or
  /// the document is closing and the last edits have reached their streams.
  public var isAborted: Bool { signal.isAborted() }

  /// Returns once the connection is over, as ``isAborted`` says, just
  /// before the cleanup runs. Close your transport here.
  ///
  /// Cancelling the waiting task returns at once and leaves nothing
  /// waiting. A viewer destroyed before the connection aborts never tells
  /// it, so tie a long wait to a task you cancel with the viewer.
  public func aborted() async {
    if signal.isAborted() { return }
    await waiters.wait(on: signal)
  }
}

/// The waits on one connection's abort, behind one listener: the signal
/// can't drop a listener, so a cancelled wait leaves only its own entry,
/// which it removes.
final class AbortWaiters: SyncConnectAbortListener, @unchecked Sendable {
  private let lock = NSLock()
  private var listening = false
  private var waiting: [UUID: CheckedContinuation<Void, Never>] = [:]

  func wait(on signal: SyncConnectSignal) async {
    let id = UUID()
    await withTaskCancellationHandler {
      await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
        let listen = lock.withLock {
          waiting[id] = continuation
          defer { listening = true }
          return !listening
        }
        // The waiters don't keep the signal: it holds them until it aborts.
        if listen { signal.onAbort(listener: self) }
        // An abort or a cancel before the entry was in has already passed.
        if signal.isAborted() || Task.isCancelled { resume(id) }
      }
    } onCancel: {
      resume(id)
    }
  }

  private func resume(_ id: UUID) {
    lock.withLock { waiting.removeValue(forKey: id) }?.resume()
  }

  func onAbort() throws {
    let all = lock.withLock {
      defer { waiting = [:] }
      return Array(waiting.values)
    }
    for continuation in all { continuation.resume() }
  }
}

/// Cancels a connect's task when its signal aborts.
private final class AbortCanceller: SyncConnectAbortListener, Sendable {
  let task: Task<Void, Never>

  init(_ task: Task<Void, Never>) {
    self.task = task
  }

  func onAbort() throws { task.cancel() }
}

/// The viewer's ``SyncConnect`` as the engine calls it. The config holds an
/// unbound one; each ``PDFViewer`` binds a copy of its own to itself.
final class SyncConnectorBridge: SyncConnector, @unchecked Sendable {
  let order: SyncOrder
  let connect: SyncConnect
  private let lock = NSLock()
  private weak var viewer: PDFViewer?
  private var cleanups: [String: SyncCleanup] = [:]

  init(order: SyncOrder, connect: @escaping SyncConnect) {
    self.order = order
    self.connect = connect
  }

  /// A fresh bridge over the same closure, for one viewer.
  func unbound() -> SyncConnectorBridge { SyncConnectorBridge(order: order, connect: connect) }

  func bind(_ viewer: PDFViewer) { lock.withLock { self.viewer = viewer } }

  func connect(documentId: String, completion: SyncConnectCompletion, signal: SyncConnectSignal) throws {
    guard let viewer = lock.withLock({ viewer }) else {
      throw HostError.Failed(detail: "the viewer is gone")
    }
    let calls = SyncCalls(documentID: documentId, viewer: viewer)
    let sync: DocumentSync = switch order {
    case .client: .client(ClientDocumentSync(calls: calls))
    case .server: .server(ServerDocumentSync(calls: calls))
    }
    let connection = SyncConnection(documentID: documentId, sync: sync, signal: signal)
    let task = Task {
      do {
        let cleanup = try await connect(connection)
        lock.withLock { cleanups[documentId] = cleanup }
        completion.finish()
      } catch {
        completion.failWith(failure: HostFailure(error))
      }
    }
    // An open cancelled or rolled back stops a connect still running.
    signal.onAbort(listener: AbortCanceller(task))
    if signal.isAborted() { task.cancel() }
  }

  func end(documentId: String, completion: SyncConnectCompletion) throws {
    let cleanup = lock.withLock { cleanups.removeValue(forKey: documentId) }
    Task {
      do {
        try await cleanup?()
        completion.finish()
      } catch {
        completion.failWith(failure: HostFailure(error))
      }
    }
  }
}

extension ViewerConfig {
  /// The config with a connector of its own for one viewer, and that
  /// connector, to bind once the viewer exists.
  func boundSync() -> (ViewerConfig, SyncConnectorBridge?) {
    guard let sync, let bridge = sync.connector as? SyncConnectorBridge else { return (self, nil) }
    var config = self
    let own = bridge.unbound()
    config.sync = ViewerSyncConfig(order: sync.order, connector: own)
    return (config, own)
  }
}
