import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

@MainActor
struct SignerPalette: View {
  let session: PDFReaderModel.Session
  let groups: [FormGroup]
  let allowed: Set<String>
  @Binding var placing: Bool   // Disable the page during a change of signer.
  @State private var request: String?
  @State private var current: String?
  @State private var message = ""

  var body: some View {
    VStack {
      HStack {
        ForEach(groups, id: \.id) { group in
          Button(group.label ?? group.id) {
            placing = false
            current = nil
            request = group.id
          }
          .disabled(request != nil || !allowed.contains(group.id))
        }
      }
      if let current, let tools = session.tools {
        Text("Placing for \(current)")
        ToolPicker(model: tools, tools: [.signerSignature, .signerInitials, .signerDateSigned, .signerName]) { id in
          Label(id.rawValue, systemImage: "plus.square")
        }
      }
      Text(message)
    }
    .task(id: request) {
      guard let id = request else { return }
      defer { request = nil }
      do {
        let form = try await session.viewer.form(for: session.document)
        guard session.tools != nil, try await form.canDesign(), try await form.canSetGroup(id)
        else { message = "Can't place fields for this signer."; return }
        try Task.checkCancellation()
        try await form.setDesignGroup(id)
        guard try await form.designGroup() == id else { message = "Check the selected group."; return }
        try Task.checkCancellation()
        current = id
        placing = true
        message = ""
      } catch {
        message = "Check the active group before placing fields."
      }
    }
  }
}
