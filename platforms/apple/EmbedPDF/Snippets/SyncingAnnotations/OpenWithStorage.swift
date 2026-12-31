// Open a server-order document with your own checkpoint storage.

import EmbedPDF
import Foundation

/// On success, keep the viewer until you finish with the document.
/// If the document is locked, unlock it before starting the sender.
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
