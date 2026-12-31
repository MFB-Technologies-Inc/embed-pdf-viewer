// Join a room for each document the viewer opens, before anyone can edit it.

import EmbedPDF

struct IncompleteRoomUpdate: Error { let drops: [SyncDrop] }

/// Your transport. Buffer incoming changes from the moment you join.
protocol Room: Sendable {
  /// The snapshot your server keeps, in its stored parts, or none for a new room.
  func snapshot() async throws -> [String]
  /// Changes your server has checked, from the moment you joined.
  var incoming: AsyncStream<String> { get }
  func send(_ text: String) async throws
  func leave() async
}

func makeViewer(
  identity: SyncIdentity, scope: [String],
  joinRoom: @escaping @Sendable (String) async throws -> any Room,
  report: @escaping @Sendable (any Error) -> Void
) throws -> PDFViewer {
  let builder = ViewerConfigBuilder().interaction().annotation().identity(identity).scope(scope)
  let config = builder.sync(.client) { connection in
    guard case .client(let sync) = connection.sync else { return nil }
    let sends = try await sync.observeSends()
    let base = try await sync.snapshot().base
    let room = try await joinRoom("\(base.sha256)/\(base.layerSha256 ?? "none")")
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
          try await room.send(DocumentSync.stringifyChange(send.change))
          send.sent()
        } catch {
          report(error)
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
      } catch {
        // Stop here. Keep the stream position so reconnect can recover missed edits.
        if !Task.isCancelled { report(error) }
      }
    }
    return {
      sending.cancel()
      receiving.cancel()
      await room.leave()
    }
  }
  return try PDFViewer(config)
}
