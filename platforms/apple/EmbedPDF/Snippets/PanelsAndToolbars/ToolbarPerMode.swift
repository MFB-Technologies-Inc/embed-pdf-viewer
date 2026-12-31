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
      case .read: [.pointer, .pan]
      case .annotate: [.pointer, .pan, .highlight, .ink, .freeText, .note]
      case .fields: [.pointer, .formEdit, .formText, .formCheckbox, .formSignature]
      }
    }
  }

  let url: URL
  @State private var model = PDFReaderModel(features: [.all, .forms])
  @State private var mode = Mode.read
  @State private var requested: Mode?
  @State private var failed = false

  var body: some View {
    VStack(spacing: 0) {
      Picker("Mode", selection: Binding(get: { mode }, set: { requested = $0 })) {
        ForEach(Mode.allCases, id: \.self) { Text($0.rawValue) }
      }
      .pickerStyle(.segmented)
      .disabled(session == nil || requested != nil)
      if let session, let tools = session.tools {
        ToolPicker(model: tools, tools: mode.tools) { Label($0.rawValue, systemImage: symbol($0)) }
          .disabled(requested != nil)
          .task(id: requested) {
            guard let requested else { return }
            defer { self.requested = nil }
            let target: ToolID = requested == .fields ? .formEdit : .pointer
            guard tools.usable.contains(target), !Task.isCancelled else { failed = true; return }
            await tools.activate(target)
            guard !Task.isCancelled else { return }
            failed = tools.error != nil || tools.activeToolID != target
            if !failed { mode = requested }
          }
          .id(session.document.id)
        if failed { Text("Check the active tool before changing modes.") }
      }
      PDFReaderView(model: model)
    }
    .onChange(of: session?.document.id) { mode = .read; requested = nil; failed = false }
    .task { await model.open(url) }
  }

  private func symbol(_ tool: ToolID) -> String {
    switch tool {
    case .pointer, .formEdit: "cursorarrow"
    case .pan: "hand.raised"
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
