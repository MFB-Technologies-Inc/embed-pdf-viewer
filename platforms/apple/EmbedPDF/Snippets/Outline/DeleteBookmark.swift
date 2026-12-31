// Delete a confirmed bookmark and its descendants.

import EmbedPDF

struct ConfirmedBookmark {
  let viewer: PDFViewer
  let document: DocumentInfo
  let ref: OutlineItemRef
}

func deleteBookmark(_ confirmed: ConfirmedBookmark) async throws {
  let outline = try await confirmed.viewer.outline(for: confirmed.document)
  let ref = confirmed.ref
  try await outline.ensureLoaded()
  guard try await outline.status() == .ready,
    try await !outline.isIncomplete(),
    try await outline.canEdit()
  else {
    throw BookmarkError.unavailable
  }
  try await outline.select([ref])
  let selected = try await outline.selectedItems()
  guard selected == [ref] else { throw BookmarkError.selectionChanged }
  try Task.checkCancellation()
  try await outline.delete(selected)
}

enum BookmarkError: Error { case unavailable, selectionChanged }
