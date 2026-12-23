// Move, restack, copy and convert an annotation, then delete it.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

let square = try await annotations.create(
  SquareAnnotationDraft(
    box: Rect(x: 72, y: 72, width: 144, height: 72), color: "#1f6feb", interiorColor: "#ffeb96"),
  on: page)

// Move it, and take its fill away. `.null` clears a value, and leaving a member out keeps it.
try await annotations.update(
  square,
  SquareAnnotationPatch(box: Rect(x: 72, y: 172, width: 144, height: 72), interiorColor: .null))

// To the back of the page's annotations.
try await annotations.reorder([square], to: .start)

let copies = try await annotations.duplicate(
  [square], options: AnnotationDuplicateOptions(offset: Point(x: 160, y: 0)))
print("copied \(copies.annotations.count)")

// The same annotation, drawn as an ellipse from now on.
try await annotations.update(square, ##"{"subtype":"circle","color":"#1d4ed8"}"##)
print(try await annotations.get(square)?.subtype.rawValue ?? "gone")

try await annotations.delete(square)
print(try await annotations.get(square) == nil ? "deleted" : "still there")

try await viewer.destroy()
