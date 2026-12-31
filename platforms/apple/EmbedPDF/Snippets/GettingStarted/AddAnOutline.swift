// Show the document's bookmarks in a sidebar beside the reader.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct OutlinedReaderScreen: View {
  let url: URL

  var body: some View {
    OutlinedReaderScreenContent(url: url).id(url)
  }
}

private struct OutlinedReaderScreenContent: View {
  let url: URL
  // No feature installs the outline plugin, so add it with `configure`.
  @State private var model = PDFReaderModel(configure: { $0.outline() })
  @State private var outline: OutlineModel?

  var body: some View {
    NavigationSplitView {
      if let outline, session != nil {
        OutlinePanel(model: outline)
      }
    } detail: {
      PDFReaderView(model: model)
    }
    .task { await model.open(url) }
    // Each document gets its own outline model, made once its session is ready.
    .task(id: session.map { ObjectIdentifier($0.reader) }) {
      outline = nil
      guard let session else { return }
      if let capability = try? await session.viewer.outline(for: session.document),
        !Task.isCancelled, self.session?.reader === session.reader
      {
        outline = OutlineModel(viewer: session.viewer, outline: capability)
      }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
