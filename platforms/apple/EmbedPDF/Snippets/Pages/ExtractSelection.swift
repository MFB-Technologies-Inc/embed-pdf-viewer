// Save the selected pages together in document order.

import EmbedPDF
import Foundation

func exportSelection(in document: DocumentInfo, of viewer: PDFViewer, to url: URL) async throws {
  let editor = try await viewer.pageEdit(for: document)
  guard try await editor.canExtract() else { throw ExportError.denied }
  let selected = Set(try await editor.selectedPages())
  guard !selected.isEmpty else { throw ExportError.emptySelection }
  let ordered = try await viewer.pages(of: document).map(\.page).filter(selected.contains)
  guard ordered.count == selected.count else { throw ExportError.pageMissing }
  let data = try await editor.extract(ordered)
  try Task.checkCancellation()
  try data.write(to: url, options: .withoutOverwriting)
}

enum ExportError: Error { case denied, emptySelection, pageMissing }
