// Send a saved PDF to your server, and throw when the server doesn't take it.

import Foundation

func upload(_ pdf: Data, to address: URL, matching version: String) async throws -> String {
  var request = URLRequest(url: address, timeoutInterval: 30)
  request.httpMethod = "PUT"
  request.setValue(version, forHTTPHeaderField: "If-Match")
  request.setValue("application/pdf", forHTTPHeaderField: "Content-Type")
  let (_, response) = try await URLSession.shared.upload(for: request, from: pdf)
  // A 403 or a 500 doesn't throw by itself.
  guard let http = response as? HTTPURLResponse,
    http.statusCode == 200 || http.statusCode == 204,
    let next = http.value(forHTTPHeaderField: "ETag")
  else { throw URLError(.badServerResponse) }
  return next
}
