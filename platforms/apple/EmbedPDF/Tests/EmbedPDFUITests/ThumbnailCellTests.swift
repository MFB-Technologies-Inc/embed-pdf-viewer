import EmbedPDF
import EmbedPDFUI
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
}
