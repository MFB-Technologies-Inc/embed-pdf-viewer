// Save every annotation that differs from the file as opened, and load it into another copy.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let current = try await viewer.open(data, sync: .client)
let late = try await viewer.open(data, sync: .client)
let page = try await viewer.pages(of: current)[0].page
let square = #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#
_ = try await viewer.annotations(for: current).create(square, on: page)
// snippet.show
// On a copy that's up to date. A snapshot past the size limits comes in several parts.
func snapshotParts(
  of document: DocumentInfo, in viewer: PDFViewer,
  // Check each expected write with editing paused. Use an independent
  // listener or check the expected value with isPending false. Throw on
  // refusal, timeout or cancellation.
  confirmEdits: @Sendable () async throws -> Void
) async throws -> [String] {
  _ = try await viewer.save(document)
  try await confirmEdits()
  try Task.checkCancellation()
  let snapshot = try await viewer.clientSync(for: document).snapshot()
  return try DocumentSync.splitSnapshot(snapshot).map(DocumentSync.stringifySnapshot)
}

// On the copy that joins, opened from the same bytes.
struct IncompleteSnapshot: Error { let drops: [SyncDrop] }
func load(_ parts: [String], into joining: ClientDocumentSync) async throws {
  guard !parts.isEmpty else {
    throw PDFError(.invalidInput, detail: "Missing snapshot.")
  }
  for text in parts {
    try Task.checkCancellation()
    let result = try await joining.apply(DocumentSync.parseSnapshot(text))
    guard result.dropped.isEmpty else { throw IncompleteSnapshot(drops: result.dropped) }
  }
}
// snippet.hide
// The only write was the awaited create above.
let parts = try await snapshotParts(of: current, in: viewer) {}
try await load(parts, into: viewer.clientSync(for: late))
try await viewer.destroy()
