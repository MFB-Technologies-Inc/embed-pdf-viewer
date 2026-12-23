// Bring part of a page into view, follow a saved destination, and read where the reader is.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().stage(StageConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[1].page
// snippet.show
let stage = try await viewer.stage(for: document)
// snippet.hide
// A reader view sets the size of its stage. Without one, set it yourself.
try await stage.setViewportSize(Size(width: 800, height: 600))
// snippet.show

// Fit a paragraph to the view's width, its middle a third of the way down.
try await stage.reveal(
  page,
  options: StageRevealOptions(
    behavior: .instant,
    rect: Rect(x: 40, y: 120, width: 320, height: 60),
    zoom: .fitWidth,
    anchor: StageRevealAnchor(y: .fraction(value: 1.0 / 3))))

// A place to come back to: a page, a point on it, and no zoom, so a return keeps the reader's.
if let place = try await stage.currentDestination() {
  try await stage.goToLastPage()
  try await stage.goToDestination(place, behavior: .instant)
  print("Back at \(place), page \(try await stage.currentPageIndex() + 1)")
}
// snippet.hide

try await viewer.destroy()
