// Use a page of an open document as a stamp.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().pageEdit())
try await viewer.start()
let document = try await viewer.open(data)
let pages = try await viewer.pages(of: document)
let annotations = try await viewer.annotations(for: document)

// Extracting needs the `doc.download` permission. The page comes back as a PDF of its own.
let drawing = try await viewer.pageEdit(for: document).extract([pages[pages.count - 1].page])
let stamp = try await annotations.drafts.placeStamp(
  AnnotationStampSource(bytes: drawing),
  at: AnnotationStampPlacement(page: pages[0].page, center: Point(x: 150, y: 150)),
  targetWidth: 200)
print(try await annotations.get(stamp)?.rect ?? "gone")

try await viewer.destroy()
