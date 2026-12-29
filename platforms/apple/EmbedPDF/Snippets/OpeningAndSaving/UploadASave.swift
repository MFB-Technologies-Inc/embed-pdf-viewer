// Send a saved PDF to your server, and throw when the server doesn't take it.

import Foundation

func upload(_ pdf: Data, to address: URL) async throws {
  var request = URLRequest(url: address, timeoutInterval: 30)
  request.httpMethod = "PUT"
  request.setValue("application/pdf", forHTTPHeaderField: "Content-Type")
  let (_, response) = try await URLSession.shared.upload(for: request, from: pdf)
  // A 403 or a 500 doesn't throw by itself.
  guard let status = (response as? HTTPURLResponse)?.statusCode, (200..<300).contains(status) else {
    throw URLError(.badServerResponse)
  }
}
