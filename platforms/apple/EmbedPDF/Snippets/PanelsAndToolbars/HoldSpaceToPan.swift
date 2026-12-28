// Hold Space to pan, and go back to the tool that was active when it lifts.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SpaceToPanScreen: View {
  let url: URL
  @State private var model = PDFReaderModel(features: [.selection, .tools, .links])
  @FocusState private var focused: Bool

  var body: some View {
    PDFReaderView(model: model)
      .focusable()
      .focused($focused)
      .onKeyPress(.space, phases: .all) { press in
        guard let session else { return .ignored }
        // Holding the key repeats it. A repeat nobody takes beeps on the Mac.
        guard press.phase != .repeat else { return .handled }
        let released = press.phase == .up
        Task {
          let tools = try? await session.viewer.toolSwitcher(for: session.document)
          if released { try? await tools?.popTool() } else { try? await tools?.pushTool(.pan) }
        }
        return .handled
      }
      .task { await model.open(url) }
      .onChange(of: session?.document.id) { focused = session != nil }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
