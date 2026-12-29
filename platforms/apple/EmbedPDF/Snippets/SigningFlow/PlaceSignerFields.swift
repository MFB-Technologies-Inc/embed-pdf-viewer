// The sender's screen: choose a signer, choose a field, and tap where it goes.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SenderScreen: View {
  let contract: URL
  let signers: [FormGroupInput]
  @State private var model = PDFReaderModel(features: [.forms, .tools])
  /// The document's signers, each with the color their fields show in.
  @State private var groups: [FormGroup] = []
  @State private var current: String?
  /// The signers this person may place fields for.
  @State private var allowed: Set<String> = []

  var body: some View {
    VStack {
      if let session {
        HStack {
          ForEach(groups, id: \.id) { group in
            Toggle(group.label ?? group.id, isOn: selection(of: group.id, in: session))
              .toggleStyle(.button)
              .disabled(!allowed.contains(group.id))
          }
        }
        if let tools = session.tools, current != nil {
          ToolPicker(model: tools, tools: [.signerSignature, .signerInitials, .signerDateSigned, .signerName]) { id in
            Label(Self.names[id] ?? id.rawValue, systemImage: "plus.square")
          }
        }
      }
      PDFReaderView(model: model)
    }
    .task { await model.open(contract) }
    .task(id: session?.document.id) { await follow() }
  }

  private static let names: [ToolID: String] = [
    .signerSignature: "Signature", .signerInitials: "Initials", .signerDateSigned: "Date",
    .signerName: "Name",
  ]

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  private func selection(of id: String, in session: PDFReaderModel.Session) -> Binding<Bool> {
    Binding(get: { current == id }) { _ in
      Task { try? await session.viewer.form(for: session.document).setDesignGroup(id) }
    }
  }

  private func follow() async {
    guard let session, let form = try? await session.viewer.form(for: session.document) else { return }
    let events = form.events
    try? await form.setGroups(signers)
    await load(from: form)
    current = try? await form.designGroup()
    for await event in events {
      switch event {
      case .groupsChanged: await load(from: form)
      case let .designGroupChanged(groupId, _): current = groupId
      default: break
      }
    }
  }

  private func load(from form: FormCapability) async {
    groups = (try? await form.groups()) ?? []
    allowed = []
    for group in groups where (try? await form.canSetGroup(group.id)) == true {
      allowed.insert(group.id)
    }
  }
}
