// Ask for a document's password until it opens or the user gives up.

import EmbedPDF

/// `ask` shows your prompt, with a message after a wrong password, and answers `nil` when it's cancelled.
func unlock(
  _ document: DocumentInfo, in viewer: PDFViewer, ask: (_ message: String?) async -> String?
) async throws -> DocumentInfo? {
  var current = document
  var message: String?
  while current.status == .locked {
    guard let password = await ask(message) else {
      try await viewer.close(document)
      return nil
    }
    do {
      try await viewer.unlock(document, password: password)
    } catch {
      guard error.code == .permissionDenied else { throw error }
      message = "That password isn't right. Try again."
    }
    guard let updated = try await viewer.document(id: document.id) else { return nil }
    current = updated
  }
  return current
}
