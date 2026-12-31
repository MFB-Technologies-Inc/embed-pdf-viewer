// Join a room for each document the viewer opens, before anyone can edit it.

import EmbedPDF
import Foundation

struct IncompleteRoomUpdate: Error { let drops: [SyncDrop] }

/// One subscription per open document. Bound every wait, handle cancellation
/// and record failures even when the viewer has stopped waiting.
protocol Room: Sendable {
  /// Return all parts of one trusted snapshot or none for a new room.
  /// Throw on an incomplete read and reload from scratch on reconnect.
  func snapshot() async throws -> [String]

  /// Buffer checked changes from join. On an unexpected end, record the
  /// disconnect with stopForRecovery before finishing the stream.
  var incoming: AsyncStream<String> { get }

  /// Stop delivery and finish incoming without waiting for leave or close.
  /// Keep later changes for reconnecting. Throw if you can't ensure this.
  func finishIncoming() async throws

  /// Return after durable storage. Retry until acknowledged across restarts.
  /// Throw if storage fails, even if delivery is uncertain.
  func enqueue(_ text: String) async throws

  /// Record the cause, pause edits and block ordinary close until recovery.
  /// Return immediately, even during cleanup.
  func stopForRecovery(_ error: any Error)

  /// Retain this task in this subscription's own close state.
  func trackReceiver(_ task: Task<Void, Never>)

  /// Release only this subscription. Preserve the outgoing queue.
  func leave() async
}

func makeViewer(
  identity: SyncIdentity, scope: [String],
  // Register this subscription under the viewer and document IDs.
  // Clean up before throwing on failure, timeout or cancellation.
  joinRoom: @escaping @Sendable (
    _ viewerID: UUID, _ documentID: String, _ baseID: String
  ) async throws -> any Room
) throws -> PDFViewer {
  let viewerID = UUID()
  let builder = ViewerConfigBuilder().interaction().annotation().identity(identity).scope(scope)
  let config = builder.sync(.client) { connection in
    guard case .client(let sync) = connection.sync else { return nil }
    let sends = try await sync.observeSends()
    let base = try await sync.snapshot().base
    let baseID = "\(base.sha256)/\(base.layerSha256 ?? "none")"
    let room = try await joinRoom(viewerID, connection.documentID, baseID)
    let incoming = room.incoming
    do {
      for part in try await room.snapshot() {
        try Task.checkCancellation()
        let result = try await sync.apply(DocumentSync.parseSnapshot(part))
        guard result.dropped.isEmpty else { throw IncompleteRoomUpdate(drops: result.dropped) }
      }
      try Task.checkCancellation()
    } catch {
      await room.leave()
      throw error
    }
    let sending = Task {
      for await send in sends {
        do {
          let text = try DocumentSync.stringifyChange(send.change)
          try await room.enqueue(text)
          send.sent()
        } catch {
          room.stopForRecovery(error)
          send.failed(error)
        }
      }
    }
    let receiving = Task {
      do {
        for await text in incoming {
          // Only changes already checked by the server.
          let result = try await sync.apply(DocumentSync.parseChange(text))
          guard result.dropped.isEmpty else { throw IncompleteRoomUpdate(drops: result.dropped) }
        }
        try Task.checkCancellation()
      } catch {
        room.stopForRecovery(error)
      }
    }
    room.trackReceiver(receiving)
    return {
      receiving.cancel()
      sending.cancel()
      await receiving.value
      await sending.value
      await room.leave()
    }
  }
  return try PDFViewer(config)
}
