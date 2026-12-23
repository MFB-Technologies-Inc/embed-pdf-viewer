// Tint the reader, change its search and field colors, and put a color behind the pages.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ThemedReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel(features: [.all, .forms])

  var body: some View {
    PDFReaderView(model: model)
      .background(Color(white: 0.2))
      .tint(.purple)
      .task { await model.open(url) }
      .task(id: session?.document.id) {
        guard let session else { return }
        try? await recolor(session)
      }
  }

  // Settings belong to the viewer, so a change reaches every document in it at once.
  private func recolor(_ session: PDFReaderModel.Session) async throws {
    try await session.viewer.search(for: session.document).updateSettings(
      SearchSettingsPatch(highlight: SearchHighlightPatch(color: "#c4b5fd", activeColor: "#7c3aed")))
    try await session.viewer.form(for: session.document).updateSettings(
      FormSettingsPatch(fields: FormFieldSettingsPatch(tint: 0.3, tintColor: "#7c3aed", required: "#dc2626")))
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
