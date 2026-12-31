import EmbedPDF
import Foundation

// Register a separate instance for each document. Only the hub touches its state.
final class Ruler: InteractionHandler, @unchecked Sendable {
  private var start: PointerPageHit?
  private let report: @Sendable (Double?) -> Void

  init(report: @escaping @Sendable (Double?) -> Void) { self.report = report }

  func enabledFor(tool: InteractionTool) -> Bool { tool.enables.contains("ruler") }

  func onDown(sample: PointerSample) -> Bool {
    start = sample.page
    return start != nil
  }

  func onMove(sample: PointerSample) {
    guard let start, let end = sample.page, start.page == end.page else {
      report(nil)
      return
    }
    report(hypot(end.point.x - start.point.x, end.point.y - start.point.y))
  }

  func onUp(sample: PointerSample) {
    onMove(sample: sample)
    start = nil
  }

  func onCancel(sample: PointerSample) {
    start = nil
    report(nil)
  }
}
