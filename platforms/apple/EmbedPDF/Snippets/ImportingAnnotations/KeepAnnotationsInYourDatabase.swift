// Load a stored snapshot after an open, and store a new one when the annotations change.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// What people added to one document. Open the document with `sync: .client`, and close it with
/// `close()`, so an edit made just before is stored too. Form values and other edits aren't covered.
struct StoredAnnotations {
  let document: DocumentInfo
  let viewer: PDFViewer
  /// Replaces what's stored for this file.
  let store: @Sendable ([String]) async throws -> Void
  /// Replaces the file itself, and drops what's stored for the old one.
  let replaceFile: @Sendable (Data) async throws -> Void
  /// The file the stored parts belong to.
  private let file: SyncBase
  private let storing: Task<Void, Never>

  init(
    of document: DocumentInfo, in viewer: PDFViewer, stored: [String],
    store: @escaping @Sendable ([String]) async throws -> Void,
    replaceFile: @escaping @Sendable (Data) async throws -> Void
  ) async throws {
    let sync = viewer.clientSync(for: document)
    // Applied changes aren't undo steps, so the user's first undo doesn't take them away.
    for part in stored { _ = try await sync.apply(DocumentSync.parseSnapshot(part)) }
    let events = try await viewer.annotations(for: document).events
    self.document = document
    self.viewer = viewer
    self.store = store
    self.replaceFile = replaceFile
    file = try await sync.snapshot().base
    storing = Task { [file] in
      for await event in events {
        switch event {
        case .created, .updated, .deleted, .resynced:
          do {
            try await Self.save(document, of: viewer, file: file, store: store, replaceFile: replaceFile)
          } catch {
            // `close()` cancelled this one, and stores for itself.
            if Task.isCancelled { return }
            // Not lost while the document is open: `close()` stores everything again.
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
    try await Self.save(document, of: viewer, file: file, store: store, replaceFile: replaceFile)
    try await viewer.close(document)
  }

  private static func save(
    _ document: DocumentInfo, of viewer: PDFViewer, file: SyncBase,
    store: @Sendable ([String]) async throws -> Void,
    replaceFile: @Sendable (Data) async throws -> Void
  ) async throws {
    do {
      let snapshot = try await viewer.clientSync(for: document).snapshot()
      if snapshot.base == file {
        // A snapshot past the size limits comes in several parts. Store them together, in order.
        try await store(DocumentSync.splitSnapshot(snapshot).map(DocumentSync.stringifySnapshot))
        return
      }
      // Somebody signed, and a snapshot now belongs to the signed file.
    } catch PDFError.Code.needsNewBase {
      // Pages were edited or redactions applied, so there's no snapshot at all.
    }
    // This file still holds what a redaction removed. If you redact, store a clean copy instead.
    try await replaceFile(viewer.save(document))
  }
}

// snippet.hide
actor Database {
  var file: Data
  var parts: [String] = []
  init(file: Data) { self.file = file }
  func write(_ new: [String]) { parts = new }
  func replace(_ new: Data) { (file, parts) = (new, []) }
}
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().history().pageEdit())
try await viewer.start()
// A file with two notes of its own.
let blank = try await viewer.open(data)
let page = try await viewer.pages(of: blank)[0].page
for text in ["first", "second"] {
  _ = try await viewer.annotations(for: blank).create(
    NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 20, height: 20), contents: .value(text)), on: page)
}
let database = Database(file: try await viewer.save(blank))

/// Opens the file with what's stored, lets `edit` run, and closes it again.
func session(_ edit: (AnnotationCapability, DocumentInfo) async throws -> Void) async throws {
  let document = try await viewer.open(database.file, sync: .client)
  let annotations = try await viewer.annotations(for: document)
  let stored = try await StoredAnnotations(of: document, in: viewer, stored: await database.parts) {
    // A real database takes a moment.
    try? await Task.sleep(for: .milliseconds(50))
    await database.write($0)
  } replaceFile: { await database.replace($0) }
  try await annotations.refresh()
  print(try await annotations.list().map { $0.contents ?? "" })
  print("can undo:", try await viewer.history(for: document).canUndo())
  try await edit(annotations, document)
  try await stored.close()
}
try await session { annotations, _ in
  let notes = try await annotations.list().map(\.annotationRef)
  try await annotations.update(notes[0], NoteAnnotationPatch(contents: .value("changed")))
  _ = try await annotations.threads.reply(to: notes[0], "a reply")
  try await annotations.delete(notes[1])
}
try await session { annotations, document in
  let pages = try await viewer.pages(of: document).map(\.page)
  _ = try await viewer.pageEdit(for: document).rotate(pages, by: .clockwise)
  try await annotations.delete(try await annotations.list()[1].annotationRef)
}
try await session { _, _ in }
print("stored parts:", await database.parts.count)
try await viewer.destroy()
