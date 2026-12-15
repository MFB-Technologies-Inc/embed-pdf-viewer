internal import EmbedPDFBindings
import Foundation

final class EventRelay<Event: Sendable>: @unchecked Sendable {
  let continuation: AsyncStream<Event>.Continuation

  init(_ continuation: AsyncStream<Event>.Continuation) {
    self.continuation = continuation
  }
}

extension EventRelay: DocumentEventListener where Event == DocumentEvent {
  func onEvent(event: DocumentEvent) {
    continuation.yield(event)
  }
}

final class StateRelay: ViewerDelegate, @unchecked Sendable {
  let revisions: StateRevisionHub
  let errorHub: ReportedErrorHub

  init(revisions: StateRevisionHub, errorHub: ReportedErrorHub) {
    self.revisions = revisions
    self.errorHub = errorHub
  }

  func stateChanged(revision: UInt64) {
    revisions.yield(revision)
  }

  func report(error: ViewerError) {
    errorHub.yield(PDFError(error))
  }
}

final class StreamRegistry: @unchecked Sendable {
  private let lock = NSLock()
  private var finishers: [UUID: @Sendable () -> Void] = [:]
  private var isFinished = false

  func stream<Event: Sendable>(
    subscribe: (EventRelay<Event>) -> Subscription
  ) -> AsyncStream<Event> {
    let (stream, continuation) = AsyncStream<Event>.makeStream()
    let subscription = subscribe(EventRelay(continuation))
    let id = UUID()
    continuation.onTermination = { [weak self] _ in
      self?.remove(id)
      subscription.cancel()
    }
    if register(id, { continuation.finish() }) {
      continuation.finish()
    }
    return stream
  }

  /// `stream(subscribe:)` for a subscription the viewer can refuse. The
  /// stream is registered before the subscription is asked for, so a viewer
  /// destroyed in between still finishes it, and so does a listener that
  /// hears its end first.
  func stream<Event: Sendable>(
    awaiting subscribe: (EventRelay<Event>) async throws(PDFError) -> Subscription
  ) async throws(PDFError) -> AsyncStream<Event> {
    let (stream, continuation) = AsyncStream<Event>.makeStream()
    let id = UUID()
    continuation.onTermination = { [weak self] _ in self?.remove(id) }
    if register(id, { continuation.finish() }) {
      continuation.finish()
    }
    let subscription: Subscription
    do {
      subscription = try await subscribe(EventRelay(continuation))
    } catch {
      continuation.finish()
      throw error
    }
    continuation.onTermination = { [weak self] _ in
      self?.remove(id)
      subscription.cancel()
    }
    return stream
  }

  func finishAll() {
    let pending = lock.withLock {
      isFinished = true
      let pending = Array(finishers.values)
      finishers = [:]
      return pending
    }
    for finish in pending { finish() }
  }

  private func register(_ id: UUID, _ finish: @escaping @Sendable () -> Void) -> Bool {
    lock.withLock {
      if isFinished { return true }
      finishers[id] = finish
      return false
    }
  }

  private func remove(_ id: UUID) {
    lock.withLock { _ = finishers.removeValue(forKey: id) }
  }
}
