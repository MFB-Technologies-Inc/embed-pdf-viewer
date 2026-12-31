// Undo and redo the reader's edits from its toolbar.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct UndoableReaderScreen: View {
  let url: URL

  var body: some View {
    UndoableReaderScreenContent(url: url).id(url)
  }
}

private struct UndoableReaderScreenContent: View {
  let url: URL
  // `.tools` makes the edits, but no feature installs the history plugin,
  // so add it with `configure`.
  @State private var model = PDFReaderModel(configure: { $0.history() })
  @State private var history: HistoryModel?

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          if let history, session != nil {
            // Command-Z and Shift-Command-Z come with the controls.
            ToolbarItem { HistoryControls(model: history) }
          }
        }
    }
    .task { await model.open(url) }
    // Each document gets its own history model, made once its session is ready.
    .task(id: session.map { ObjectIdentifier($0.reader) }) {
      history = nil
      guard let session else { return }
      if let capability = try? await session.viewer.history(for: session.document),
        !Task.isCancelled, self.session?.reader === session.reader
      {
        history = HistoryModel(viewer: session.viewer, history: capability)
      }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
