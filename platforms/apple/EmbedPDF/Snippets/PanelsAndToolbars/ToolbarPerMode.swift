// Swap the tools on offer by mode, and return to the default tool on a switch.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ModesReaderScreen: View {
  enum Mode: String, CaseIterable {
    case read = "Read"
    case annotate = "Annotate"
    case fields = "Fields"

    var tools: [ToolID] {
      switch self {
      case .read: [.pointer, .pan, .zoom]
      case .annotate: [.pointer, .pan, .highlight, .ink, .freeText, .note]
      case .fields: [.pointer, .formEdit, .formText, .formCheckbox, .formSignature]
      }
    }
  }

  let url: URL
  @State private var model = PDFReaderModel(features: [.all, .forms])
  @State private var mode = Mode.read

  var body: some View {
    VStack(spacing: 0) {
      Picker("Mode", selection: $mode) {
        ForEach(Mode.allCases, id: \.self) { Text($0.rawValue) }
      }
      .pickerStyle(.segmented)
      if let tools = session?.tools {
        ToolPicker(model: tools, tools: mode.tools) { Label($0.rawValue, systemImage: symbol($0)) }
          .task(id: mode) {
            // Design mode has a resting tool of its own.
            if mode == .fields { await tools.activate(.formEdit) } else { await tools.activateDefault() }
          }
      }
      PDFReaderView(model: model)
    }
    .task { await model.open(url) }
  }

  private func symbol(_ tool: ToolID) -> String {
    switch tool {
    case .pointer, .formEdit: "cursorarrow"
    case .pan: "hand.raised"
    case .zoom: "plus.magnifyingglass"
    case .highlight: "highlighter"
    case .ink: "scribble"
    case .freeText, .formText: "textbox"
    case .note: "note.text"
    case .formCheckbox: "checkmark.square"
    default: "signature"
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
