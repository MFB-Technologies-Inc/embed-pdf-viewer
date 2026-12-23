// Zoom buttons with the current level, and a button that shares the edited PDF.

import CoreTransferable
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

/// The document as a PDF, saved when the user picks where it goes, so it has every edit.
struct SharedPDF: Transferable {
  let viewer: PDFViewer
  let document: DocumentInfo
  let form: FormLayerModel?

  static var transferRepresentation: some TransferRepresentation {
    DataRepresentation(exportedContentType: .pdf) { pdf in
      // Text in an open form field isn't in the document yet.
      await pdf.form?.commitDrafts()
      return try await pdf.viewer.save(pdf.document)
    }
    .suggestedFileName("Shared.pdf")
  }
}

struct ToolbarReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()
  @State private var level = 1.0
  @State private var canShare = false

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          Button("Zoom out", systemImage: "minus.magnifyingglass") { zoom { try await $0.zoomOut() } }
          Text(level, format: .percent.precision(.fractionLength(0))).monospacedDigit()
          Button("Zoom in", systemImage: "plus.magnifyingglass") { zoom { try await $0.zoomIn() } }
          if let session {
            ShareLink(
              item: SharedPDF(
                viewer: session.viewer, document: session.document, form: session.form),
              preview: SharePreview("Shared.pdf")
            )
            .disabled(!canShare)
          }
        }
    }
    .task { await model.open(url) }
    .task(id: session?.document.id) {
      guard let session else { return }
      // Saving needs `doc.download`.
      canShare = (try? await session.viewer.canDownload(session.document)) ?? false
    }
    // The camera changes with every zoom, so read the level again when it does.
    .task(id: session?.reader.camera) {
      guard let session, let zoom = try? await session.viewer.pageZoom(for: session.document) else { return }
      level = (try? await zoom.zoomLevel()) ?? level
    }
  }

  private func zoom(_ step: @escaping @Sendable (PageZoom) async throws -> Void) {
    guard let session else { return }
    Task { try? await step(session.viewer.pageZoom(for: session.document)) }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
