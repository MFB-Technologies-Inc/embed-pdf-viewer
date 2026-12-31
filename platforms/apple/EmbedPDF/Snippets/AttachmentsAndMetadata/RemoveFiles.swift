// Remove only files the reader has confirmed.

import EmbedPDF

func removeFiles(_ confirmed: [AttachedFile], from attachments: AttachmentCapability) async throws {
  try await attachments.select(confirmed)
  let selected = try await attachments.selectedFiles()
  guard selected == confirmed else { throw RemovalError.changed }
  for file in selected {
    guard try await attachments.file(file.id) == file else { throw RemovalError.changed }
    guard try await attachments.canRemove(file) else { throw RemovalError.denied }
    try Task.checkCancellation()
    try await attachments.remove(file)
  }
}

enum RemovalError: Error { case changed, denied }
