// Add a note, answer it, settle it, and read the thread back.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder()
    .interaction()
    .annotation()
    .identity(SyncIdentity(userId: "user-17", displayName: "Alex")))
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

let note = try await annotations.create(
  NoteAnnotationDraft(
    rect: Rect(x: 72, y: 72, width: 20, height: 20), icon: .comment,
    contents: "Is this total right?"),
  on: page)

let threads = annotations.threads
let reply = try await threads.reply(to: note, "Checked, looks right.")
try await threads.setText("Checked against the invoice, looks right.", of: reply)
try await threads.setStatus(.accepted, of: note)
try await threads.setMarked(true, note)

if let thread = try await threads.thread(note) {
  let discussion = [thread.root.contents] + thread.replies.map(\.contents)
  let verdict = thread.status
  print("Comments:", discussion.count, "has verdict:", verdict != nil && verdict != "none")
}

try await viewer.destroy()
