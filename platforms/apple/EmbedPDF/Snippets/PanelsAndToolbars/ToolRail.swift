// Put the tools in a column beside the pages.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ToolRailScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()

  var body: some View {
    HStack(spacing: 0) {
      if case let .ready(session) = model.phase, let tools = session.tools {
        ToolRail(tools: tools).id(ObjectIdentifier(session.reader))
      }
      PDFReaderView(model: model)
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}

struct ToolRail: View {
  let tools: ToolModel
  private let items: [(tool: ToolID, name: String, symbol: String)] = [
    (.pan, "Move", "hand.raised"), (.highlight, "Highlight", "highlighter"),
    (.ink, "Draw", "scribble"), (.note, "Note", "note.text"),
  ]

  var body: some View {
    VStack {
      ForEach(items, id: \.tool) { item in
        Button(item.name, systemImage: item.symbol) { Task { await tools.buttonTapped(item.tool) } }
          .labelStyle(.iconOnly)
          .help(item.name)
          .foregroundStyle(tools.isSelected(item.tool) ? AnyShapeStyle(.tint) : AnyShapeStyle(.primary))
          .accessibilityAddTraits(tools.isSelected(item.tool) ? .isSelected : [])
          .disabled(tools.isDisabled(item.tool))
      }
      if tools.error != nil { Text("Check the active tool.") }
      Spacer()
    }
    .padding()
    // `ToolPicker` runs this itself. Your own buttons need it, or they stay disabled.
    .task(id: ObjectIdentifier(tools)) { await tools.task() }
  }
}
