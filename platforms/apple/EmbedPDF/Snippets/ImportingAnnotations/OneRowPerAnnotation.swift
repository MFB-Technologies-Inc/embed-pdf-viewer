// Keep one row per annotation on a server, under its page and name.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
protocol AnnotationRows: Sendable {
  func put(_ key: String, json: String) async throws
  func delete(_ key: String) async throws
  /// Makes these the document's only rows.
  func replaceAll(_ rows: [String: String]) async throws
}

enum MirroredChange { case annotation(AnnotationEvent), pages }

/// Runs until the document closes. An error ends it: start it again, and it sends everything first.
/// Closing before a deleted page is sent ends it with `instance-closed`, and leaves the page's rows until the next start.
func mirror(_ document: DocumentInfo, of viewer: PDFViewer, to rows: some AnnotationRows) async throws {
  let annotations = try await viewer.annotations(for: document)
  // `.deleted` carries refs, so remember which key each one had.
  var keys: [AnnotationRef: String] = [:]

  func sendAll() async throws {
    keys = [:]
    var all: [String: String] = [:]
    for info in try await annotations.list() {
      guard let key = rowKey(of: info) else { continue }
      keys[info.annotationRef] = key
      all[key] = info.fieldsJSON
    }
    try await rows.replaceAll(all)
  }

  // One stream for both kinds of event, so that two writes never run at once.
  let (changes, all) = AsyncStream.makeStream(of: MirroredChange.self)
  let annotationEvents = annotations.events
  let documentEvents = viewer.documentEvents
  let following = [
    Task {
      for await event in annotationEvents { all.yield(.annotation(event)) }
      all.finish()
    },
    Task { for await event in documentEvents where event == .pagesChanged(documentId: document.id) { all.yield(.pages) } },
  ]
  defer { following.forEach { $0.cancel() } }

  try await annotations.whenSynced()
  try await sendAll()
  for await change in changes {
    guard case let .annotation(event) = change else {
      // A deleted page takes its annotations along, and no annotation event says so.
      // `.resynced` follows, and sends everything.
      try await annotations.refresh()
      continue
    }
    switch event {
    case let .created(event), let .updated(event):
      let info = event.annotationInfo
      do {
        // Its page may be gone by this time.
        guard try await annotations.get(info.annotationRef) != nil else { continue }
      } catch {
        // The document is closed. Without a row, a changed annotation went with its page.
        if case .annotation(.updated) = change, keys[info.annotationRef] == nil { continue }
      }
      guard let key = rowKey(of: info) else { continue }
      keys[info.annotationRef] = key
      try await rows.put(key, json: info.fieldsJSON)
    case let .deleted(event):
      for ref in event.refs {
        guard let key = keys.removeValue(forKey: ref) else { continue }
        try await rows.delete(key)
      }
    case .resynced:
      try await sendAll()
    default: break
    }
  }
}

/// The page and the name, since a name is unique only on its page and a duplicated page repeats them.
/// `nil` for an annotation from another app that has no name. It's in the file, and gets no row.
func rowKey(of info: AnnotationInfo) -> String? {
  struct Fields: Decodable { var nm: String? }
  guard let name = try? JSONDecoder().decode(Fields.self, from: Data(info.fieldsJSON.utf8)).nm else { return nil }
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
let mirroring = Task { try await mirror(document, of: viewer, to: server) }
func show(_ what: String) async throws {
  try await Task.sleep(for: .milliseconds(300))
  print(what, await server.rows.count)
}
try await show("at first")
let square = try await annotations.create(
  SquareAnnotationDraft(box: Rect(x: 72, y: 72, width: 90, height: 40)), on: page)
_ = try await annotations.threads.reply(to: square, "a reply")
try await show("with a square and a reply")
try await annotations.delete(square)
try await show("without them")
try await viewer.history(for: document).undo()
try await show("undone")
let pageEdit = try await viewer.pageEdit(for: document)
_ = try await pageEdit.duplicate([page])
try await show("with the page twice")
_ = try await pageEdit.deletePages([page])
try await show("without the first of the two")
try await viewer.destroy()
