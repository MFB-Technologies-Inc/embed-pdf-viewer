// Give the user a chance to fix a failed store before the edit is refused.

import EmbedPDF
import Foundation

/// Call it before the user edits: only then does a failed edit wait for retry().
func watchStorage(
  of sync: ServerDocumentSync, freeSomeSpace: () async -> Void, keepCopy: (Data) async -> Void
) async throws {
  // nil for a document opened without storage.
  guard let recovery = try await sync.recovery() else { return }
  for await _ in try await recovery.failures() {
    await freeSomeSpace()
    do {
      try await recovery.retry()
    } catch {
      print("not stored: \(error.code)")
    }
    // Also after a retry that worked: one that came too late stores the edit but doesn't resume it.
    let status = try await recovery.status()
    if status.state == .reopen {
      if status.canDownloadCopy { await keepCopy(try await recovery.downloadCopy()) }
      print("close the document and open it again")
    }
  }
}
