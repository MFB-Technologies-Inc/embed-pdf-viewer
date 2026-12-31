// Delete a confirmed bookmark and its descendants.

import EmbedPDF

func deleteBookmark(_ ref: OutlineItemRef, in outline: OutlineCapability) async throws {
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
