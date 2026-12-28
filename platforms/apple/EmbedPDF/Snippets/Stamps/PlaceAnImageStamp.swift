// Place a logo on the first page, turn and refit it, then put a copy on another page.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let logo = try Data(contentsOf: URL(fileURLWithPath: "Tests/EmbedPDFTests/Fixtures/tiny.png"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let pages = try await viewer.pages(of: document)
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

let stamp = try await annotations.drafts.placeStamp(
  AnnotationStampSource(bytes: logo, name: "Logo", subject: "Company logo"),
  at: AnnotationStampPlacement(page: pages[0].page, center: Point(x: 300, y: 200)),
  targetWidth: 120)

try await annotations.update(
  stamp,
  StampAnnotationPatch(
    box: Rect(x: 72, y: 72, width: 150, height: 50), opacity: 0.8, rotation: .value(15), fit: .value(.cover)))
if let info = try await annotations.get(stamp), let details = info.stamp {
  print("Box:", details.box, "on the page:", info.rect)
}

if let last = pages.last {
  let copy = try await annotations.duplicate([stamp], options: AnnotationDuplicateOptions(page: last.page))
  print("Copies:", copy.annotations.count)
}

try await viewer.destroy()
