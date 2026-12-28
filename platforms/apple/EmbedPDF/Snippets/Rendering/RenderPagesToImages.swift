// Render a page to a PNG, crop a detail, leave annotations out, and batch every page.

// snippet.hide
import EmbedPDF
// snippet.show
import Foundation
import ImageIO
import UniformTypeIdentifiers

func pngData(_ image: CGImage) -> Data? {
  let data = NSMutableData()
  guard
    let destination = CGImageDestinationCreateWithData(
      data, UTType.png.identifier as CFString, 1, nil)
  else { return nil }
  CGImageDestinationAddImage(destination, image, nil)
  return CGImageDestinationFinalize(destination) ? data as Data : nil
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().render(RenderConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let pages = try await viewer.pages(of: document)
let render = try await viewer.render(for: document)

if let first = pages.first {
  // 400 points wide on a 3x screen, turned the way the page shows.
  let cover = try await render.renderPage(
    first.page, options: RenderPageOptions(rotation: first.geometry.turn, width: 400 * 3))
  if let png = pngData(cover.image) {
    print("Cover: \(cover.width) by \(cover.height) pixels, \(png.count) bytes as PNG")
  }

  // The top-left corner of the page, in points, at four pixels a point.
  let detail = try await render.renderPage(
    first.page,
    options: RenderPageOptions(rect: Rect(x: 0, y: 0, width: 200, height: 100), scale: 4))
  print("Detail: \(detail.width) by \(detail.height) pixels")

  // The page alone. Leaving annotations out leaves form fields out too.
  let clean = try await render.renderPage(
    first.page, options: RenderPageOptions(scale: 2, includeAnnotations: false))
  print("Clean: \(clean.width) by \(clean.height) pixels")
}

let batch = try await render.renderPages(
  pages.map(\.page), options: RenderPageOptions(width: 300), concurrency: 2)
print("\(batch.applied.count) rendered")
for failure in batch.failed {
  print("Page \(failure.page.pageObjectNumber): \(failure.error.message)")
}

try await viewer.destroy()
