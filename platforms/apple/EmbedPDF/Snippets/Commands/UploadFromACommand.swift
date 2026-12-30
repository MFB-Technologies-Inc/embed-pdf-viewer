// Send what the download command saves to a server. The command fails when the upload does.

import EmbedPDF
import Foundation

struct Uploader: ViewerFileSaver {
  let address: URL

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    // A snapshot arrives here too, and must not replace the PDF.
    guard context.kind == .document else {
      throw PDFError(.unsupported, detail: "Only the document goes to the server")
    }
    var request = URLRequest(url: address)
    request.httpMethod = "PUT"
    request.setValue(file.contentType, forHTTPHeaderField: "Content-Type")
    let (_, response) = try await URLSession.shared.upload(for: request, from: file.bytes)
    guard let status = (response as? HTTPURLResponse)?.statusCode, (200..<300).contains(status) else {
      throw URLError(.badServerResponse)
    }
    return .saved  // The document has no unsaved changes now.
  }
}

/// Runs the command. Returns what to tell the user, or `nil` when there's nothing to say.
func download(_ document: DocumentInfo, in viewer: PDFViewer) async -> String? {
  do {
    _ = try await viewer.commands().execute("document:download", document: document)
    return nil
  } catch {
    return "The document wasn't saved: \(error.localizedDescription)"
  }
}
