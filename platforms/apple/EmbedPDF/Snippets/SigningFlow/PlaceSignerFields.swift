import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class GroupChoice {
  var request: String?
}

@MainActor
struct PlacementScreen: View {
  let model: PDFReaderModel
  let choice: GroupChoice

  var body: some View {
    if case let .ready(session) = model.phase {
      SignerPalette(model: model, choice: choice, session: session)
        .id(session.document.id)
        .id(ObjectIdentifier(session.viewer))
    }
  }
}

@MainActor
private struct SignerPalette: View {
  let model: PDFReaderModel
  let choice: GroupChoice
  let session: PDFReaderModel.Session
  private let choices: [ToolID] = [.signerSignature, .signerInitials, .signerDateSigned, .signerName]
  @State private var groups: [FormGroup] = []
  private var request: String? { choice.request }
  @State private var selected: String?
  @State private var available: [ToolID] = []
  @State private var revision = 0
  @State private var message = ""

  var body: some View {
    VStack {
      PDFReaderView(model: model).disabled(selected == nil || request != nil || session.tools?.submitting == true)
      HStack {
        ForEach(groups, id: \.id) { group in
          Button(group.label ?? group.id) {
            guard request == nil, session.tools?.submitting != true else { return }
            selected = nil
            choice.request = group.id
            Task { await choose(group.id) }
          }
          .disabled(request != nil || session.tools?.submitting == true)
        }
      }
      if request == nil, let selected, let tools = session.tools {
        Text("Placing for \(selected)")
        ToolPicker(model: tools, tools: available) { id in
          Label(id.rawValue, systemImage: "plus.square")
        }
      }
      Text(message)
    }
    .task { await follow() }
    .onChange(of: session.tools?.usable) {
      if let tools = session.tools, !Set(available).isSubset(of: tools.usable) { selected = nil }
    }
  }

  private func choose(_ id: String) async {
    defer { choice.request = nil }
    do {
      let form = try await session.viewer.form(for: session.document)
      guard try await form.canDesign(), try await form.canSetGroup(id),
        case let .ready(now) = model.phase, now.reader === session.reader
      else { message = "Can't place fields for this signer."; return }
      try await form.setDesignGroup(id)
      try await reload(form, expecting: id)
    } catch {
      selected = nil
      message = "Check the active group before placing fields."
    }
  }

  private func follow() async {
    do {
      let form = try await session.viewer.form(for: session.document)
      let events = form.events
      try await reload(form, expecting: nil)
      // snippet.groups
      for await event in events {
        try Task.checkCancellation()
        switch event {
        case .groupsChanged, .designGroupChanged:
          let previous = request ?? selected
          selected = nil
          try await reload(form, expecting: previous)
        case .fieldCreated:
          selected = nil
        default: break
        }
      }
      // snippet.end
    } catch {
      guard !Task.isCancelled else { return }
      selected = nil
      groups = []
      message = "Reopen the palette to check the groups."
    }
  }

  private func reload(_ form: FormCapability, expecting id: String?) async throws {
    selected = nil
    revision += 1
    let token = revision
    let list = try await form.groups()
    guard let tools = session.tools else { return }
    await tools.refresh()
    let usable = choices.filter { tools.usable.contains($0) }
    try Task.checkCancellation()
    guard token == revision else { return }
    groups = list
    guard let id, list.contains(where: { $0.id == id }), !usable.isEmpty,
      try await form.canDesign(), try await form.canSetGroup(id), try await form.designGroup() == id,
      token == revision, !Task.isCancelled else { return }
    available = usable
    selected = id
    message = ""
  }
}
