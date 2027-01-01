// Read each submit of a document's form where you need it, without a handler.

import EmbedPDF
import Foundation

@MainActor
func showSubmissions(
  of document: DocumentInfo, in viewer: PDFViewer,
  show: ([FormSubmissionEntry]) -> Void
) async throws {
  let form = try await viewer.form(for: document)
  for await submission in form.submissions {
    guard !Task.isCancelled else { return }
    // Check the entries against the answers the user confirmed.
    // Send them only to a server your app chose.
    show(submission.entries)
  }
}
