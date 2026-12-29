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
  /// An undo from here waits for its check.
  @State private var isUndoing = false
  /// A check after an undo still found a risk.
  @State private var offersReopen = false
  @State private var asksToReopen = false

  func body(content: Content) -> some View {
    content
      .safeAreaInset(edge: .top) {
        if !atRisk.isEmpty {
          HStack {
            Text("Saving now breaks: \(atRisk.formatted())")
            Button("Undo") { Task { await undo() } }
            // The last change wasn't the one, or undoing it isn't enough.
            if offersReopen { Button("Open the saved file") { asksToReopen = true } }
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
      .confirmationDialog("Open the saved file?", isPresented: $asksToReopen) {
        Button("Drop every unsaved change", role: .destructive) { Task { await reopen() } }
      }
      .task(id: session?.document.id) { await follow() }
  }

  private func follow() async {
    (newlyAtRisk, atRisk, isUndoing, offersReopen, asksToReopen) = ([], [], false, false, false)
    guard let session, let signatures = try? await session.viewer.signatures(for: session.document)
    else { return }
    let events = signatures.events
    // An edit may have come before this view did.
    show((try? await signatures.verdicts()) ?? [])
    var fields: [FormFieldRef] = []
    for await event in events {
      switch event {
      case let .invalidationPredicted(field, detail):
        // One event for each signature. `detail` names objects in the file, so it's for a log.
        print("a save would break a signature: \(detail)")
        fields.append(field)
      case let .validated(verdicts, _):
        show(verdicts)
        // The events of one check come before its verdicts, so the alert names them all.
        let new = verdicts.filter { fields.contains($0.signature.field) }.map(\.signature.fieldName)
        if !new.isEmpty { newlyAtRisk = new }
        fields = []
      default: break
      }
    }
  }

  private func show(_ verdicts: [SignatureVerdict]) {
    atRisk = verdicts.filter(\.invalidationPredicted).map(\.signature.fieldName)
    offersReopen = !atRisk.isEmpty && (offersReopen || isUndoing)
    isUndoing = false
  }

  private func undo() async {
    guard let session else { return }
    isUndoing = true
    do {
      let history = try await session.viewer.history(for: session.document)
      // Nothing left to undo sends no check.
      guard try await history.canUndo() else {
        (isUndoing, offersReopen) = (false, true)
        return
      }
      try await history.undo()
    } catch { (isUndoing, offersReopen) = (false, true) }
  }
}
