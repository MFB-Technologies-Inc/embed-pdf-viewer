// Open a server-order document with your own checkpoint storage.

import EmbedPDF
import Foundation

/// Keep the returned viewer and document together. Destroy the viewer
/// after closing its documents and awaiting their storage listeners.
func openWithStorage(
  _ data: Data, as identity: SyncIdentity, scope: [String], storage: any SyncStorage
) async throws -> (PDFViewer, DocumentInfo) {
  let viewer = try PDFViewer(
    ViewerConfigBuilder().interaction().annotation().identity(identity).scope(scope))
  do {
    try await viewer.start()
    let document = try await viewer.open(data, sync: .server, syncStorage: storage)
    try Task.checkCancellation()
    return (viewer, document)
  } catch {
    let openingError = error
    do { try await viewer.destroy() }
    catch { print("Viewer cleanup failed:", error) }
    throw openingError
  }
}
