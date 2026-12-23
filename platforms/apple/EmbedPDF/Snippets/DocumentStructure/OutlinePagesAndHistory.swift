// Read the outline and metadata, rotate a page, then undo the rotation.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().outline().metadata().pageEdit().history())
try await viewer.start()
let document = try await viewer.open(data)

// The outline and the metadata are empty until you load them.
let outline = try await viewer.outline(for: document)
try await outline.ensureLoaded()
for row in try await outline.rows() {
  print(String(repeating: "  ", count: Int(row.depth)) + row.item.title)
}

let metadata = try await viewer.metadata(for: document)
try await metadata.ensureLoaded()
print(try await metadata.snapshot()?.title ?? "untitled")

let pageEdit = try await viewer.pageEdit(for: document)
let first = try await viewer.pages(of: document)[0].page
_ = try await pageEdit.rotate([first], by: .clockwise)

let history = try await viewer.history(for: document)
if try await history.canUndo() {
  try await history.undo()
}

try await viewer.destroy()
