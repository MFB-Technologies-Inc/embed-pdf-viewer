// Send each waiting edit to your server, and hand its answer back.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
struct MismatchedAnswer: Error {}

/// Post the original ID and change and return the saved answer as text.
/// Throw on failure, timeout or cancellation. A timeout can mean the server
/// saved the answer but you didn't receive it. Retry with the same ID and text.
typealias Submit = @Sendable (_ id: String, _ change: String) async throws -> String

func sendPendingEdits(of sync: ServerDocumentSync, submit: @escaping Submit) async throws {
  // A hint arrives when a submission commits, and shortly after
  // subscribing if anything already waits. Each hint means to
  // read the queue again.
  for await _ in try await sync.observePending() {
    guard !Task.isCancelled else { return }
    // Stopping the listener must let an in-flight answer finish.
    try await Task { try await drain(sync, submit: submit) }.value
  }
}

/// Also call once after stopping the live sender to finish an unstored queue.
func drain(_ sync: ServerDocumentSync, submit: Submit) async throws {
  for submission in try await sync.pending() {
    try Task.checkCancellation()
    let change = try DocumentSync.stringifyChange(submission.change)
    let text = try await submit(submission.submissionId, change)
    let answer = try DocumentSync.parseAnswer(text)
    guard answer.submissionId == submission.submissionId else { throw MismatchedAnswer() }
    // .ignored: nothing waited under that id, as when an answer arrives twice.
    let outcome = try await sync.answer(answer)
    if outcome == .ignored { throw MismatchedAnswer() }
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data, sync: .server)
let sync = viewer.serverSync(for: document)
let page = try await viewer.pages(of: document)[0].page
let square = #"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#
_ = try await viewer.annotations(for: document).create(square, on: page)
print("waiting before:", try await sync.pending().count)
try await drain(sync) { id, text in
  // A stand-in that accepts everything, for one new annotation. A real server sets `rev.n` itself.
  let change = try DocumentSync.parseChange(text)
  return try DocumentSync.stringifyAnswer(
    SyncAnswer(
      base: change.base, submissionId: id, records: change.records, none: [], resources: change.resources))
}
guard try await sync.pending().isEmpty else { throw MismatchedAnswer() }
try await viewer.close(document)
try await viewer.destroy()
