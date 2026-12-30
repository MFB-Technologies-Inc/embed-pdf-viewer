// Read each submit of a document's form where you need it, without a handler.

import EmbedPDF
import Foundation

@MainActor
func showSubmissions(of document: DocumentInfo, in viewer: PDFViewer) async throws {
  let form = try await viewer.form(for: document)
  for await submission in form.submissions {
    // The values by field name. Send them to an address of your own, never to `url` unchecked.
    print("Submitted as", submission.format, "for", submission.url ?? "no address")
    for entry in submission.entries { print(entry.name, entry.value) }
  }
}
