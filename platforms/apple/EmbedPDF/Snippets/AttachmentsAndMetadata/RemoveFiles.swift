// Remove only document files the reader has confirmed.

import EmbedPDF

struct ConfirmedFiles {
  let viewer: PDFViewer
  let document: DocumentInfo
  let files: [AttachedFile]
}

func removeFiles(_ confirmation: ConfirmedFiles) async throws {
  let attachments = try await confirmation.viewer.attachments(for: confirmation.document)
  let confirmed = confirmation.files
  guard confirmed.allSatisfy({ file in
    if case .document = file.home { return true }
    return false
  }) else { throw RemovalError.pageAttachment }
  guard try await attachments.status() == .ready else { throw RemovalError.unavailable }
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

enum RemovalError: Error { case changed, denied, pageAttachment, unavailable }
