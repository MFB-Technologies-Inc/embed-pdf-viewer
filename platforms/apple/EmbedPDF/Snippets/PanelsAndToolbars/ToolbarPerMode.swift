// Swap the tools on offer by mode, and verify the switch before showing the new row.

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

  var body: some View {
    VStack(spacing: 0) {
      if case let .ready(session) = model.phase, let tools = session.tools {
        ModeBar(session: session, tools: tools)
          .id(ObjectIdentifier(session.reader))
      }
      PDFReaderView(model: model)
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(url)
    }
  }
}

@MainActor @Observable
private final class ModeSelection {
  typealias Mode = ModesReaderScreen.Mode
  private(set) var mode = Mode.read
  private(set) var switching = false
  private(set) var failed = false

  func choose(_ next: Mode, in session: PDFReaderModel.Session, tools: ToolModel) {
    guard !switching else { return }
    switching = true
    Task {
      defer { switching = false }
      do {
        let form = try await session.viewer.form(for: session.document)
        let target: ToolID = next == .fields ? .formEdit : .pointer
        if next == .fields {
          guard try await form.canDesign() else { failed = true; return }
        }
        guard tools.usable.contains(target), !tools.submitting else { failed = true; return }
        await tools.activate(target)
        let designing = try await form.isDesigning()
        guard tools.error == nil, tools.activeToolID == target, designing == (next == .fields)
        else { failed = true; return }
        failed = false
        mode = next
      } catch {
        failed = true
      }
    }
  }
}

private struct ModeBar: View {
  let session: PDFReaderModel.Session
  let tools: ToolModel
  @State private var selection = ModeSelection()

  var body: some View {
    VStack {
      Picker("Mode", selection: Binding(
        get: { selection.mode },
        set: { selection.choose($0, in: session, tools: tools) }
      )) {
        ForEach(ModesReaderScreen.Mode.allCases, id: \.self) { Text($0.rawValue) }
      }
      .pickerStyle(.segmented)
      ToolPicker(model: tools, tools: selection.mode.tools) {
        Label($0.rawValue, systemImage: symbol($0))
      }
      if selection.failed { Text("Check the active tool before changing modes.") }
    }
    .disabled(selection.switching || tools.submitting)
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
}
