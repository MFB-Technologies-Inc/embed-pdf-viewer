// Let people change their own annotations and only read everyone else's.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
func makeReviewer(userID: String, name: String) throws -> PDFViewer {
  try PDFViewer(
    ViewerConfigBuilder()
      .scope(["doc.open", "doc.render", "doc.download", "annotations:*:self"])
      .identity(SyncIdentity(userId: userID, displayName: name))
      .interaction().annotation())
}

let alex = try makeReviewer(userID: "alex", name: "Alex")
try await alex.start()
let draft = try await alex.open(data)
if let page = try await alex.page(at: 0, in: draft) {
  let note = NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20), contents: "Check this figure")
  _ = try await alex.annotations(for: draft).create(note, on: page.page)
}
let saved = try await alex.save(draft)
try await alex.destroy()

let sam = try makeReviewer(userID: "sam", name: "Sam")
try await sam.start()
let review = try await sam.open(saved)
let annotations = try await sam.annotations(for: review)
try await annotations.refresh()
for annotation in try await annotations.list() {
  print("\(annotation.author ?? "someone"): Sam can delete it: \(annotation.canDelete)")
}
try await sam.destroy()
