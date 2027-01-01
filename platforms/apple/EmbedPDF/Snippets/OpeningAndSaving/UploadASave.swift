// Send a saved PDF to your server, and throw when the server doesn't take it.

import Foundation

private final class RefuseSaveRedirects: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest
  ) async -> URLRequest? {
    nil
  }
}

func upload(
  _ pdf: Data, to address: URL, matching version: String,
  using session: URLSession
) async throws -> String {
  guard session !== URLSession.shared, session.configuration.identifier == nil,
    address.absoluteString == "https://files.example.com/report.pdf"
  else { throw URLError(.unsupportedURL) }
  func isStrongTag(_ value: String) -> Bool {
    let bytes = value.utf8
    guard bytes.count >= 2, bytes.first == 0x22, bytes.last == 0x22 else {
      return false
    }
    return bytes.dropFirst().dropLast().allSatisfy {
      $0 == 0x21 || (0x23...0x7E).contains($0) || $0 >= 0x80
    }
  }

  guard isStrongTag(version) else { throw URLError(.badServerResponse) }

  var request = URLRequest(url: address, timeoutInterval: 30)
  request.httpMethod = "PUT"
  request.setValue(version, forHTTPHeaderField: "If-Match")
  request.setValue("application/pdf", forHTTPHeaderField: "Content-Type")
  let (_, response) = try await session.upload(
    for: request, from: pdf, delegate: RefuseSaveRedirects())
  guard let http = response as? HTTPURLResponse,
    http.statusCode == 200 || http.statusCode == 204,
    let next = http.value(forHTTPHeaderField: "ETag"),
    isStrongTag(next)
  else { throw URLError(.badServerResponse) }
  return next
}
