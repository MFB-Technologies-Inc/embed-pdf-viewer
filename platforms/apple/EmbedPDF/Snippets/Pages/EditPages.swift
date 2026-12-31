// Turn, move, duplicate, insert and delete pages.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments[1]))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().pageEdit())
try await viewer.start()
let document = try await viewer.open(data)
guard document.status == .ready else { throw PDFError(.notReady, detail: "PDF isn't ready") }
let pageEdit = try await viewer.pageEdit(for: document)

let pages = try await viewer.pages(of: document).map(\.page)
if let first = pages.first, try await pageEdit.canEdit() {
  // Turn a page from where it is, or set the same angle for several.
  _ = try await pageEdit.rotate([first], by: .clockwise)
  _ = try await pageEdit.setRotation(.none, of: pages)

  // Two blank A4 pages after the first one, then a copy of it at the end.
  let blank = try await pageEdit.insertBlank(
    PageEditBlankOptions(
      count: 2, size: Size(width: 595, height: 842), placement: .after(page: first)))
  _ = try await pageEdit.duplicate([first], at: .end)

  // The blank pages go to the front, and one of them goes away.
  _ = try await pageEdit.movePages(blank.inserted, to: .start)
  guard let firstBlank = blank.inserted.first else {
    throw PDFError(.invalidState, detail: "Missing blank page")
  }
  let layout = try await pageEdit.deletePages([firstBlank])
  print(layout.pages.count, "pages")
}

try await viewer.destroy()
