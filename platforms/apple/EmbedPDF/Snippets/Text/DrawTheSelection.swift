// Select the word at a point, draw the selection yourself, and select a stored range again.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.word
/// Selects the word at `point` and returns its boxes, in page space.
/// Empty when there's no text there.
func selectWord(
  at point: Point, on page: PageRef, with selection: SelectionCapability
) async throws -> [Rect] {
  try await selection.ensureLoaded(page)
  guard try await selection.selectWord(at: point, on: page) else { return [] }
  return try await selection.rects(on: page)
}
// snippet.end

// snippet.draw
/// Underlines the selection. The package's overlay still selects, but draws nothing.
struct UnderlinedSelection: View {
  let model: TextSelectionModel
  let page: StageVisiblePage
  let info: PageInfo

  var body: some View {
    ZStack {
      ForEach(Array((model.rects[page.page] ?? []).enumerated()), id: \.offset) { _, rect in
        let frame = page.localRect(rect, info: info)
        Rectangle().fill(.blue).frame(width: frame.width, height: 2)
          .position(x: frame.midX, y: frame.maxY)
      }
      TextSelectionOverlay(
        model: model, visiblePage: page, info: info, tint: .clear, activation: .longPress)
    }
  }
}
// snippet.end
