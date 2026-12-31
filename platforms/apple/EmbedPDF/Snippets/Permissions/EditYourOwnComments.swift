// Allow edits to your own annotations and check a saved note as another user.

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
enum NoteCheck: Error { case unconfirmed }
guard let page = try await alex.page(at: 0, in: draft) else { throw NoteCheck.unconfirmed }
let notes = try await alex.annotations(for: draft)
try await notes.whenSynced()
guard try await notes.status() == .ready, try await notes.canCreate()
else { throw NoteCheck.unconfirmed }
let note = NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20),
  contents: "Check this figure")
let ref = try await notes.create(note, on: page.page)
try await notes.whenSynced()
guard try await notes.status() == .ready, try await notes.get(ref) != nil,
  try await !notes.isPending(ref) else { throw NoteCheck.unconfirmed }
let saved = try await alex.save(draft)
try await alex.destroy()

let sam = try makeReviewer(userID: "sam", name: "Sam")
try await sam.start()
let review = try await sam.open(saved)
let annotations = try await sam.annotations(for: review)
try await annotations.refresh()
guard try await annotations.status() == .ready, let savedNote = try await annotations.get(ref),
  savedNote.author == "Alex", !savedNote.canDelete else { throw NoteCheck.unconfirmed }
print("Sam can read Alex's note but can't delete it.")
try await sam.destroy()
