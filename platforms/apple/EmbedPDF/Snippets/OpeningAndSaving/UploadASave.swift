// Send a saved PDF to your server, and throw when the server doesn't take it.

import Foundation

func upload(
  _ pdf: Data, to address: URL, matching version: String,
  using session: URLSession
) async throws -> String {
  guard version.count >= 2, version.first == "\"", version.last == "\""
  else { throw URLError(.badServerResponse) }

  var request = URLRequest(url: address, timeoutInterval: 30)
  request.httpMethod = "PUT"
  request.setValue(version, forHTTPHeaderField: "If-Match")
  request.setValue("application/pdf", forHTTPHeaderField: "Content-Type")
  let (_, response) = try await session.upload(for: request, from: pdf)
  guard let http = response as? HTTPURLResponse,
    http.statusCode == 200 || http.statusCode == 204,
    let next = http.value(forHTTPHeaderField: "ETag"),
    next.count >= 2, next.first == "\"", next.last == "\""
  else { throw URLError(.badServerResponse) }
  return next
}
