// Send each waiting edit to your server, and hand its answer back.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
struct MismatchedAnswer: Error {}

/// `submit` posts one change under its id, and returns the server's answer as text.
func sendPendingEdits(
  of sync: ServerDocumentSync, submit: @Sendable (_ id: String, _ change: String) async throws -> String
) async throws {
  // Hints once at the start when an edit already waits, then after each local edit.
  for await _ in try await sync.observePending() {
    for submission in try await sync.pending() {
      try Task.checkCancellation()
      let change = try DocumentSync.stringifyChange(submission.change)
      let text = try await submit(submission.submissionId, change)
      let answer = try DocumentSync.parseAnswer(text)
      guard answer.submissionId == submission.submissionId else { throw MismatchedAnswer() }
      // .ignored: nothing waited under that id, as when an answer arrives twice.
      let outcome = try await sync.answer(answer)
      if outcome == .ignored { print("already answered: \(submission.submissionId)") }
    }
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
let work = Task {
  try await sendPendingEdits(of: sync) { id, text in
    // A stand-in that accepts everything, for one new annotation. A real server sets `rev.n` itself.
    let change = try DocumentSync.parseChange(text)
    return try DocumentSync.stringifyAnswer(
      SyncAnswer(
        base: change.base, submissionId: id, records: change.records, none: [], resources: change.resources))
  }
}
while try await !sync.pending().isEmpty { try await Task.sleep(for: .milliseconds(20)) }
print("waiting after:", try await sync.pending().count)
work.cancel()
try await viewer.destroy()
