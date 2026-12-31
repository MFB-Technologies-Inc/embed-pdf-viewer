// The smallest reader of your own: one viewer, one document and the pages.

import EmbedPDF
import EmbedPDFUI
import Observation
import SwiftUI

@MainActor
@Observable
final class SmallReader {
  private(set) var pages: StageReaderModel?
  private(set) var failure: String?

  private var opening = false

  func open(_ url: URL) async {
    guard !opening, pages == nil, failure == nil else { return }
    opening = true
    await Task { await self.load(url) }.value
    opening = false
  }

  private func load(_ url: URL) async {
    do {
      let viewer = try PDFViewer(ViewerConfigBuilder().stage(StageConfig()).render(RenderConfig()))
      try await viewer.start()
      let document = try await viewer.open(try Data(contentsOf: url), name: url.lastPathComponent)
      guard document.status == .ready else {
        failure = "Open an unlocked PDF."
        return
      }
      let pages = StageReaderModel(
        stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
      self.pages = pages
    } catch {
      failure = (error as? PDFError)?.detail ?? error.localizedDescription
    }
  }
}

struct SmallReaderScreen: View {
  let url: URL
  @State private var reader = SmallReader()

  var body: some View {
    Group {
      if let pages = reader.pages {
        StageReaderView(model: pages)
      } else if let failure = reader.failure {
        Text(failure)
      } else {
        ProgressView()
      }
    }
    .task { await reader.open(url) }
  }
}
