// Turn the page on screen, move it one place, and add pages after it.

import EmbedPDF
import Foundation

struct PageActions {
  let viewer: PDFViewer
  let document: DocumentInfo

  func turnCurrentPage(by turn: PageEditTurn = .counterClockwise) async throws {
    guard let page = try await viewer.stage(for: document).currentPage() else { return }
    _ = try await viewer.pageEdit(for: document).rotate([page], by: turn)
  }

  /// `places` is -1 for one page earlier and 1 for one later.
  func move(_ page: PageRef, by places: Int) async throws {
    let pages = try await viewer.pages(of: document).map(\.page)
    guard let index = pages.firstIndex(of: page), pages.indices.contains(index + places), places != 0 else { return }
    let neighbor = pages[index + places]
    _ = try await viewer.pageEdit(for: document)
      .movePages([page], to: places < 0 ? .before(page: neighbor) : .after(page: neighbor))
  }

  /// Adds a PDF's pages after the one on screen, and goes to the first of them.
  func insertAfterCurrentPage(_ data: Data) async throws {
    let current = try await viewer.stage(for: document).currentPage()
    let result = try await viewer.pageEdit(for: document).insert(
      contentsOf: data, options: PageEditBytesOptions(placement: current.map { .after(page: $0) }))
    if let first = result.inserted.first {
      try await viewer.stage(for: document).goToPage(first)
    }
  }
}
// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().stage(StageConfig()).pageEdit())
try await viewer.start()
let document = try await viewer.open(data)
guard document.status == .ready else { throw PDFError(.notReady, detail: "PDF isn't ready") }
try await viewer.stage(for: document).setViewportSize(Size(width: 400, height: 600))
let actions = PageActions(viewer: viewer, document: document)
let sample = try await viewer.pages(of: document)
guard sample.count >= 2 else { throw PDFError(.invalidInput, detail: "Use a PDF with two or more pages") }
let first = sample[0].page
try await actions.turnCurrentPage()
try await actions.move(first, by: 1)
print(try await viewer.index(of: first, in: document), try await viewer.page(first, in: document)?.rotation as Any)
try await actions.move(first, by: -1)
print(try await viewer.index(of: first, in: document))
try await actions.insertAfterCurrentPage(data)
try await Task.sleep(for: .seconds(1))
print(try await viewer.pages(of: document).count, try await viewer.stage(for: document).currentPageIndex())
try await viewer.destroy()
