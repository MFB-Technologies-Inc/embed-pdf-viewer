// Load a stored snapshot after an open, and store a new one when the annotations change.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// What people added to one document. Open the document with `sync: .client`, and close it with
/// `close()`, so an edit made just before is stored too.
struct StoredAnnotations {
  let document: DocumentInfo
  let viewer: PDFViewer
  /// Replaces what's stored for this file.
  let store: @Sendable ([String]) async throws -> Void
  private let storing: Task<Void, Never>

  init(
    of document: DocumentInfo, in viewer: PDFViewer, stored: [String],
    store: @escaping @Sendable ([String]) async throws -> Void
  ) async throws {
    let sync = viewer.clientSync(for: document)
    // Applied changes aren't undo steps, so the user's first undo doesn't take them away.
    for part in stored { _ = try await sync.apply(DocumentSync.parseSnapshot(part)) }
    let events = try await viewer.annotations(for: document).events
    self.document = document
    self.viewer = viewer
    self.store = store
    storing = Task {
      for await event in events {
        switch event {
        case .created, .updated, .deleted, .resynced:
          do {
            try await store(Self.parts(of: sync))
          } catch {
            // `close()` cancelled this one, and stores for itself.
            if Task.isCancelled { return }
            // Not lost: the next edit stores everything again, and so does `close()`.
            print("not stored yet:", error)
          }
        default: break
        }
      }
    }
  }

  /// Stores the last edits, then closes. When that fails the document stays open, so call it again.
  /// Don't let people edit while it runs.
  func close() async throws {
    // One store at a time, so an older snapshot can't land on top of this one.
    storing.cancel()
    await storing.value
    let sync = viewer.clientSync(for: document)
    try await store(Self.parts(of: sync))
    try await viewer.close(document)
  }

  /// A snapshot past the size limits comes in several parts. Store them together, in order.
  private static func parts(of sync: ClientDocumentSync) async throws -> [String] {
    try DocumentSync.splitSnapshot(await sync.snapshot()).map(DocumentSync.stringifySnapshot)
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
  let stored = try await StoredAnnotations(of: document, in: viewer, stored: await database.parts) {
    // A real database takes a moment.
    try? await Task.sleep(for: .milliseconds(50))
    await database.write($0)
  }
  try await annotations.refresh()
  print(try await annotations.list().map { $0.contents ?? "" })
  print("can undo:", try await viewer.history(for: document).canUndo())
  try await edit(annotations)
  try await stored.close()
}
try await session { annotations in
  let notes = try await annotations.list().map(\.annotationRef)
  try await annotations.update(notes[0], NoteAnnotationPatch(contents: .value("changed")))
  _ = try await annotations.threads.reply(to: notes[0], "a reply")
  try await annotations.delete(notes[1])
}
try await session { _ in }
try await viewer.destroy()
