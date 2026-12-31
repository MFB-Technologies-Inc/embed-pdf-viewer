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
_ = try await viewer.save(current)
let snapshot = try await viewer.clientSync(for: current).snapshot()
let parts = try DocumentSync.splitSnapshot(snapshot).map(DocumentSync.stringifySnapshot)

// On the copy that joins, opened from the same bytes.
let joining = viewer.clientSync(for: late)
struct IncompleteSnapshot: Error { let drops: [SyncDrop] }
for text in parts {
  try Task.checkCancellation()
  let result = try await joining.apply(DocumentSync.parseSnapshot(text))
  guard result.dropped.isEmpty else { throw IncompleteSnapshot(drops: result.dropped) }
  print("\(result.applied.count) applied, \(result.superseded.count) already there")
}
// snippet.hide
try await viewer.destroy()
