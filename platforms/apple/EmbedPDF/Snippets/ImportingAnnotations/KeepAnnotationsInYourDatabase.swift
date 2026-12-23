// Load a stored snapshot after an open, and store a new one when the annotations change.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// Runs until the document closes or the task is cancelled. Open the document with `sync: .client`.
func keepAnnotations(
  of document: DocumentInfo, in viewer: PDFViewer,
  stored: [String], store: @Sendable ([String]) async throws -> Void
) async throws {
  let sync = viewer.clientSync(for: document)
  // Applied changes aren't undo steps, so the user's first undo doesn't take them away.
  for part in stored { _ = try await sync.apply(DocumentSync.parseSnapshot(part)) }

  // A snapshot past the size limits comes in several parts. Store them together, in order.
  func storeSnapshot() async throws {
    try await store(DocumentSync.splitSnapshot(sync.snapshot()).map(DocumentSync.stringifySnapshot))
  }
  let events = try await viewer.annotations(for: document).events
  // Covers an edit made before the subscription.
  try await storeSnapshot()
  for await event in events {
    switch event {
    case .created, .updated, .deleted, .resynced: try await storeSnapshot()
    default: break
    }
  }
}

// snippet.hide
actor Database {
  var parts: [String] = []
  func write(_ new: [String]) { parts = new }
}
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().history())
try await viewer.start()
// A file with two notes of its own.
let blank = try await viewer.open(data)
let page = try await viewer.pages(of: blank)[0].page
for text in ["first", "second"] {
  _ = try await viewer.annotations(for: blank).create(
    NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20), contents: .value(text)), on: page)
}
let file = try await viewer.save(blank)
let database = Database()

/// Opens the file with what's stored, lets `edit` run, and closes it again.
func session(_ edit: (AnnotationCapability) async throws -> Void) async throws {
  let document = try await viewer.open(file, sync: .client)
  let annotations = try await viewer.annotations(for: document)
  let stored = await database.parts
  let work = Task {
    try await keepAnnotations(of: document, in: viewer, stored: stored) { await database.write($0) }
  }
  try await Task.sleep(for: .milliseconds(300))
  try await annotations.refresh()
  print(try await annotations.list().map { $0.contents ?? "" })
  print("can undo:", try await viewer.history(for: document).canUndo())
  try await edit(annotations)
  try await Task.sleep(for: .milliseconds(300))
  try await viewer.close(document)
  try await work.value
}
try await session { annotations in
  let notes = try await annotations.list().map(\.annotationRef)
  try await annotations.update(notes[0], NoteAnnotationPatch(contents: .value("changed")))
  _ = try await annotations.threads.reply(to: notes[0], "a reply")
  try await annotations.delete(notes[1])
}
try await session { _ in }
try await viewer.destroy()
