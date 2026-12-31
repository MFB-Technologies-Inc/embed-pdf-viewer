// Keep one row per annotation on a server, under its page and name.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
/// Give each operation a deadline and throw on failure or cancellation.
/// Settle any request still running on the server or check versions there
/// so an older request can't overwrite the final replacement.
protocol AnnotationRows: Sendable {
  /// Insert or replace this document's row. Return after it commits.
  func put(_ key: String, json: String) async throws

  /// Remove this row and wait for commit. An absent row is already deleted.
  func delete(_ key: String) async throws

  /// Replace this document's rows in one transaction and wait for commit.
  func replaceAll(_ rows: [String: String]) async throws
}

enum MirroredChange { case annotation(AnnotationEvent), pages }

@discardableResult
func replaceRows(_ annotations: AnnotationCapability, in rows: some AnnotationRows) async throws
  -> [AnnotationRef: String]
{
  try await annotations.whenSynced()
  try Task.checkCancellation()
  guard try await annotations.status() == .ready else {
    throw PDFError(.notReady, detail: "Annotations didn't load.")
  }
  var keys: [AnnotationRef: String] = [:]
  var all: [String: String] = [:]
  for info in try await annotations.list() {
    guard let key = try rowKey(of: info) else { continue }
    guard all[key] == nil else {
      throw PDFError(.invalidInput, detail: "Duplicate annotation name on one page.")
    }
    keys[info.annotationRef] = key
    all[key] = info.fieldsJSON
  }
  try Task.checkCancellation()
  guard try await annotations.status() == .ready else {
    throw PDFError(.notReady, detail: "Annotations are unavailable.")
  }
  try await rows.replaceAll(all)
  return keys
}

/// Await this before editing. A failed task needs a fresh copy of the rows.
func mirror(_ document: DocumentInfo, of viewer: PDFViewer, to rows: some AnnotationRows)
  async throws -> Task<Void, any Error>
{
  let annotations = try await viewer.annotations(for: document)
  // One stream for both kinds of event, so that two writes never run at once.
  let (changes, all) = AsyncStream.makeStream(of: MirroredChange.self)
  let annotationEvents = annotations.events
  let documentEvents = viewer.documentEvents
  let initial = try await replaceRows(annotations, in: rows)
  try Task.checkCancellation()
  return Task {
    var keys = initial
    let following = [
      Task {
        for await event in annotationEvents { all.yield(.annotation(event)) }
        all.finish()
      },
      Task { for await event in documentEvents where event == .pagesChanged(documentId: document.id) { all.yield(.pages) } },
    ]
    defer { following.forEach { $0.cancel() } }

    for await change in changes {
      try Task.checkCancellation()
      guard case let .annotation(event) = change else {
        // A deleted page takes its annotations along, and no annotation event says so.
        // `.resynced` follows, and sends everything.
        try await annotations.refresh()
        continue
      }
      switch event {
      case let .created(event), let .updated(event):
        let info = event.annotationInfo
        let ref = info.annotationRef
        guard try await annotations.get(ref) != nil else { continue }
        let next = try rowKey(of: info)
        if let next, keys.contains(where: {
          $0.key != ref && $0.value == next
        }) {
          throw PDFError(.invalidInput, detail: "Duplicate annotation name on one page.")
        }
        if let old = keys[ref], old != next {
          try await rows.delete(old)
          keys[ref] = nil
        }
        if let next {
          try await rows.put(next, json: info.fieldsJSON)
          keys[ref] = next
        }
      case let .deleted(event):
        for ref in event.refs {
          guard let key = keys.removeValue(forKey: ref) else { continue }
          try await rows.delete(key)
        }
      case .resynced:
        keys = try await replaceRows(annotations, in: rows)
      default: break
      }
    }
  }
}

/// An unnamed annotation stays in the PDF and gets no index row.
func rowKey(of info: AnnotationInfo) throws -> String? {
  struct Fields: Decodable { let nm: String? }
  let fields = try JSONDecoder().decode(
    Fields.self, from: Data(info.fieldsJSON.utf8))
  guard let name = fields.nm, !name.isEmpty else { return nil }
  return "\(info.page.pageObjectNumber)/\(name)"
}
// snippet.hide
actor Server: AnnotationRows {
  var rows: [String: String] = [:]
  func put(_ key: String, json: String) { rows[key] = json }
  func delete(_ key: String) { rows[key] = nil }
  func replaceAll(_ new: [String: String]) { rows = new }
}
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().pageEdit().history())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
let server = Server()
let mirroring = try await mirror(document, of: viewer, to: server)
let square = try await annotations.create(
  SquareAnnotationDraft(box: Rect(x: 72, y: 72, width: 90, height: 40)), on: page)
_ = try await annotations.threads.reply(to: square, "a reply")
try await annotations.delete(square)
try await viewer.history(for: document).undo()
let pageEdit = try await viewer.pageEdit(for: document)
_ = try await pageEdit.duplicate([page])
_ = try await pageEdit.deletePages([page])
mirroring.cancel()
do { try await mirroring.value }
catch is CancellationError {}
catch PDFError.Code.operationCancelled {}
try await annotations.refresh()
try await replaceRows(annotations, in: server)
print("final rows:", await server.rows.count)
try await viewer.close(document)
try await viewer.destroy()
