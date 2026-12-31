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

  @State private var colorError = false

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          if let tools = session?.tools {
            HighlightButton(tools: tools).id(ObjectIdentifier(tools))
          }
        }
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
    .task(id: session.map { ObjectIdentifier($0.reader) }) {
      colorError = false
      guard let session else { return }
      do {
        try Task.checkCancellation()
        try await setColors(session)
      } catch {
        if !Task.isCancelled { colorError = true }
      }
    }
    .overlay(alignment: .bottom) {
      if colorError { Text("Some colors may still use the defaults.") }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  // The configuration has no place for these two, so they're set once there's a viewer.
  private func setColors(_ session: PDFReaderModel.Session) async throws {
    try await session.viewer.search(for: session.document).updateSettings(
      SearchSettingsPatch(highlight: SearchHighlightPatch(color: "#c4b5fd", activeColor: "#7c3aed")))
    try Task.checkCancellation()
    try await session.viewer.annotations(for: session.document).tools
      .updateDefaults(HighlightAnnotationPatch(color: "#a7f3d0"), for: .highlight)
  }
}

private struct HighlightButton: View {
  let tools: ToolModel

  var body: some View {
    Button("Highlight", systemImage: "highlighter") {
      Task { await tools.buttonTapped(.highlight) }
    }
    .disabled(tools.isDisabled(.highlight))
    .task { await tools.task() }
    if tools.error != nil { Text("Check the active tool.") }
  }
}
