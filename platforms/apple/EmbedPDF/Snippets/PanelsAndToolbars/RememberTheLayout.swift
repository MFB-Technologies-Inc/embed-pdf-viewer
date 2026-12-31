// Open a panel with something in it, then save which panels are open and bring them back.

import EmbedPDF
import Foundation

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
struct CommentsProps: Codable { var threadID: String }

/// An open panel as your app stores it. `ShellSurface` isn't `Codable`.
struct SavedPanel: Codable {
  var id: String
  var exclusive: String?
  var props: String?
}

let viewer = try PDFViewer(ViewerConfigBuilder().shell())
try await viewer.start()
let document = try await viewer.open(data, name: "Sample.pdf")
guard document.status == .ready else {
  throw PDFError(.notReady, detail: "Open an unlocked PDF for this example")
}
let shell = try await viewer.shell(for: document)

try await shell.open("comments", exclusive: "side", props: CommentsProps(threadID: "a1"))

let saved = try await shell.openSurfaces().map {
  SavedPanel(id: $0.id, exclusive: $0.exclusive, props: $0.propsJson)
}
let stored = try JSONEncoder().encode(saved)

// Later, once the document is open again:
try await shell.closeAll()
for panel in try JSONDecoder().decode([SavedPanel].self, from: stored) {
  try await shell.open(panel.id, exclusive: panel.exclusive, propsJSON: panel.props)
}

if let surface = try await shell.surface("comments"), surface.open {
  print("Comments is open at", try surface.props(as: CommentsProps.self)?.threadID ?? "the top")
}

try await viewer.destroy()
