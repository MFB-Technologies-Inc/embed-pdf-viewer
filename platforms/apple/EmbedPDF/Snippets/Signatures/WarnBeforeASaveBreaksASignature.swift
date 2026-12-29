// Warn when an unsaved edit would break a signature, offer undo, and keep a banner up while it would.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SignatureGuard: ViewModifier {
  let session: PDFReaderModel.Session?
  /// Opens the saved file again, without the unsaved changes.
  let reopen: () async -> Void
  /// The signatures the last edit put at risk, for the alert.
  @State private var newlyAtRisk: [String] = []
  /// Every signature a save would break now, for the banner.
  @State private var atRisk: [String] = []
  @State private var hasUndone = false

  func body(content: Content) -> some View {
    content
      .safeAreaInset(edge: .top) {
        if !atRisk.isEmpty {
          HStack {
            Text("Saving now breaks: \(atRisk.formatted())")
            Button("Undo") { Task { await undo() } }
            // Undo wasn't enough: only the saved file is sure to be whole.
            if hasUndone { Button("Open the saved file") { Task { await reopen() } } }
          }
          .padding(8)
          .background(.yellow.opacity(0.3))
        }
      }
      .alert(
        "This change breaks a signature",
        isPresented: Binding(get: { !newlyAtRisk.isEmpty }, set: { if !$0 { newlyAtRisk = [] } })
      ) {
        Button("Undo") { Task { await undo() } }
        Button("Keep the change", role: .cancel) {}
      } message: {
        Text("Once saved, these signatures are no longer valid: \(newlyAtRisk.formatted())")
      }
      .task(id: session?.document.id) { await follow() }
  }

  private func follow() async {
    (newlyAtRisk, atRisk, hasUndone) = ([], [], false)
    guard let session, let signatures = try? await session.viewer.signatures(for: session.document)
    else { return }
    let events = signatures.events
    // An edit may have come before this view did.
    show((try? await signatures.verdicts()) ?? [])
    for await event in events {
      switch event {
      case let .invalidationPredicted(field, detail):
        // One event for each signature. `detail` names objects in the file, so it's for a log.
        print("a save would break a signature: \(detail)")
        let infos = (try? await signatures.signatures()) ?? []
        if let name = infos.first(where: { $0.field == field })?.fieldName { newlyAtRisk.append(name) }
      case let .validated(verdicts, _):
        show(verdicts)
      default: break
      }
    }
  }

  private func show(_ verdicts: [SignatureVerdict]) {
    atRisk = verdicts.filter(\.invalidationPredicted).map(\.signature.fieldName)
    if atRisk.isEmpty { hasUndone = false }
  }

  private func undo() async {
    guard let session else { return }
    hasUndone = true
    // The check that follows sends `.validated`, which clears the banner if this was enough.
    try? await session.viewer.history(for: session.document).undo()
  }
}
