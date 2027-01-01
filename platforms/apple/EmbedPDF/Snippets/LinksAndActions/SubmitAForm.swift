// Take the values a form's Submit button hands over, and send them yourself.

import EmbedPDF
import Foundation

private final class RefuseSubmitRedirects: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest
  ) async -> URLRequest? {
    nil
  }
}

final class SubmitHandler: ActionSubmitHandler {
  struct Refused: Error {}
  typealias Enqueue = @Sendable (@escaping @Sendable () async -> Void) -> Void
  let expected: [FormSubmissionEntry]
  let enqueue: Enqueue
  let validate: @Sendable () async throws -> FormValuesValidation

  init(
    expected: [FormSubmissionEntry], enqueue: @escaping Enqueue,
    validate: @escaping @Sendable () async throws -> FormValuesValidation
  ) {
    self.expected = expected
    self.enqueue = enqueue
    self.validate = validate
  }

  // Called on the viewer's kernel thread. Returning accepts the submit; throwing fails it.
  func submit(request: ActionSubmitRequest) throws {
    // The PDF wrote the address. Send only to a server you chose.
    guard request.entries == expected,
      let address = request.url, let url = URL(string: address),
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
    enqueue { [validate] in
      do {
        try Task.checkCancellation()
        let check = try await validate()
        guard check.valid else {
          print("Check the required fields and invalid answers.")
          return
        }
        try Task.checkCancellation()
        let session = URLSession(configuration: .ephemeral)
        defer { session.finishTasksAndInvalidate() }
        let (_, response) = try await session.data(
          for: request, delegate: RefuseSubmitRedirects())
        guard let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode)
        else { throw Refused() }
        print("Server accepted the request.")
      } catch { print("Submission failed.") }
    }
  }
}

/// Installs the handler for one document. Keep the result to take it out again.
func installSubmit(
  in viewer: PDFViewer, for document: DocumentInfo,
  expected: [FormSubmissionEntry], enqueue: @escaping SubmitHandler.Enqueue
) async throws -> Registration {
  let handler = SubmitHandler(expected: expected, enqueue: enqueue) { [weak viewer] in
    guard let viewer else { throw SubmitHandler.Refused() }
    let form = try await viewer.form(for: document)
    guard try await form.status() == .ready else { throw SubmitHandler.Refused() }
    return try await form.validateValues()
  }
  return try await viewer.actions(for: document).setSubmitHandler(handler)
}
