// Join a room for each document the viewer opens, before anyone can edit it.

import EmbedPDF

/// Your transport.
protocol Room: Sendable {
  /// The snapshot your server keeps, in its stored parts, or none for a new room.
  func snapshot() async throws -> [String]
  /// Changes your server has checked, from the moment you joined.
  var incoming: AsyncStream<String> { get }
  func send(_ text: String) async throws
  func leave() async
}

func makeViewer(joinRoom: @escaping @Sendable (String) async throws -> any Room) throws -> PDFViewer {
  let config = ViewerConfigBuilder().interaction().annotation().sync(.client) { connection in
    guard case .client(let sync) = connection.sync else { return nil }
    let sends = try await sync.observeSends()
    // The document id is this viewer's own. The file's hash is the same on every copy.
    let room = try await joinRoom(sync.snapshot().base.sha256)
    // What the others did before this copy joined.
    for part in try await room.snapshot() {
      _ = try await sync.apply(DocumentSync.parseSnapshot(part))
    }
    let sending = Task {
      for await send in sends {
        do {
          try await room.send(DocumentSync.stringifyChange(send.change))
          send.sent()
        } catch {
          send.failed(error)  // Arrives on observeReportedErrors().
        }
      }
    }
    let receiving = Task {
      for await text in room.incoming {
        let change: SyncChange
        do {
          change = try DocumentSync.parseChange(text)
        } catch {
          // Perhaps from a newer version of the app. Skipping it would lose it for good.
          print("stopped receiving, update the app: \(error)")
          break
        }
        do {
          // Trusts what it's given. To check a change here, pass the sender as `author:`.
          _ = try await sync.apply(change)
        } catch {
          print("a change wasn't applied: \(error)")
        }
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
