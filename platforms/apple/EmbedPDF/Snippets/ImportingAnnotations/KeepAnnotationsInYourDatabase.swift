// Load a stored snapshot after an open, and store a new one when the annotations change.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// The annotations no longer fit the file you have. Store a new file with `close(replacingFile:)`.
struct NeedsNewFile: Error {}
struct IncompleteRestore: Error {}

/// What people added to one document. Open the document with `sync: .client`, and close it with
/// one of the two `close` calls, so an edit made just before is stored too.
struct StoredAnnotations {
  let document: DocumentInfo
  let viewer: PDFViewer
  /// Track expected writes independently of this event loop. Skip a pending
  /// background save by throwing. At close, wait with edits paused. For a
  /// read-back, require isPending to be false and the value to match.
  /// Throw on refusal, mismatch, timeout or cancellation.
  let confirmEdits: @Sendable () async throws -> Void
  /// Commit all parts together or leave the previous snapshot intact.
  /// Throw NeedsNewFile if a test restore fails or drops records.
  /// For both writes, set a deadline, throw on failure or cancellation
  /// and settle or version late requests so they can't overwrite newer data.
  let store: @Sendable ([String]) async throws -> Void
  /// Return after committing the file and deleting the old snapshot atomically.
  let replaceFile: @Sendable (Data) async throws -> Void
  /// The file the stored parts belong to.
  private let file: SyncBase
  private let storing: Task<Void, Never>

  init(
    of document: DocumentInfo, in viewer: PDFViewer, stored: [String]?,
    confirmEdits: @escaping @Sendable () async throws -> Void,
    store: @escaping @Sendable ([String]) async throws -> Void,
    replaceFile: @escaping @Sendable (Data) async throws -> Void
  ) async throws {
    let sync = viewer.clientSync(for: document)
    // Applied changes aren't undo steps, so the user's first undo doesn't take them away. If this
    // throws, keep what's stored: it's still all there.
    // nil means the database confirmed that no snapshot exists.
    // The caller has checked the generation, count and order.
    if let stored {
      guard !stored.isEmpty else { throw IncompleteRestore() }
      for part in stored {
        try Task.checkCancellation()
        let result = try await sync.apply(DocumentSync.parseSnapshot(part))
        guard result.dropped.isEmpty else { throw IncompleteRestore() }
      }
    }
    try Task.checkCancellation()
    let events = try await viewer.annotations(for: document).events
    self.document = document
    self.viewer = viewer
    self.confirmEdits = confirmEdits
    self.store = store
    self.replaceFile = replaceFile
    file = try await sync.snapshot().base
    storing = Task { [file] in
      for await event in events {
        switch event {
        case .created, .updated, .deleted, .resynced:
          do {
            try await confirmEdits()
            try Task.checkCancellation()
            try await store(Self.parts(of: sync, for: file))
          } catch {
            // `close()` cancelled this one, and stores for itself.
            if Task.isCancelled { return }
            // Not lost while the document is open: closing stores everything again.
            print("not stored yet:", error)
          }
        default: break
        }
      }
    }
  }

  /// Stores the last edits, then closes. If storing fails, keep the document open and
  /// call close() again, or `close(replacingFile:)` after `NeedsNewFile`. Don't let people edit meanwhile.
  func close() async throws {
    await stopStoring()
    _ = try await viewer.save(document)
    try await confirmEdits()
    try Task.checkCancellation()
    try await store(Self.parts(of: viewer.clientSync(for: document), for: file))
    try await viewer.close(document)
  }

  /// Stores `data` as the file from now on, then closes. That's `viewer.save(document)`, or after a
  /// redaction the copy `redact` returns: a save still holds what was removed.
  func close(replacingFile data: Data) async throws {
    await stopStoring()
    try await confirmEdits()
    try Task.checkCancellation()
    try await replaceFile(data)
    try await viewer.close(document)
  }

  /// One store at a time, so an older snapshot can't land on top of the last one.
  private func stopStoring() async {
    storing.cancel()
    await storing.value
  }

