import CoreGraphics
import EmbedPDF
import EmbedPDFModels
import Testing

@Suite
struct StageVisiblePageViewportTests {
  let info = PageInfo(page: PageRef(pageObjectNumber: 1), index: 0, width: 612, height: 792, rotation: 0)

  /// The page drawn at half a view point per PDF point, turned `rotation`
  /// degrees by the stage.
  func visiblePage(rotation: Double) -> StageVisiblePage {
    let turned = rotation == 90 || rotation == 270
    let viewWidth = (turned ? info.height : info.width) / 2
    let viewHeight = (turned ? info.width : info.height) / 2
    return StageVisiblePage(
      page: info.page, pageIndex: 0, x: 0, y: 0, width: viewWidth, height: viewHeight,
      rotation: rotation, contentScale: 0.5, screenX: 0, screenY: 0,
      transform: StagePageTransform(
        rotation: rotation, viewWidth: viewWidth, viewHeight: viewHeight,
        contentWidth: info.width, contentHeight: info.height, deviceWidth: viewWidth,
        deviceHeight: viewHeight, renderScale: 0.5, viewScale: 0.5, baseScale: 0.5, zoom: 1),
      visibleRect: Rect(x: 0, y: 0, width: info.width, height: info.height))
  }

  @Test(arguments: [0.0, 90, 180, 270])
  func pageToLocalAgreesWithLocalPointAtEachTurn(rotation: Double) {
    let page = visiblePage(rotation: rotation)
    let transform = page.pageToLocal(info: info)
    for point in [Point(x: 0, y: 0), Point(x: 100, y: 50), Point(x: 612, y: 700)] {
      let mapped = CGPoint(x: point.x, y: point.y).applying(transform)
      let expected = page.localPoint(point, info: info)
      #expect(abs(mapped.x - expected.x) < 0.001, "x of \(point) at \(rotation)")
      #expect(abs(mapped.y - expected.y) < 0.001, "y of \(point) at \(rotation)")
    }
  }
}
