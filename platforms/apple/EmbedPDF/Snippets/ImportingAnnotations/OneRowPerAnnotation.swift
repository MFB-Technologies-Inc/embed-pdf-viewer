// Keep one row per annotation on a server, under the annotation's name.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
protocol AnnotationRows: Sendable {
  func put(_ name: String, json: String) async throws
  func delete(_ name: String) async throws
  /// Makes these the document's only rows.
  func replaceAll(_ rows: [String: String]) async throws
}

/// Runs until the document closes. An error ends it: start it again, and it sends everything first.
func mirror(_ annotations: AnnotationCapability, to rows: some AnnotationRows) async throws {
  // `.deleted` carries refs, so remember which name each one had.
  var names: [AnnotationRef: String] = [:]

  func sendAll() async throws {
    names = [:]
    var all: [String: String] = [:]
    for info in try await annotations.list() {
      guard let name = name(of: info) else { continue }
      names[info.annotationRef] = name
      all[name] = info.fieldsJSON
    }
    try await rows.replaceAll(all)
  }

  let events = annotations.events
  try await annotations.whenSynced()
  try await sendAll()
  for await event in events {
    switch event {
    case let .created(event), let .updated(event):
      let info = event.annotationInfo
      guard let name = name(of: info) else { continue }
      names[info.annotationRef] = name
      try await rows.put(name, json: info.fieldsJSON)
    case let .deleted(event):
      for ref in event.refs {
        guard let name = names.removeValue(forKey: ref) else { continue }
        try await rows.delete(name)
      }
    case .resynced:
      try await sendAll()
    default: break
    }
  }
}

/// `nil` for an annotation from another app that has no name. It's in the file, and gets no row.
func name(of info: AnnotationInfo) -> String? {
  struct Fields: Decodable { var nm: String? }
  return try? JSONDecoder().decode(Fields.self, from: Data(info.fieldsJSON.utf8)).nm
}
// snippet.hide
actor Server: AnnotationRows {
  var rows: [String: String] = [:]
  func put(_ name: String, json: String) { rows[name] = json }
  func delete(_ name: String) { rows[name] = nil }
  func replaceAll(_ new: [String: String]) { rows = new }
}
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().history())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
let server = Server()
let mirroring = Task { try await mirror(annotations, to: server) }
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
try await viewer.destroy()
