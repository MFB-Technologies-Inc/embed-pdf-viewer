// Let a user change their own annotations and only read everyone else's.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder()
    .interaction()
    .annotation()
    .identity(SyncIdentity(userId: "user-17", displayName: "Alex"))
    .scope([
      "doc.open", "doc.render", "doc.annotate.read",
      "annotations:create:self", "annotations:update:self", "annotations:delete:self",
    ]))
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

_ = try await annotations.create(
  NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20), contents: "Mine"), on: page)

guard try await annotations.canRead() else {
  throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
}
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations unavailable.")
}
for info in try await annotations.list() {
  print(info.author ?? "unknown", info.canUpdate ? "can change" : "read only")
}

try await viewer.destroy()
