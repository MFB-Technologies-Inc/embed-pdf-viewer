import CoreGraphics
import CustomDump
import EmbedPDF
import EmbedPDFModels
import Foundation
import Testing

/// When `StageReaderView` lays detail tiles over a page, over which rect and
/// at what scale, decided from the stage's pages alone.
@Suite
struct StageDetailTilesTests {
  let page = PageRef(pageObjectNumber: 1)

  /// A 612 by 792 point page shown at `viewScale` view points per PDF point
  /// on a screen of `displayScale`, with `visibleRect` of it on screen.
  func visiblePage(
    _ page: PageRef? = nil, viewScale: Double, displayScale: Double = 3,
    visibleRect: Rect = Rect(x: 0, y: 0, width: 612, height: 792)
  ) -> StageVisiblePage {
    let width = 612 * viewScale
    let height = 792 * viewScale
    return StageVisiblePage(
      page: page ?? self.page, pageIndex: 0, x: 0, y: 0, width: width, height: height, rotation: 0,
      contentScale: viewScale, screenX: 0, screenY: 0,
      transform: StagePageTransform(
        rotation: 0, viewWidth: width, viewHeight: height, contentWidth: width, contentHeight: height,
        deviceWidth: width * displayScale, deviceHeight: height * displayScale,
        renderScale: viewScale * displayScale, viewScale: viewScale, baseScale: 1, zoom: viewScale),
      visibleRect: visibleRect)
  }

  /// The largest scale a whole 612 by 792 point page renders at.
  var capScale: Double { (StageReaderModel.maxPagePixels / (612 * 792)).squareRoot() }

  /// The whole-page image's cap counts the page's own points. The stage's
  /// `contentWidth` is in view points, so at zoom 2 handing it over as is
  /// would cap the page at half the pixels the cap allows.
  @Test
  func theWholePageCapCountsPagePoints() {
    let zoomed = visiblePage(viewScale: 2)
    let scale = StageReaderModel.renderScale(for: zoomed)
    #expect(scale <= capScale && scale > capScale * 0.999)
    #expect(612 * scale * 792 * scale <= StageReaderModel.maxPagePixels)
    // Under the cap it is the stage's own scale.
    expectNoDifference(StageReaderModel.renderScale(for: visiblePage(viewScale: 1)), 3)
    // And banded while zooming, as the sized form bands.
    expectNoDifference(
      StageReaderModel.renderScale(for: visiblePage(viewScale: 1), zooming: true),
      PageRenderResolution.bandedScale(3, pageWidth: 612))
  }

  /// The engine rounds each side of a page's raster to whole pixels, so a
  /// scale that fits the page's points exactly into the cap can round both
  /// sides up and land over it: 612 by 792 points at the exact cap scale is
  /// 3601 by 4660 pixels, 3444 past it. The cap leaves room for the
  /// rounding, whatever the page's size.
  @Test
  func theCappedRasterStaysWithinTheCapAfterRounding() {
    for (width, height) in [(612.0, 792.0), (600, 800), (595.28, 841.89), (1000, 333), (17, 9000)] {
      let scale = StageReaderModel.renderScale(1000, contentWidth: width, contentHeight: height)
      let pixels = (width * scale).rounded() * (height * scale).rounded()
      #expect(pixels <= StageReaderModel.maxPagePixels, "\(width) by \(height)")
      #expect(pixels > StageReaderModel.maxPagePixels * 0.99, "\(width) by \(height)")
    }
  }

  /// A page's size in its own points comes from its layout box, which a
  /// quarter turn turns, so the turn is undone.
  @Test
  func aTurnedPagesPointSizeIsUnturned() {
    var turned = visiblePage(viewScale: 2)
    turned.width = 792 * 2
    turned.height = 612 * 2
    turned.transform.rotation = 90
    expectNoDifference(StageReaderModel.pointSize(of: turned), CGSize(width: 612, height: 792))
    turned.transform.rotation = 180
    expectNoDifference(StageReaderModel.pointSize(of: turned), CGSize(width: 792, height: 612))
  }

  /// A page the whole image can draw sharp gets no tiles.
  @Test
  func underTheCapThereAreNoTiles() {
    #expect(StageReaderModel.detailTiles(for: visiblePage(viewScale: 1)) == nil)
    var atCap = visiblePage(viewScale: 2)
    atCap.transform.renderScale = capScale
    #expect(StageReaderModel.detailTiles(for: atCap) == nil)
  }

  /// Past the cap the tiles render at the stage's full scale, over the
  /// page's visible rect only.
  @Test
  func pastTheCapTilesCoverTheVisibleRectAtTheStageScale() throws {
    let visible = Rect(x: 100, y: 200, width: 130, height: 280)
    let tiles = try #require(StageReaderModel.detailTiles(for: visiblePage(viewScale: 3, visibleRect: visible)))
    expectNoDifference(tiles, StageDetailTiles(deviceScale: 9, visibleRect: visible))
  }

  /// A page laid out but not on screen, or with a rect of no area, draws no
  /// tiles; a rect past the page's edge is cut to the page.
  @Test
  func theTileRectIsOnThePage() throws {
    let none = Rect(x: 0, y: 0, width: 0, height: 0)
    #expect(StageReaderModel.detailTiles(for: visiblePage(viewScale: 3, visibleRect: none)) == nil)
    let past = Rect(x: 500, y: -20, width: 200, height: 100)
    let tiles = try #require(StageReaderModel.detailTiles(for: visiblePage(viewScale: 3, visibleRect: past)))
    expectNoDifference(tiles.visibleRect, Rect(x: 500, y: 0, width: 112, height: 80))
  }

  /// While zooming, each page keeps the tiles it had when the zoom began,
  /// so no tile render restarts at each step of a pinch; a page that left
  /// drops them and a page that came in waits for the zoom to settle.
  @Test
  func whileZoomingThePagesKeepTheirTiles() {
    let other = PageRef(pageObjectNumber: 2)
    let gone = PageRef(pageObjectNumber: 3)
    let held = StageDetailTiles(deviceScale: 9, visibleRect: Rect(x: 0, y: 0, width: 100, height: 100))
    let pinched = [
      visiblePage(viewScale: 4, visibleRect: Rect(x: 10, y: 10, width: 50, height: 50)),
      visiblePage(other, viewScale: 4),
    ]
    let tiles = StageReaderModel.detailTiles(
      for: pinched, zooming: true, held: [page: held, gone: held])
    expectNoDifference(tiles, [page: held])
  }

  /// At rest the tiles follow the pages again.
  @Test
  func atRestTheTilesFollowThePages() {
    let other = PageRef(pageObjectNumber: 2)
    let held = StageDetailTiles(deviceScale: 9, visibleRect: Rect(x: 0, y: 0, width: 100, height: 100))
    let visible = Rect(x: 10, y: 10, width: 50, height: 50)
    let pages = [visiblePage(viewScale: 4, visibleRect: visible), visiblePage(other, viewScale: 1)]
    let tiles = StageReaderModel.detailTiles(for: pages, zooming: false, held: [page: held, other: held])
    expectNoDifference(tiles, [page: StageDetailTiles(deviceScale: 12, visibleRect: visible)])
  }
}
