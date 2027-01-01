// Send what the download command saves to a server. The command fails when the upload does.

import EmbedPDF
import EmbedPDFUI
import Foundation
import Observation

private final class RefuseCommandRedirects: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest
  ) async -> URLRequest? {
    nil
  }
}

private struct Uploader: ViewerFileSaver {
  let address: URL
  let documentID: String
  let network: URLSession

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    // A snapshot arrives here too, and must not replace the PDF.
    guard context.kind == .document, context.documentId == documentID else {
      throw PDFError(.unsupported, detail: "Only the document goes to the server")
    }
    try Task.checkCancellation()
    guard address.absoluteString == "https://files.example.com/report.pdf"
    else { throw URLError(.unsupportedURL) }
    var request = URLRequest(url: address)
    request.httpMethod = "PUT"
    request.setValue(file.contentType, forHTTPHeaderField: "Content-Type")
    let (_, response) = try await network.upload(
      for: request, from: file.bytes, delegate: RefuseCommandRedirects())
    guard let status = (response as? HTTPURLResponse)?.statusCode, [200, 201, 204].contains(status) else {
      throw URLError(.badServerResponse)
    }
    return .saved  // The server accepted this copy.
  }
}

@MainActor @Observable
final class DocumentUpload {
  let session: PDFReaderModel.Session
  private(set) var running = false
  private(set) var message: String?

  init(
    session: PDFReaderModel.Session, address: URL, network: URLSession
  ) throws {
    guard network !== URLSession.shared, network.configuration.identifier == nil
    else { throw URLError(.unsupportedURL) }
    self.session = session
    try session.viewer.setPlatform(
      Uploader(address: address, documentID: session.document.id, network: network))
  }

  func download() {
    guard !running else { return }
    running = true
    message = nil
    Task {
      defer { running = false }
      do {
        let commands = try await session.viewer.commands()
        switch try await commands.execute("document:download", document: session.document) {
        case .executed: message = "Download command ran."
        case .rejected: message = "Download unavailable."
        }
      } catch {
        message = "Check the server before retrying."
      }
    }
  }
}
