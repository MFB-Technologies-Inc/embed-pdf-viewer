import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct SignatureGuard: View {
  let session: PDFReaderModel.Session
  let current: [SignatureVerdict]?
  let canUndo: Bool

  var body: some View {
    WarningBanner(session: session, current: current, canUndo: canUndo)
      .id(session.document.id).id(ObjectIdentifier(session.viewer))
  }
}

private struct WarningBanner: View {
  let session: PDFReaderModel.Session
  let current: [SignatureVerdict]?
  let canUndo: Bool
  @State private var announce = false
  @State private var undoing = false
  @State private var message = ""

  var body: some View {
    VStack {
      if let current {
        let names = current.filter(\.invalidationPredicted).map(\.signature.fieldName)
        if !names.isEmpty {
          Text("Saving would break signatures in \(names.formatted()).")
          Button("Undo last edit") { if !undoing && canUndo { undoing = true } }
            .disabled(undoing || !canUndo)
        }
      } else { Text("Signature risk unknown. Check before saving.") }
      Text(message)
    }
    .alert("An edit put a signature at risk", isPresented: $announce) {
      Button("Review changes", role: .cancel) {}
    }
    .task {
      do {
        let signatures = try await session.viewer.signatures(for: session.document)
        for await event in signatures.events {
          guard !Task.isCancelled else { return }
          if case .invalidationPredicted = event { announce = true }
        }
      } catch { message = "Can't receive warnings. \(error)" }
    }
    .task(id: undoing) { [undoing] in
      guard undoing else { return }
      defer { self.undoing = false }
      do {
        let history = try await session.viewer.history(for: session.document)
        guard try await history.canUndo() else { message = "Nothing to undo."; return }
        try Task.checkCancellation()
        try await history.undo()
        message = "Check the latest verdicts before saving."
      } catch { message = "Check the last edit. \(error)" }
    }
    .onDisappear { undoing = false; announce = false }
  }
}
