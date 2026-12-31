// Tint the reader, change its search and field colors, and put a color behind the pages.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ThemedReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel(features: [.all, .forms])

  @State private var colorError = false

  var body: some View {
    PDFReaderView(model: model)
      .fontDesign(.serif)
      .background(.quaternary)
      .tint(.purple)
      .task {
        guard case .idle = model.phase else { return }
        await model.open(url)
      }
      .task(id: session.map { ObjectIdentifier($0.reader) }) {
        colorError = false
        guard let session else { return }
        do { try await recolor(session) }
        catch { if !Task.isCancelled { colorError = true } }
      }
      .overlay(alignment: .bottom) {
        if colorError { Text("Some colors may still use the defaults.") }
      }
  }

  // Settings belong to the viewer, so a change reaches every document in it at once.
  private func recolor(_ session: PDFReaderModel.Session) async throws {
    try await session.viewer.search(for: session.document).updateSettings(
      SearchSettingsPatch(highlight: SearchHighlightPatch(color: "#c4b5fd", activeColor: "#7c3aed")))
    try Task.checkCancellation()
    let form = try await session.viewer.form(for: session.document)
    try await form.updateSettings(
      FormSettingsPatch(fields: FormFieldSettingsPatch(tint: 0.3, tintColor: "#7c3aed", required: "#dc2626")))
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
