// Follow document events, match errors by code and cancel a long call.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().search(SearchConfig()))
try await viewer.start()

// Subscribe before the call whose events you want.
let events = viewer.documentEvents
let watcher = Task {
  for await event in events {
    if case let .opened(document) = event { print("opened \(document.id)") }
  }
}

let document = try await viewer.open(data)

// A page is identified by its PageRef, which stays the same when pages move.
// Geometry is in PDF points, origin at the top left, y pointing down.
if let first = try await viewer.page(at: 0, in: document) {
  print(first.page, first.width, first.height)
}

// Cancelling the task cancels the engine call; it throws operationCancelled.
let search = try await viewer.search(for: document)
let task = Task { try await search.findAll(SearchQuery(text: "e")) }
task.cancel()
do {
  _ = try await task.value
} catch PDFError.Code.operationCancelled {
  print("cancelled")
}

watcher.cancel()
try await viewer.destroy()
