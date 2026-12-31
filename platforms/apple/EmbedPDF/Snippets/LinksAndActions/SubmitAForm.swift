// Take the values a form's Submit button hands over, and send them yourself.

import EmbedPDF
import Foundation

final class SubmitHandler: ActionSubmitHandler {
  struct Refused: Error {}
  let validate: @Sendable () async throws -> FormValidationResult

  init(validate: @escaping @Sendable () async throws -> FormValidationResult) {
    self.validate = validate
  }

  // Called on the viewer's kernel thread. Returning accepts the submit; throwing fails it.
  func submit(request: ActionSubmitRequest) throws {
    // The PDF wrote the address. Send only to a server you chose.
    guard let address = request.url, let url = URL(string: address),
      url.absoluteString == "https://forms.example.com/submit"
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
    Task { [validate] in
      do {
        let check = try await validate()
        guard check.valid else {
          print("Fill these required fields:", check.missing.map(\.fieldRef))
          return
        }
        let (_, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode)
        else { throw Refused() }
        print("Server accepted the request.")
      } catch { print("Submission failed:", error) }
    }
  }
}

/// Installs the handler for one document. Keep the result to take it out again.
func installSubmit(in viewer: PDFViewer, for document: DocumentInfo) async throws -> Registration {
  let handler = SubmitHandler { [weak viewer] in
    guard let viewer else { throw SubmitHandler.Refused() }
    return try await viewer.form(for: document).validate()
  }
  return try await viewer.actions(for: document).setSubmitHandler(handler)
}
