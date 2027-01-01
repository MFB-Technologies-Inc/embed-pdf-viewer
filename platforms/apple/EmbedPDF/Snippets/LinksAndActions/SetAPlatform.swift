// Open addresses and show messages for every document of a viewer, with one object.

import EmbedPDF
import Foundation

@MainActor
final class AppPlatform: ViewerURIOpener, ViewerAlertPresenter {
  /// Your app's own dialogs. Each returns once the user has closed it.
  let askToOpen: (URL) async -> Void
  let show: (String) async -> Void

  init(askToOpen: @escaping (URL) async -> Void, show: @escaping (String) async -> Void) {
    self.askToOpen = askToOpen
    self.show = show
  }

  func openURI(_ address: String, documentID: String?) async throws {
    // Already one of http, https, mailto and tel, but the PDF wrote it. So ask.
    guard let url = URL(string: address) else { throw URLError(.badURL) }
    await askToOpen(url)
  }

  func alert(_ message: String, title: String?, documentID: String?) async throws {
    await show("The document says: \(message)")
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().link())
let platform = AppPlatform(
  askToOpen: { _ in print("Ask before opening the address.") },
  show: { _ in print("Show the document message.") })
try viewer.setPlatform(platform)
try await viewer.start()
// snippet.hide
let document = try await viewer.open(data)
let link = try await viewer.link(for: document)
for item in try await link.allLinks() { _ = try await link.activate(item) }
try await Task.sleep(for: .milliseconds(200))
try await viewer.destroy()
