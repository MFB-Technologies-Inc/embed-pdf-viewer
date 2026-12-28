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
  return data as Data
}
// snippet.hide
let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().render(RenderConfig()).redaction(RedactionConfig()))
try await viewer.start()
let document = try await viewer.open(
  Data(contentsOf: URL(fileURLWithPath: "Tests/EmbedPDFTests/Fixtures/report.pdf")))
let redaction = try await viewer.redaction(for: document)
_ = try await redaction.markArea(
  Rect(x: 72, y: 600, width: 200, height: 40), on: viewer.pages(of: document)[0].page)
// snippet.show

guard try await redaction.canApply() else { fatalError("Not allowed to redact") }
_ = try await redaction.applyAll()
let shared = try await picturesOnly(of: document, in: viewer)
print("Pictures only:", shared.count, "bytes")
// snippet.hide

try await viewer.destroy()
