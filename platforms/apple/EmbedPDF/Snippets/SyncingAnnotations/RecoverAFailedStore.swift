// Give the user a chance to fix a failed store before the edit is refused.

import EmbedPDF
import Foundation

/// Call it before the user edits: only then does a failed edit wait for retry().
func watchStorage(
  of sync: ServerDocumentSync,
  // Ask the user to make room. Return to retry, even on dismissal.
  // Set a deadline within the decision window and respond to cancellation.
  freeSomeSpace: @escaping @Sendable () async -> Void,
  // Return after saving the separate PDF durably. Throw on failure,
  // timeout or cancellation.
  keepCopy: @escaping @Sendable (Data) async throws -> Void
) async throws -> Task<Void, any Error>? {
  // nil for a document opened without storage.
  guard let recovery = try await sync.recovery() else { return nil }
  let failures = try await recovery.failures()
  try Task.checkCancellation()
  return Task {
    for await _ in failures {
      await freeSomeSpace()
      try Task.checkCancellation()
      do {
        try await recovery.retry()
      } catch {
        let status = try await recovery.status()
        if status.canDownloadCopy { try await keepCopy(recovery.downloadCopy()) }
        throw error
      }
      let status = try await recovery.status()
      if status.state == .reopen {
        if status.canDownloadCopy { try await keepCopy(recovery.downloadCopy()) }
        throw ReopenRequired()
      }
    }
  }
}

struct ReopenRequired: Error {}
