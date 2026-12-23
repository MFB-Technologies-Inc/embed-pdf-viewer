// Show Done and Cancel while a polygon or another click-by-click shape is being drawn.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ShapeButtons: View {
  let session: PDFReaderModel.Session
  @State private var isDrawing = false

  var body: some View {
    HStack {
      if isDrawing {
        Button("Cancel") { run { try await $0.cancel() } }
        Button("Done") { run { _ = try await $0.finishCreationDraft() } }
      }
    }
    .task(id: session.document.id) { await follow() }
  }

  private func follow() async {
    guard let annotations = try? await session.viewer.annotations(for: session.document) else { return }
    for await event in annotations.events {
      guard case .draftChanged = event else { continue }
      isDrawing = (try? await annotations.drafts.hasCreationAwaitingClick()) ?? false
    }
  }

  private func run(_ action: @escaping (AnnotationDraftsCapability) async throws -> Void) {
    Task {
      do {
        try await action(session.viewer.annotations(for: session.document).drafts)
      } catch {
        print("The shape wasn't finished:", error)
      }
    }
  }
}
