// Mark every match of a pattern, only some matches of a word, and an area with a look of its own.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Tests/EmbedPDFTests/Fixtures/report.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().search(SearchConfig()).redaction(RedactionConfig()))
try await viewer.start()
let document = try await viewer.open(data)
guard let page = try await viewer.pages(of: document).first?.page else {
  throw CocoaError(.fileReadCorruptFile)
}
// snippet.show
let redaction = try await viewer.redaction(for: document)
let annotations = try await viewer.annotations(for: document)
let search = try await viewer.search(for: document)

// Social security numbers such as 123-45-6789.
let numbers = try await redaction.markMatches(SearchQuery(text: #"\d{3}-\d{2}-\d{4}"#, regex: true))
try Task.checkCancellation()
print("Numbers:", numbers.count)

// Only the matches you choose. This leaves the search the user has open alone.
for hit in try await search.findAll(SearchQuery(text: "Andreas")) where hit.pageIndex == 0 {
  try Task.checkCancellation()
  guard !hit.segments.isEmpty else { continue }
  let mark = RedactionAnnotationDraft(quadPoints: hit.segments.map(\.quad), interiorColor: "#000000")
  _ = try await annotations.create(mark, on: hit.page)
}

// A box with its own fill and label.
let box = RedactionAnnotationDraft(
  rect: Rect(x: 72, y: 600, width: 200, height: 40), interiorColor: "#ffffff", overlayText: "Withheld",
  fontColor: "#000000", textAlign: .center)
try Task.checkCancellation()
_ = try await annotations.create(box, on: page)
print("Marks:", try await redaction.pendingCount())
// snippet.hide

try await viewer.destroy()
