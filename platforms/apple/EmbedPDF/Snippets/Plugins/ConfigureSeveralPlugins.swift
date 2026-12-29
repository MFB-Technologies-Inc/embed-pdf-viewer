// One reader with its features, layout, colors and a button of your own set up together.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ConfiguredReader: View {
  let url: URL
  @State private var model = PDFReaderModel(
    features: [.search, .selection, .tools],
    configure: {
      // Two pages side by side, as wide as the view.
      $0.stage(StageConfig(settings: StageSettingsPatch(spread: .odd, zoom: .mode(mode: .fitWidth)))).history()
    })

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          if case let .ready(session) = model.phase, let tools = session.tools {
            Button("Highlight", systemImage: "highlighter") { Task { await tools.buttonTapped(.highlight) } }
              .task { await tools.task() }
          }
        }
    }
    .task {
      await model.open(url)
      guard case let .ready(session) = model.phase else { return }
      try? await setColors(session)
    }
  }

  // The configuration has no place for these two, so they're set once there's a viewer.
  private func setColors(_ session: PDFReaderModel.Session) async throws {
    try await session.viewer.search(for: session.document).updateSettings(
      SearchSettingsPatch(highlight: SearchHighlightPatch(color: "#c4b5fd", activeColor: "#7c3aed")))
    try await session.viewer.annotations(for: session.document).tools
      .updateDefaults(HighlightAnnotationPatch(color: "#a7f3d0"), for: .highlight)
  }
}
