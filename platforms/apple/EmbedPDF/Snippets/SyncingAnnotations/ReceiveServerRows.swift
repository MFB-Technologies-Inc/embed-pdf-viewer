// Load the server's rows when a document opens, then apply what it accepts after that.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
struct IncompleteRows: Error { let drops: [SyncDrop] }

/// Rows your server accepted, as snapshot text, and their place in the document's stream.
struct ServerRows: Sendable {
  let position: Int
  let text: String
}

/// Run it beside `sendPendingEdits`. `load` returns every row the server has for the document, and `follow`
/// what it accepted after a position, in order.
func receiveRows(
  into sync: ServerDocumentSync, load: @Sendable () async throws -> ServerRows,
  follow: @Sendable (_ position: Int) -> AsyncThrowingStream<ServerRows, any Error>
) async throws {
  let start = try await load()
  func applyRows(_ rows: ServerRows) async throws {
    try Task.checkCancellation()
    let result = try await sync.apply(DocumentSync.parseSnapshot(rows.text))
    guard result.dropped.isEmpty else { throw IncompleteRows(drops: result.dropped) }
  }
  try await applyRows(start)
  for try await rows in follow(start.position) {
    try await applyRows(rows)
  }
  try Task.checkCancellation()
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let square = #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50},"contents":"hello"}"#
let other = try await viewer.open(data, sync: .client)
let mine = try await viewer.open(data, sync: .server)
let empty = try await DocumentSync.stringifySnapshot(viewer.clientSync(for: other).snapshot())
_ = try await viewer.annotations(for: other).create(square, on: viewer.pages(of: other)[0].page)
let rows = try await DocumentSync.stringifySnapshot(viewer.clientSync(for: other).snapshot())
try await receiveRows(into: viewer.serverSync(for: mine)) {
  ServerRows(position: 0, text: empty)
} follow: { position in
  AsyncThrowingStream { stream in
    if position == 0 { stream.yield(ServerRows(position: 1, text: rows)) }
    stream.finish()
  }
}
print("rows:", try await viewer.annotations(for: mine).list().count)
try await viewer.close(mine)
try await viewer.destroy()
