// Send this copy's edits as text, and apply the changes that arrive.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
struct IncompleteChange: Error { let drops: [SyncDrop] }

/// Runs until the task is cancelled, or until sending or applying fails.
func exchange(
  _ sync: ClientDocumentSync,
  incoming: AsyncStream<String>,
  send: @escaping @Sendable (String) async throws -> Void
) async throws {
  // Subscribed before anyone edits: an earlier change is in snapshot() only.
  let changes = try await sync.observeChanges()
  try await withThrowingTaskGroup(of: Void.self) { group in
    group.addTask {
      for await change in changes { try await send(DocumentSync.stringifyChange(change)) }
    }
    group.addTask {
      // Trusts what it's given: `incoming` holds changes your server already checked.
      for await text in incoming {
        let result = try await sync.apply(DocumentSync.parseChange(text))
        guard result.dropped.isEmpty else { throw IncompleteChange(drops: result.dropped) }
      }
    }
    // Not `waitForAll()`, which would keep receiving after a send has failed.
    while try await group.next() != nil {}
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let mine = try await viewer.open(data, sync: .client)
let theirs = try await viewer.open(data, sync: .client)
let (toTheirs, wire) = AsyncStream<String>.makeStream()
let (toMine, _) = AsyncStream<String>.makeStream()
let mySync = viewer.clientSync(for: mine)
let theirSync = viewer.clientSync(for: theirs)
let sending = Task { try await exchange(mySync, incoming: toMine) { wire.yield($0) } }
let receiving = Task { try await exchange(theirSync, incoming: toTheirs) { _ in } }
try await Task.sleep(for: .milliseconds(200))
let received = try await viewer.annotations(for: theirs)
let events = received.events
let page = try await viewer.pages(of: mine)[0].page
let square = #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#
_ = try await viewer.annotations(for: mine).create(square, on: page)
for await event in events {
  guard case .created = event else { continue }
  print("the other copy has \(try await received.list().count) annotation(s)")
  break
}
sending.cancel()
receiving.cancel()
try await viewer.destroy()
