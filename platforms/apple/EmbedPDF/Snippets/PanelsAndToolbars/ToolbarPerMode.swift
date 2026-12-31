// Swap the tools on offer by mode, and verify the switch before showing the new row.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ModesReaderScreen: View {
  enum Mode: String, CaseIterable {
    case read = "Read"
    case review = "Review"
    case fields = "Fields"

    var tools: [ToolID] {
      switch self {
      case .read: [.pointer, .pan]
      case .review: [.pointer, .pan, .highlight, .ink, .freeText, .note]
      case .fields: [.pointer, .formEdit, .formText, .formCheckbox, .formSignature]
      }
    }
  }

  typealias Installer = @MainActor (
    PDFReaderModel.Session, @escaping @MainActor @Sendable (ObjectIdentifier) async throws -> Void
  ) async throws -> Registration

  let url: URL
  let install: Installer
  @State private var model = PDFReaderModel(
    features: [.all, .forms], configure: { $0.commands() })

  var body: some View {
    VStack(spacing: 0) {
      if case let .ready(session) = model.phase, let tools = session.tools {
        ModeBar(model: model, session: session, tools: tools, install: install)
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

private struct ModeBar: View {
  typealias Mode = ModesReaderScreen.Mode
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  let tools: ToolModel
  let install: ModesReaderScreen.Installer
  @State private var mode = Mode.read
  @State private var switching: Task<Void, Error>?
  @State private var worker: Task<Void, Never>?
  @State private var ready = false
  @State private var failed = false

  private func publish(_ next: Mode) async throws {
    let state = [session.document.id: next == .review]
    try await session.viewer.commands().setAppState(JSONEncoder().encode(state))
  }

  private func choose(_ next: Mode, reader: ObjectIdentifier) async throws {
    guard ready, switching == nil, case let .ready(current) = model.phase,
      ObjectIdentifier(current.reader) == reader, current.reader === session.reader
    else { throw PDFError(.conflict, detail: "Reader unavailable or switching") }
    let task = Task { try await apply(next) }
    switching = task
    defer { switching = nil }
    try await task.value
  }

  private func apply(_ next: Mode) async throws {
    let form = try await session.viewer.form(for: session.document)
    let target: ToolID = next == .fields ? .formEdit : .pointer
    if next == .fields, try await !form.canDesign() {
      throw PDFError(.permissionDenied, detail: "Field design unavailable")
    }
    guard tools.usable.contains(target), !tools.submitting else {
      throw PDFError(.conflict, detail: "Tool unavailable")
    }
    await tools.activate(target)
    let designing = try await form.isDesigning()
    guard ready, case let .ready(live) = model.phase, live.reader === session.reader,
      tools.error == nil, tools.activeToolID == target, designing == (next == .fields)
    else { throw PDFError(.operationFailed, detail: "Check the active tool") }
    try await publish(next)
    mode = next
    failed = false
  }

  var body: some View {
    VStack {
      Picker("Mode", selection: Binding(
        get: { mode },
        set: { next in
          Task {
            do { try await choose(next, reader: ObjectIdentifier(session.reader)) }
            catch { failed = true }
          }
        }
      )) {
        ForEach(ModesReaderScreen.Mode.allCases, id: \.self) { Text($0.rawValue) }
      }
      .pickerStyle(.segmented)
      ToolPicker(model: tools, tools: mode.tools) {
        Label($0.rawValue, systemImage: symbol($0))
      }
      if failed { Text("Check the active tool before changing modes.") }
    }
    .disabled(!ready || switching != nil || tools.submitting)
    .onAppear {
      let previous = worker
      worker = Task {
        await previous?.value
        _ = await switching?.result  // The picker or command reports the outcome.
        await register()
      }
    }
    .onDisappear { worker?.cancel() }
  }

  private func register() async {
    do {
      try Task.checkCancellation()
      let events = try await session.viewer.interaction(for: session.document).events
      try await publish(mode)
      try Task.checkCancellation()
      let command = try await install(session) { reader in
        try await choose(.review, reader: reader)
      }
      defer { ready = false; command.unregister() }
      try Task.checkCancellation()
      ready = true
      for await _ in events { }
    } catch {
      if !Task.isCancelled { failed = true }
    }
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
