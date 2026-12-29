// Send what the download command saves to a server, and show a failure yourself.

import EmbedPDF
import Foundation

final class UploadingPlatform: StandardCommandsPlatform {
  let address: URL
  /// Called with what to tell the user.
  let report: @MainActor @Sendable (String) -> Void

  init(address: URL, report: @escaping @MainActor @Sendable (String) -> Void) {
    self.address = address
    self.report = report
  }

  func saveFile(bytes: Data, fileName: String, contentType: String) {
    // A snapshot arrives here too, as `image/png`.
    guard contentType == "application/pdf" else { return }
    var request = URLRequest(url: address)
    request.httpMethod = "PUT"
    request.setValue(contentType, forHTTPHeaderField: "Content-Type")
    Task { [request, report] in
      do {
        let (_, response) = try await URLSession.shared.upload(for: request, from: bytes)
        guard let status = (response as? HTTPURLResponse)?.statusCode, (200..<300).contains(status) else {
          throw URLError(.badServerResponse)
        }
      } catch {
        await report("\(fileName) wasn't saved: \(error.localizedDescription)")
      }
    }
  }

  // Your clipboard code goes in these two, as in the standard commands sample.
  func copyText(text: String, completion: StandardCommandCompletion) { completion.fail(detail: "No clipboard") }
  func copyImage(png: Data, completion: StandardCommandCompletion) { completion.fail(detail: "No clipboard") }
}
