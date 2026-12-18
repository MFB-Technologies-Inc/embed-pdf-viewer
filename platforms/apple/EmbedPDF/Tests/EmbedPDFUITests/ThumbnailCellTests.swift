import EmbedPDF
import EmbedPDFModels
@_spi(Testing) import EmbedPDFUI
import SwiftUI
import Testing

/// `ThumbnailCell` builds from outside the module with every option an app
/// can set.
@MainActor
@Suite struct ThumbnailCellTests {
  @Test func aCellWithCustomSizeBackgroundAndOutlineBuilds() {
    let model: ThumbnailModel? = nil
    let page: PageInfo? = nil
    if let model, let page {
      _ = ThumbnailCell(model: model, page: page, isCurrent: false) {}
      _ = ThumbnailCell(
        model: model, page: page, isCurrent: true, axis: .vertical, size: 120,
        background: AnyShapeStyle(Color.gray), outline: .red
      ) {}.body
    }
  }

  /// A model swapped into a mounted cell, with the same page and revision,
  /// must restart the cell's load task, or the cell stays blank.
  @Test func theLoadIdChangesWhenTheModelIsReplaced() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let pages = try await viewer.pages(of: document)
    let render = try await viewer.render(for: document)
    let first = ThumbnailModel(render: render, pages: pages)
    let second = ThumbnailModel(render: render, pages: pages)
    let page = pages[0].page
    #expect(ThumbnailCell.loadID(model: first, page: page) == ThumbnailCell.loadID(model: first, page: page))
    #expect(ThumbnailCell.loadID(model: first, page: page) != ThumbnailCell.loadID(model: second, page: page))
    try await viewer.destroy()
  }
}
