// Select two shapes, group them, restyle and duplicate them, and report what was left out.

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

enum EditError: Error { case unavailable, failed }
let selection = annotations.selection
try await selection.clear()
try await selection.select([square])
try await selection.select([circle], adding: true)
let expected = [square, circle]
guard try await selection.refs() == expected, try await selection.canGroup() else {
  throw EditError.unavailable
}
try await selection.group()

let selected = try await annotations.selected()
guard selected.map(\.annotationRef) == expected, selected.allSatisfy(\.canUpdate) else {
  throw EditError.unavailable
}
try Task.checkCancellation()
let result = try await selection.update(##"{"color":"#1f6feb","strokeWidth":3}"##)
guard result.failed.isEmpty else {
  print("Failed:", result.failed.count)
  throw EditError.failed
}

let edited = try await annotations.selected()
guard edited.map(\.annotationRef) == expected else { throw EditError.unavailable }
for info in edited {
  guard let shape = info.square ?? info.circle, shape.strokeWidth == 3, shape.color == "#1f6feb" else {
    throw EditError.failed
  }
}

let panel = try await selection.props()
print("Shared controls:", panel.properties.map(\.key), "differing:", panel.mixed)

guard try await selection.canDuplicate(), try await selection.refs() == expected else {
  throw EditError.unavailable
}
let copies = try await selection.duplicate(offset: Point(x: 0, y: 100))
print("Copied:", copies.annotations.count)
try await selection.clear()

try await viewer.destroy()
