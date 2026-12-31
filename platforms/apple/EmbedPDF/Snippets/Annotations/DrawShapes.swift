// Draw an arrow, a cloud and a pen stroke on the first page.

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

let arrow = LineAnnotationDraft(
  start: Point(x: 100, y: 392), end: Point(x: 320, y: 292), strokeWidth: 2,
  lineEndings: AnnotationLineEndings(start: .noEnding, end: .closedArrow))

let cloud = PolygonAnnotationDraft(
  vertices: [Point(x: 70, y: 332), Point(x: 170, y: 332), Point(x: 120, y: 252)],
  interiorColor: "#c8e6ff", cloudyIntensity: 2)

// One list of points for each stroke of the pen.
let stroke = InkAnnotationDraft(
  inkList: [[Point(x: 70, y: 512), Point(x: 120, y: 452), Point(x: 180, y: 502)]],
  strokeWidth: 3)

_ = try await annotations.create(arrow, on: page)
_ = try await annotations.create(cloud, on: page)
_ = try await annotations.create(stroke, on: page)

guard try await annotations.canRead() else {
  throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
}
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations unavailable.")
}
for info in try await annotations.list(AnnotationFilter(pages: [page])) {
  print(info.subtype.rawValue, info.rect)
}

try await viewer.destroy()
