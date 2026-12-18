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

  /// The raster the engine renders a page of `width` by `height` points at
  /// `scale`: it rounds the width to whole pixels, then derives the height
  /// from that width and the page's shape, and rounds it too.
  func rasterSize(width: Double, height: Double, scale: Double) -> (width: Double, height: Double) {
    let columns = max((width * scale).rounded(), 1)
    return (columns, max((columns * height / width).rounded(), 1))
  }

  /// The engine rounds a page's raster to whole pixels, so a scale that fits
  /// the page's points exactly into the cap can land over it: 612 by 792
  /// points at the exact cap scale is 3601 by 4660 pixels, 3444 past it. And
  /// it derives the height from the rounded width, so keeping each side
  /// under its own rounding isn't enough: 612 by 790 points once came out
  /// 3605 by 4654, 454 past it. The cap leaves room for the rounding,
  /// whatever the page's size.
  @Test
  func theCappedRasterStaysWithinTheCapAfterRounding() {
    let sizes: [(Double, Double)] = [
      (612, 792), (612, 790), (600, 800), (595.28, 841.89), (1000, 333), (17, 9000), (9000, 17),
    ]
    for (width, height) in sizes {
      let scale = StageReaderModel.renderScale(1000, contentWidth: width, contentHeight: height)
      let raster = rasterSize(width: width, height: height, scale: scale)
      let pixels = raster.width * raster.height
      #expect(pixels <= StageReaderModel.maxPagePixels, "\(width) by \(height)")
      #expect(pixels > StageReaderModel.maxPagePixels * 0.99, "\(width) by \(height)")
    }
  }

  /// Every page size from 100 to 1500 points a side, in steps of 7 by 11,
  /// keeps its capped raster within the cap.
  @Test
  func noPageSizeRoundsPastTheCap() {
    for width in stride(from: 100.0, through: 1500, by: 7) {
      for height in stride(from: 100.0, through: 1500, by: 11) {
        let scale = StageReaderModel.renderScale(1000, contentWidth: width, contentHeight: height)
        let raster = rasterSize(width: width, height: height, scale: scale)
        #expect(raster.width * raster.height <= StageReaderModel.maxPagePixels, "\(width) by \(height)")
      }
    }
  }

  /// The reader works a page's points out of its layout box, so they carry
  /// the float error of a multiply and a divide: 860 points at a content
  /// scale of 96/72 come back 859.9999999999999. The engine counts the
  /// page's own 860, and the cap still holds for it. Every page size of the
  /// sweep above, at a few content scales, keeps its capped raster within
  /// the cap when the reader's points are the reconstructed ones.
  @Test
  func reconstructedPointsStillRoundWithinTheCap() {
    for contentScale in [96.0 / 72, 2.625, 1.1, 3.0 / 7] {
      for width in stride(from: 100.0, through: 1500, by: 7) {
        for height in stride(from: 100.0, through: 1500, by: 11) {
          let scale = StageReaderModel.renderScale(
            1000, contentWidth: width * contentScale / contentScale,
            contentHeight: height * contentScale / contentScale)
          let raster = rasterSize(width: width, height: height, scale: scale)
          #expect(
            raster.width * raster.height <= StageReaderModel.maxPagePixels,
            "\(width) by \(height) at \(contentScale)")
        }
      }
    }
  }

  /// A 520 by 860 point page laid out at a content scale of 96/72: the
  /// reader's capped scale for it, through a real stage page, renders a real
  /// raster within the cap. Divided back out of the layout box its height
  /// is 859.9999999999999, which rounded the derived raster height down to
  /// 5267 where the engine's rounds up to 5268, until the reader took the
  /// page's own 860.
  @Test
  func aReconstructedPageSizeRendersWithinTheCap() async throws {
    let contentScale = 96.0 / 72
    let stagePage = StageVisiblePage(
      page: page, pageIndex: 0, x: 0, y: 0, width: 520 * contentScale, height: 860 * contentScale,
      rotation: 0, contentScale: contentScale, screenX: 0, screenY: 0,
      transform: StagePageTransform(
        rotation: 0, viewWidth: 520 * 8, viewHeight: 860 * 8, contentWidth: 520 * 8,
        contentHeight: 860 * 8, deviceWidth: 520 * 16, deviceHeight: 860 * 16, renderScale: 16,
        viewScale: 8, baseScale: 1, zoom: 8),
      visibleRect: Rect(x: 0, y: 0, width: 520, height: 860))
    #expect(860 * contentScale / contentScale == 859.9999999999999)
    let scale = StageReaderModel.renderScale(for: stagePage)
    let raster = rasterSize(width: 520, height: 860, scale: scale)
    #expect(raster.width * raster.height <= StageReaderModel.maxPagePixels)

    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(onePagePDF(width: 520, height: 860))
    let pdfPage = try await viewer.pages(of: document)[0].page
    let render = try await viewer.render(for: document)
    let rendered = try await render.renderPage(pdfPage, options: RenderPageOptions(scale: scale))
    #expect(Double(rendered.width * rendered.height) <= StageReaderModel.maxPagePixels)
    #expect(Double(rendered.width * rendered.height) > StageReaderModel.maxPagePixels * 0.99)
    try await viewer.destroy()
  }

  /// The engine's own raster for a 612 by 790 point page at the capped scale
  /// stays within the cap.
  @Test
  func theEnginesCappedRasterStaysWithinTheCap() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(onePagePDF(width: 612, height: 790))
    let page = try await viewer.pages(of: document)[0].page
    let render = try await viewer.render(for: document)
    let scale = StageReaderModel.renderScale(1000, contentWidth: 612, contentHeight: 790)
    let rendered = try await render.renderPage(page, options: RenderPageOptions(scale: scale))
    #expect(Double(rendered.width * rendered.height) <= StageReaderModel.maxPagePixels)
    #expect(Double(rendered.width * rendered.height) > StageReaderModel.maxPagePixels * 0.99)
    try await viewer.destroy()
  }

  /// The reader's page points come back as the engine's own, though the
  /// layout box carries a multiply's float error: an 800 by 1000 point page
  /// at the stage's default content scale of 96/72 divides back to
  /// 799.9999999999999 points wide. Under a ladder of 6.4 and 8 a demand of
  /// 6.4 then reads back past 6.4 on the reader's width and expects the
  /// rung of 8, while the engine divides by its 800 and paints 6.4, so the
  /// update polled to its limit for tiles that never come.
  @Test @MainActor
  func aStagePagesPointsAreThePagesOwn() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(onePagePDF(width: 800, height: 1000))
    let info = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    let stage = try await viewer.stage(for: document)
    try await stage.setViewportSize(Size(width: 390, height: 844))
    let stagePage = try #require(try await stage.visiblePages().first)
    #expect(stagePage.contentScale == 96.0 / 72)
    #expect(stagePage.width / stagePage.contentScale != 800)
    let size = StageReaderModel.pointSize(of: stagePage)
    expectNoDifference(size, CGSize(width: info.width, height: info.height))

    try await render.updateSettings(
      RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(quantize: .ladder(widths: [6.4, 8])))))
    let demand = try await render.viewDemand("reconstructed-width")
    let model = TiledPageModel(render: render, demand: demand, page: info.page)
    let visible = Rect(x: 0, y: 0, width: size.width / 4, height: size.height / 8)
    let clock = ContinuousClock()
    let start = clock.now
    await model.update(deviceScale: 6.4, unrotatedWidth: size.width, visibleRect: visible)
    #expect(clock.now - start < .seconds(3))
    let plan = try await demand.plan(info.page)
    #expect(!plan.paint.isEmpty && plan.paint.allSatisfy { $0.scale == 6.4 })
    #expect(!model.tiles.isEmpty)
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// A page's points come back exactly from its layout box at any content
  /// scale, for every page size a `Float` holds, as the engine's page sizes
  /// are: widths from 0.11 to 3000 points, at content scales above and
  /// below one.
  @Test
  func everyFloatPageSizeComesBackExactly() {
    for contentScale in [96.0 / 72, 2.625, 1.1, 3.0 / 7, 0.37, 1.7] {
      for tenths in 1...30000 {
        let side = Double(Float(Double(tenths) / 10 + 0.01))
        var page = visiblePage(viewScale: 1)
        page.width = side * contentScale
        page.height = 792 * contentScale
        page.contentScale = contentScale
        let size = StageReaderModel.pointSize(of: page)
        guard size.width == side, size.height == 792 else {
          Issue.record("\(side) at \(contentScale) came back \(size)")
          return
        }
      }
    }
  }

  /// A one-page PDF of `width` by `height` points, drawn by Core Graphics.
  func onePagePDF(width: Double, height: Double) throws -> Data {
    let data = NSMutableData()
    var box = CGRect(x: 0, y: 0, width: width, height: height)
    let consumer = try #require(CGDataConsumer(data: data as CFMutableData))
    let context = try #require(CGContext(consumer: consumer, mediaBox: &box, nil))
    context.beginPDFPage(nil)
    context.setFillColor(red: 1, green: 0, blue: 0, alpha: 1)
    context.fill(CGRect(x: 10, y: 10, width: 50, height: 50))
    context.endPDFPage()
    context.closePDF()
    return data as Data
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
