// Observe attachments, history and bookmarks for one document.

import EmbedPDF
import EmbedPDFModels

// snippet.attachments
@MainActor
func observeAttachments(_ viewer: PDFViewer, document: DocumentInfo) async throws {
  let attachments = try await viewer.attachments(for: document)
  let model = AttachmentModel(viewer: viewer, attachments: attachments)
  await model.task()
}
// snippet.end

// snippet.history
@MainActor
func observeHistory(_ viewer: PDFViewer, document: DocumentInfo) async throws {
  let history = try await viewer.history(for: document)
  let model = HistoryModel(viewer: viewer, history: history)
  await model.task()
}
// snippet.end

// snippet.outline
@MainActor
func observeOutline(_ viewer: PDFViewer, document: DocumentInfo) async throws {
  let outline = try await viewer.outline(for: document)
  let model = OutlineModel(viewer: viewer, outline: outline)
  await model.task()
}
// snippet.end
