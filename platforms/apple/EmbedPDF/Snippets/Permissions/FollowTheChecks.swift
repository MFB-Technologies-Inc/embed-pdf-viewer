// Show the drawing tools and the Delete button only while the person may use them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AnnotationButtons: View {
  let session: PDFReaderModel.Session
  @State private var canCreate = false
  @State private var selected: [AnnotationInfo] = []
  @State private var canDelete = false
  @State private var failure: String?

  var body: some View {
    HStack {
      if canCreate {
        Button("Square", systemImage: "square") { activate(.square) }
        Button("Draw", systemImage: "scribble") { activate(.ink) }
      }
      Button("Delete", systemImage: "trash", role: .destructive) { deleteSelected() }
        .disabled(!canDelete)
      if let failure { Text(failure) }
    }
    .task(id: session.document.id) { await follow() }
  }

  /// Asks again after each change: another selection, a lock, a new signature.
  private func follow() async {
    guard let annotations = try? await session.viewer.annotations(for: session.document) else { return }
    // Subscribe before the first read, so no change falls between the two.
    let revisions = session.viewer.observeStateRevisions()
    await read(annotations)
    for await _ in revisions { await read(annotations) }
  }

  private func read(_ annotations: AnnotationCapability) async {
    canCreate = (try? await annotations.canCreate()) ?? false
    selected = (try? await annotations.selected()) ?? []
    var allowed = !selected.isEmpty
    for annotation in selected where allowed {
      allowed = (try? await annotations.canDelete(annotation.annotationRef)) ?? false
    }
    canDelete = allowed
  }

  private func activate(_ tool: ToolID) {
    Task {
      do {
        try await session.viewer.interaction(for: session.document).activateTool(tool)
      } catch {
        failure = "The tool can't be used."
      }
    }
  }

  private func deleteSelected() {
    Task {
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        for annotation in selected { try await annotations.delete(annotation.annotationRef) }
      } catch {
        // The answer can be out of date by the time of the tap.
        failure = "This annotation can't be deleted."
      }
    }
  }
}
