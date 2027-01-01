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
  guard session.configuration.identifier == nil,
    address.absoluteString == "https://files.example.com/report.pdf"
  else { throw URLError(.unsupportedURL) }
  guard version.count >= 2, version.first == "\"", version.last == "\""
  else { throw URLError(.badServerResponse) }

  var request = URLRequest(url: address, timeoutInterval: 30)
  request.httpMethod = "PUT"
  request.setValue(version, forHTTPHeaderField: "If-Match")
  request.setValue("application/pdf", forHTTPHeaderField: "Content-Type")
  let (_, response) = try await session.upload(
    for: request, from: pdf, delegate: RefuseSaveRedirects())
  guard let http = response as? HTTPURLResponse,
    http.statusCode == 200 || http.statusCode == 204,
    let next = http.value(forHTTPHeaderField: "ETag"),
    next.count >= 2, next.first == "\"", next.last == "\""
  else { throw URLError(.badServerResponse) }
  return next
}
