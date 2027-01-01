// Read each submit of a document's form where you need it, without a handler.

import EmbedPDF
import Foundation

@MainActor
func showSubmissions(of document: DocumentInfo, in viewer: PDFViewer) async throws {
  let form = try await viewer.form(for: document)
  for await submission in form.submissions {
    // Check submission.entries against the answers the user confirmed.
    // Send them only to a server your app chose.
    print("Received \(submission.entries.count) form entries.")
  }
}
