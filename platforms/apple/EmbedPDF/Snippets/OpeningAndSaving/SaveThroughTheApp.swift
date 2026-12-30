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
    // Only `.document` is the document itself. A snapshot or an attachment comes here too.
    if context.kind == .document, let id = context.documentId, let home = homes[id] {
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

func save(_ document: DocumentInfo, in viewer: PDFViewer) async -> String {
  do {
    switch try await viewer.saveDocument(document) {
    case .saved: return "Saved"
    case .cancelled: return "Not saved"
    }
  } catch {
    return "Not saved: \(error.detail)"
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
print(await save(document, in: viewer))
try await viewer.destroy()
