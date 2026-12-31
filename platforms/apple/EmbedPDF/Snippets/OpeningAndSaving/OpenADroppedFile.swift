// Open a PDF that's dropped on the reader.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct DropScreen: View {
  let model: PDFReaderModel

  var body: some View {
    PDFReaderView(model: model)
      .dropDestination(for: URL.self) { urls, _ in
        guard canOpen,
          let url = urls.first(where: {
            $0.isFileURL && $0.pathExtension.lowercased() == "pdf"
          })
        else { return false }
        Task { await open(url) }
        return true
      }
  }

  private var canOpen: Bool {
    switch model.phase {
    case .idle, .failed: true
    default: false
    }
  }

  private func open(_ url: URL) async {
    guard canOpen, url.isFileURL, !Task.isCancelled else { return }
    let hasAccess = url.startAccessingSecurityScopedResource()
    defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
    await model.open(url, name: url.lastPathComponent)
  }
}
