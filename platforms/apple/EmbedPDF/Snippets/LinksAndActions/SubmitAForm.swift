// Take the values a form's Submit button hands over, and send them yourself.

import EmbedPDF
import Foundation

final class SubmitHandler: ActionSubmitHandler {
  struct Refused: Error {}

  // Called on the viewer's kernel thread. Returning accepts the submit; throwing fails it.
  func submit(request: ActionSubmitRequest) throws {
    // The PDF wrote the address. Send only to a server you chose.
    guard let address = request.url, let url = URL(string: address),
      url.scheme?.lowercased() == "https", url.host() == "forms.example.com"
    else { throw Refused() }

    var fields = URLComponents()
    fields.queryItems = request.entries.flatMap { entry -> [URLQueryItem] in
      switch entry.value {
      case let .text(value): [URLQueryItem(name: entry.name, value: value)]
      case let .list(values): values.map { URLQueryItem(name: entry.name, value: $0) }
      case .nameOnly: [URLQueryItem(name: entry.name, value: nil)]
      }
    }
    var post = URLRequest(url: url)
    post.httpMethod = "POST"
    post.setValue("application/x-www-form-urlencoded", forHTTPHeaderField: "Content-Type")
    // URLComponents leaves "+" alone, and a server reads that as a space.
    post.httpBody = Data(
      (fields.percentEncodedQuery ?? "").replacingOccurrences(of: "+", with: "%2B").utf8)
    let request = post
    Task {
      do { print("Sent", try await URLSession.shared.data(for: request).1) } catch { print(error) }
    }
  }
}

/// Installs the handler for one document. Keep the result to take it out again.
func installSubmit(in viewer: PDFViewer, for document: DocumentInfo) async throws -> Registration {
  try await viewer.actions(for: document).setSubmitHandler(SubmitHandler())
}
