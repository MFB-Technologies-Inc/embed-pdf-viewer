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
  guard try await selection.isLoaded(page) else {
    throw PDFError(.operationFailed, detail: "Page text unavailable.")
  }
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

// snippet.load
struct TextReadyTool<Content: View>: View {
  let page: PageRef
  let selection: SelectionCapability
  let content: Content
  @State private var ready: PageRef?
  @State private var failure = ""

  var body: some View {
    content
      .allowsHitTesting(ready == page)
      .overlay { if !failure.isEmpty { Text(failure).allowsHitTesting(false) } }
      .task(id: page) {
        ready = nil
        failure = ""
        do {
          try await selection.ensureLoaded(page)
          try Task.checkCancellation()
          let loaded = try await selection.isLoaded(page)
          try Task.checkCancellation()
          if loaded { ready = page } else { failure = "Page text unavailable." }
        } catch {
          if !Task.isCancelled { failure = error.localizedDescription }
        }
      }
  }
}
// snippet.end

// snippet.handles
struct SelectionHandles: View {
  let selection: SelectionCapability
  let snapshot: SelectionSnapshot
  let page: StageVisiblePage
  let info: PageInfo
  @State private var failure = ""

  var body: some View {
    ZStack {
      Color.clear.allowsHitTesting(false)
      if let start = snapshot.start, start.page == page.page {
        let box = page.localRect(start.rect, info: info)
        Circle().fill(.blue).frame(width: 12, height: 12)
          .position(x: box.minX, y: box.minY).allowsHitTesting(false)
      }
      if let end = snapshot.end, end.page == page.page {
        let box = page.localRect(end.rect, info: info)
        Circle().fill(.blue).frame(width: 16, height: 16)
          .gesture(DragGesture(coordinateSpace: .named("selectionPage")).onEnded { drag in
            let point = page.pagePoint(drag.location, info: info)
            Task {
              do {
                failure = ""
                if snapshot.direction == .backward, let range = snapshot.range {
                  try await selection.select(.range(range: range))
                }
                try await selection.extend(to: point, on: page.page)
              } catch { failure = error.localizedDescription }
            }
          })
          .position(x: box.maxX, y: box.maxY)
      }
      if !failure.isEmpty { Text(failure) }
    }
    .coordinateSpace(name: "selectionPage")
  }
}
// snippet.end
