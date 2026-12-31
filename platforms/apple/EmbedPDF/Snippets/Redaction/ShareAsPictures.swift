// Make a PDF that holds only a picture of each page, after redacting.

// snippet.hide
import EmbedPDF
// snippet.show
import CoreGraphics
import Foundation

/// Draws every page of `document` into a new PDF. Nothing else of the document goes along: no text, no
/// form, and no picture or drawing a page doesn't show. Apply the marks first.
func picturesOnly(of document: DocumentInfo, in viewer: PDFViewer, pixelsPerPoint: Double = 2) async throws -> Data {
  let render = try await viewer.render(for: document)
  let data = NSMutableData()
  guard let consumer = CGDataConsumer(data: data), let pdf = CGContext(consumer: consumer, mediaBox: nil, nil)
  else { throw CocoaError(.fileWriteUnknown) }
  for info in try await viewer.pages(of: document) {
    try Task.checkCancellation()
    // The image comes turned the way the page shows, so the new page needs no rotation.
    let picture = try await render.renderPage(
      info.page, options: RenderPageOptions(rotation: info.geometry.turn, scale: pixelsPerPoint))
    var box = CGRect(
      x: 0, y: 0, width: Double(picture.width) / pixelsPerPoint, height: Double(picture.height) / pixelsPerPoint)
    pdf.beginPage(mediaBox: &box)
    pdf.draw(picture.image, in: box)
    pdf.endPage()
  }
  pdf.closePDF()
  try Task.checkCancellation()
  return data as Data
}
// snippet.hide
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().render(RenderConfig()).redaction(RedactionConfig()))
try await viewer.start()
let document = try await viewer.open(
  Data(contentsOf: URL(fileURLWithPath: "Tests/EmbedPDFTests/Fixtures/report.pdf")), sync: .off)
let redaction = try await viewer.redaction(for: document)
guard let page = try await viewer.pages(of: document).first?.page else {
  throw CocoaError(.fileReadCorruptFile)
}
_ = try await redaction.markArea(Rect(x: 72, y: 600, width: 200, height: 40), on: page)
// snippet.show

enum PictureProblem: Error { case notAllowed, reviewMarks }
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()
guard try await annotations.status() == .ready, try await redaction.canApply() else {
  throw PictureProblem.notAllowed
}
// Review these marks on a private copy with editing paused.
let marks = try await redaction.pending()
guard !marks.isEmpty else { throw PictureProblem.reviewMarks }
try Task.checkCancellation()
let result = try await redaction.apply(marks.map(\.annotationRef))
guard case let .annotations(applied) = result.scope,
  Set(applied) == Set(marks.map(\.annotationRef)),
  Set(result.results.filter { $0.status == .applied }.map(\.page)) == Set(marks.map(\.page))
else { throw PictureProblem.reviewMarks }
try await annotations.refresh()
guard try await annotations.status() == .ready, try await redaction.pending().isEmpty else {
  throw PictureProblem.reviewMarks
}
let shared = try await picturesOnly(of: document, in: viewer)
print("Pictures only:", shared.count, "bytes")
// snippet.hide

try await viewer.destroy()
