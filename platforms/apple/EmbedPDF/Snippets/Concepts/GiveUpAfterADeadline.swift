// Give a long call a time limit by cancelling its task.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// Requests cancellation at the deadline and waits for the actual outcome.
func within<Value: Sendable>(
  _ limit: Duration, _ call: @escaping @Sendable () async throws -> Value
) async throws -> Value {
  let work = Task { try await call() }
  let timer = Task {
    try await Task.sleep(for: limit)
    work.cancel()
  }
  defer { timer.cancel() }
  return try await withTaskCancellationHandler {
    try await work.value
  } onCancel: {
    work.cancel()
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().search(SearchConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let search = try await viewer.search(for: document)
// snippet.show
do {
  let hits = try await within(.seconds(5)) { try await search.findAll(SearchQuery(text: "the")) }
  print("found \(hits.count)")
} catch PDFError.Code.operationCancelled {
  print("gave up")
}
// snippet.hide
do {
  _ = try await within(.nanoseconds(1)) { try await search.findAll(SearchQuery(text: "the")) }
  print("in time")
} catch PDFError.Code.operationCancelled {
  print("gave up")
}
try await viewer.destroy()
