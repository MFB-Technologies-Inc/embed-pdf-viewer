// Select two shapes, group them, restyle, turn and duplicate them, and report what was left out.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

let square = try await annotations.create(
  SquareAnnotationDraft(box: Rect(x: 100, y: 100, width: 80, height: 60)), on: page)
let circle = try await annotations.create(
  CircleAnnotationDraft(box: Rect(x: 220, y: 100, width: 80, height: 60)), on: page)

let selection = annotations.selection
try await selection.select([square])
try await selection.select([circle], adding: true)
if try await selection.canGroup() { try await selection.group() }

// Ask first: the result counts an annotation the user may not change as applied.
let changeable = try await annotations.selected().filter(\.canUpdate).count
let result = try await selection.update(##"{"color":"#1f6feb","strokeWidth":3}"##)
print("Changeable: \(changeable), failed: \(result.failed.count)")

let panel = try await selection.props()
print("Shared controls:", panel.properties.map(\.key), "differing:", panel.mixed)

let copies = try await selection.duplicate(offset: Point(x: 0, y: 100))
print("Copied:", copies.annotations.count)
try await selection.clear()

try await viewer.destroy()
