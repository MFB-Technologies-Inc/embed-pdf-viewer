import CoreGraphics
import CustomDump
import EmbedPDF
import EmbedPDFUI
import SwiftUI
import Testing

@MainActor
@Suite
struct StageReaderViewTests {
  /// A 300 by 400 page with its top left at (`screenX`, `screenY`) in the
  /// viewport.
  func page(_ index: Int, screenX: Double, screenY: Double) -> StageVisiblePage {
    StageVisiblePage(
      page: PageRef(pageObjectNumber: UInt32(index + 1)), pageIndex: UInt32(index), x: 0, y: 0, width: 300,
      height: 400, rotation: 0, contentScale: 1, screenX: screenX, screenY: screenY,
      transform: StagePageTransform(
        rotation: 0, viewWidth: 300, viewHeight: 400, contentWidth: 300, contentHeight: 400,
        deviceWidth: 300, deviceHeight: 400, renderScale: 1, viewScale: 1, baseScale: 1, zoom: 1),
      visibleRect: Rect(x: 0, y: 0, width: 300, height: 400))
  }

  /// Under the `.off` policy the reader masks its own double-tap gesture,
  /// so a double tap starts nothing; overlay gestures stay live. Every other
  /// policy keeps the gesture.
  @Test
  func theOffPolicyMasksTheDoubleTapGesture() {
    expectNoDifference(StageReaderView<EmptyView>.doubleTapMask(for: .off), .subviews)
    expectNoDifference(StageReaderView<EmptyView>.doubleTapMask(for: .stage), .all)
    expectNoDifference(StageReaderView<EmptyView>.doubleTapMask(for: .toggle(1, 2)), .all)
  }

  /// Two pages 16 points apart: a point on the second maps into its own
  /// frame, and one between them is on no page.
  @Test
  func thePageAtAPointIsTheOneDrawnThere() throws {
    let pages = [page(0, screenX: 20, screenY: -100), page(1, screenX: 20, screenY: 316)]
    let hit = try #require(StageReaderView<EmptyView>.page(at: CGPoint(x: 50, y: 350), in: pages))
    expectNoDifference(hit.page.pageIndex, 1)
    expectNoDifference(hit.local, CGPoint(x: 30, y: 34))
    #expect(StageReaderView<EmptyView>.page(at: CGPoint(x: 50, y: 308), in: pages) == nil)
  }
}
