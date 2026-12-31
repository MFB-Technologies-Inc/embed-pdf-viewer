// Undo and redo the reader's edits from its toolbar.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct UndoableReaderScreen: View {
  let url: URL
  // snippet.setup
  @State private var model = PDFReaderModel { $0.history() }
  @State private var history: HistoryModel?
  @State private var failure: String?

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
  // snippet.end

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        // snippet.controls
        .toolbar {
          if let history {
            ToolbarItem { HistoryControls(model: history) }
          }
        }
        .safeAreaInset(edge: .bottom) { if let failure { Text(failure) } }
        // snippet.end
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
    // snippet.observe
    .task(id: session.map { ObjectIdentifier($0.reader) }) {
      history = nil
      failure = nil
      guard let session else { return }
      do throws(PDFError) {
        let capability = try await session.viewer.history(for: session.document)
        guard !Task.isCancelled, self.session?.reader === session.reader else { return }
        history = HistoryModel(viewer: session.viewer, history: capability)
      } catch {
        if !Task.isCancelled { failure = error.detail }
      }
    }
    // snippet.end
  }
}
