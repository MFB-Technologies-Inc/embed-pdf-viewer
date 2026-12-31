// Send what the download command saves to a server. The command fails when the upload does.

import EmbedPDF
import Foundation

struct Uploader: ViewerFileSaver {
  let address: URL
  let documentID: String

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    // A snapshot arrives here too, and must not replace the PDF.
    guard context.kind == .document, context.documentId == documentID else {
      throw PDFError(.unsupported, detail: "Only the document goes to the server")
    }
    try Task.checkCancellation()
    var request = URLRequest(url: address)
    request.httpMethod = "PUT"
    request.setValue(file.contentType, forHTTPHeaderField: "Content-Type")
    let (_, response) = try await URLSession.shared.upload(for: request, from: file.bytes)
    guard let status = (response as? HTTPURLResponse)?.statusCode, [200, 201, 204].contains(status) else {
      throw URLError(.badServerResponse)
    }
    return .saved  // The server accepted this copy.
  }
}

func installUploader(for document: DocumentInfo, in viewer: PDFViewer, address: URL) throws {
  try viewer.setPlatform(Uploader(address: address, documentID: document.id))
}
