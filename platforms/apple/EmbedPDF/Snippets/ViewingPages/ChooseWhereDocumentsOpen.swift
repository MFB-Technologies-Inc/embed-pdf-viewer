// Open a document at a page of your choice, with no jump from the first one.

import EmbedPDF
import Foundation

/// Called on the viewer's kernel thread. Answer from values you already have.
final class OpenAtPage: StageInitialViewProvider {
  let pageIndex: UInt32
  let settings: StageSettings
  init(pageIndex: UInt32, settings: StageSettings) {
    self.pageIndex = pageIndex
    self.settings = settings
  }

  func initialView() throws -> StageViewState? {
    // `nil` passes to the next provider, and then to the first page.
    let top = ViewAnchor(pageIndex: pageIndex, fx: 0, fy: 0)
    return StageViewState(settings: settings, cursor: pageIndex, anchor: top)
  }
}

// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show
let viewer = try PDFViewer(ViewerConfigBuilder().stage(StageConfig()))
do {
  try await viewer.start()
  let document = try await viewer.open(data)
  enum OpeningError: Error { case notReady, noPages }

  guard document.status == .ready else {
    throw OpeningError.notReady
  }

  let stage = try await viewer.stage(for: document)
  let count = try await stage.pageCount()

  guard count > 0, let last = UInt32(exactly: count - 1) else {
    throw OpeningError.noPages
  }

  let provider = OpenAtPage(
    pageIndex: last, settings: try await stage.settings())
  _ = try await stage.provideInitialView(provider)

  // The first size places the document, so register before a reader view shows it.
  try await stage.setViewportSize(Size(width: 390, height: 700))
  print("opened at page", try await stage.currentPageIndex() + 1)
} catch {
  try? await viewer.destroy()
  throw error
}
try await viewer.destroy()