  /// A snapshot past the size limits comes in several parts. Store them together, in order.
  private static func parts(of sync: ClientDocumentSync, for file: SyncBase) async throws -> [String] {
    let snapshot: SyncSnapshot
    do {
      snapshot = try await sync.snapshot()
    } catch PDFError.Code.needsNewBase {
      // Pages were edited or redactions applied.
      throw NeedsNewFile()
    }
    // Somebody signed, and the snapshot belongs to the signed file.
    guard snapshot.base == file else { throw NeedsNewFile() }
    do {
      return try DocumentSync.splitSnapshot(snapshot).map(DocumentSync.stringifySnapshot)
    } catch PDFError.Code.invalidInput {
      // One annotation is too big for a part, such as an attached file of over 50 MiB.
      throw NeedsNewFile()
    }
  }
}

// snippet.hide
// This test document never has redactions.
func finish(_ stored: StoredAnnotations) async throws {
  do {
    try await stored.close()
  } catch is NeedsNewFile {
    // Not after a redaction: pass the copy `redact` returns then.
    try await stored.close(replacingFile: stored.viewer.save(stored.document))
  }
}
actor Database {
  var file: Data
  var parts: [String]?
  init(file: Data) { self.file = file }
  func write(_ new: [String]) { parts = new }
  func replace(_ new: Data) { (file, parts) = (new, nil) }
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

actor ExpectedText {
  var ref: AnnotationRef?
  func expect(_ box: AnnotationRef) { ref = box }
}

/// Opens the file with what's stored, lets `edit` run, and closes it again.
func session(_ edit: (AnnotationCapability, DocumentInfo, ExpectedText) async throws -> Void) async throws {
  let document = try await viewer.open(database.file, sync: .client)
  let annotations = try await viewer.annotations(for: document)
  let expected = ExpectedText()
  let stored = try await StoredAnnotations(of: document, in: viewer, stored: await database.parts) {
    // All edits here are awaited directly except the text draft.
    if let ref = await expected.ref {
      guard try await annotations.status() == .ready,
        try await !annotations.isPending(ref),
        try await annotations.get(ref)?.contents == "typed last"
      else { throw IncompleteRestore() }
    }
  } store: {
    await database.write($0)
  } replaceFile: { await database.replace($0) }
  try await annotations.refresh()
  guard try await annotations.status() == .ready else {
    throw PDFError(.notReady, detail: "Annotations didn't load.")
  }
  print(try await annotations.list().map { $0.contents ?? "" })
  print("can undo:", try await viewer.history(for: document).canUndo())
  try await edit(annotations, document, expected)
  try await finish(stored)
}
try await session { annotations, _, _ in
  let notes = try await annotations.list().map(\.annotationRef)
  guard notes.count >= 2 else { throw IncompleteRestore() }
  try await annotations.update(notes[0], NoteAnnotationPatch(contents: .value("changed")))
  _ = try await annotations.threads.reply(to: notes[0], "a reply")
  try await annotations.delete(notes[1])
}
try await session { annotations, document, _ in
  let pages = try await viewer.pages(of: document).map(\.page)
  _ = try await viewer.pageEdit(for: document).rotate(pages, by: .clockwise)
  try await annotations.refresh()
  guard try await annotations.status() == .ready else {
    throw PDFError(.notReady, detail: "Annotations didn't load.")
  }
  let notes = try await annotations.list()
  guard notes.count >= 2 else { throw IncompleteRestore() }
  try await annotations.delete(notes[1].annotationRef)
}
// Typing waits for a pause, so this is still pending when the session closes.
try await session { annotations, document, expected in
  let page = try await viewer.pages(of: document)[0].page
  let box = try await annotations.create(
    FreeTextAnnotationDraft(box: Rect(x: 200, y: 200, width: 90, height: 30), contents: "start"), on: page)
  await expected.expect(box)
  try await annotations.drafts.beginTextEdit(box)
  try await annotations.drafts.draftContents("typed last", of: box)
}
try await session { _, _, _ in }
print("stored parts:", await database.parts?.count ?? 0)
try await viewer.destroy()
