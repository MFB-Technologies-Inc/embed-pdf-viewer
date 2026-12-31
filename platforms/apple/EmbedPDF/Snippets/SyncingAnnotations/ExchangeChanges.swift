// Send this copy's edits as text, and apply the changes that arrive.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
struct IncompleteChange: Error { let drops: [SyncDrop] }

func exchange(
  _ sync: ClientDocumentSync, incoming: AsyncStream<String>,
  send: @escaping @Sendable (String) async throws -> Void
) async throws -> (sending: Task<Void, any Error>, receiving: Task<Void, any Error>) {
  let changes = try await sync.observeChanges()
  try Task.checkCancellation()
  let sending = Task {
    for await change in changes {
      try await send(DocumentSync.stringifyChange(change))
    }
  }
  let receiving = Task {
    // Only changes your server has checked.
    for await text in incoming {
      try Task.checkCancellation()
      let result = try await sync.apply(DocumentSync.parseChange(text))
      guard result.dropped.isEmpty else { throw IncompleteChange(drops: result.dropped) }
    }
  }
  return (sending, receiving)
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let mine = try await viewer.open(data, sync: .client)
let theirs = try await viewer.open(data, sync: .client)
let (toTheirs, wire) = AsyncStream<String>.makeStream()
let (toMine, back) = AsyncStream<String>.makeStream()
let first = try await exchange(viewer.clientSync(for: mine), incoming: toMine) { wire.yield($0) }
let second = try await exchange(viewer.clientSync(for: theirs), incoming: toTheirs) { back.yield($0) }
let page = try await viewer.pages(of: mine)[0].page
let square = #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#
let ref = try await viewer.annotations(for: mine).create(square, on: page)
// The only edit was the confirmed create above. Keep a copy until delivery.
let key = try await viewer.clientSync(for: mine).keyOf(ref)
let snapshot = try await viewer.clientSync(for: mine).snapshot()
back.finish()
try await first.receiving.value
try await viewer.close(mine)
try await first.sending.value
wire.finish()
try await second.receiving.value
struct MissingDelivery: Error {}
guard let key, try await viewer.clientSync(for: theirs).refOf(key) != nil else { throw MissingDelivery() }
print("Delivered", snapshot.records.count, "record(s)")
try await viewer.close(theirs)
try await second.sending.value
try await viewer.destroy()
