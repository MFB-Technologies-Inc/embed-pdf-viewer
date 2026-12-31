// Put a tool picker above the reader, over the tool model the reader already made.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AnnotatingReaderScreen: View {
  let url: URL

  var body: some View {
    AnnotatingReaderScreenContent(url: url).id(url)
  }
}

private struct AnnotatingReaderScreenContent: View {
  let url: URL
  @State private var model = PDFReaderModel()

  var body: some View {
    VStack(spacing: 0) {
      // `.tools` is one of the default features, so a ready session has a `ToolModel`.
      if case let .ready(session) = model.phase, let tools = session.tools {
        ToolPicker(model: tools, tools: [.pointer, .pan, .ink, .highlight, .freeText], label: label)
          .padding(8)
      }
      PDFReaderView(model: model)
    }
    .task { await model.open(url) }
  }

  func label(for tool: ToolID) -> Label<Text, Image> {
    switch tool {
    case .pointer: Label("Select", systemImage: "cursorarrow")
    case .pan: Label("Pan", systemImage: "hand.raised")
    case .ink: Label("Draw", systemImage: "pencil.tip")
    case .highlight: Label("Highlight", systemImage: "highlighter")
    case .freeText: Label("Text", systemImage: "character.textbox")
    default: Label(tool.rawValue, systemImage: "questionmark")
    }
  }
}
