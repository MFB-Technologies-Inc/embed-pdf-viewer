// Let the viewer save through your app, so that it knows what's saved.

import EmbedPDF
import Foundation

actor DocumentFiles: ViewerFileSaver {
  /// Where each document lives, by its id in the viewer.
  private var homes: [String: URL] = [:]
  private let exports: URL

  init(exports: URL) { self.exports = exports }

  func remember(_ file: URL, for document: DocumentInfo) { homes[document.id] = file }

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    // Only `.document` is the document itself. A snapshot can come here too.
    if context.kind == .document {
      guard let id = context.documentId, let home = homes[id] else {
        throw PDFError(.notFound, detail: "Choose a save destination.")
      }
      try file.bytes.write(to: home, options: .atomic)
    } else {
      // The name comes from the document, so keep its last part only, and never write over a file.
      let name = URL(fileURLWithPath: file.name).lastPathComponent
      try file.bytes.write(to: exports.appending(path: name), options: .withoutOverwriting)
    }
    // `.cancelled` is for a user who closes your dialog.
    return .saved
  }
}

/// For edits without signing. After signing, store the full signed PDF as the new base first.
/// Use only for layer storage. This callback cannot tell which PDF save mode was requested.
actor LayerFile: ViewerFileSaver {
  private weak var viewer: PDFViewer?
  private let document: DocumentInfo
  private let destination: URL

  init(viewer: PDFViewer, document: DocumentInfo, destination: URL) {
    self.viewer = viewer
    self.document = document
    self.destination = destination
  }

  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome {
    guard context.kind == .document, context.documentId == document.id, let viewer else {
      throw PDFError(.unsupported, detail: "Expected this document")
    }
    try Task.checkCancellation()
    let layer = try await viewer.saveLayer(document)
    try layer.write(to: destination, options: .atomic)
    return .saved
  }
}

func save(_ document: DocumentInfo, in viewer: PDFViewer) async -> String {
  do {
    switch try await viewer.saveDocument(document) {
    case .saved: return "Saved"
    case .cancelled: return "Not saved"
    }
  } catch {
    return "Save failed"
  }
}
// snippet.hide

let source = URL(fileURLWithPath: "Sample.pdf")
let copy = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).pdf")
try FileManager.default.copyItem(at: source, to: copy)
let files = DocumentFiles(exports: FileManager.default.temporaryDirectory)
let viewer = try PDFViewer(ViewerConfigBuilder().metadata())
try viewer.setPlatform(files)
try await viewer.start()
let document = try await viewer.open(Data(contentsOf: copy))
await files.remember(copy, for: document)
_ = try await viewer.metadata(for: document).update(MetadataPatch(title: "Changed"))
let outcome = await save(document, in: viewer)
print(outcome)
try await viewer.destroy()
