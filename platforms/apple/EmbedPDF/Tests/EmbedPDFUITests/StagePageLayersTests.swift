import CoreGraphics
import CustomDump
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import Foundation
import SwiftUI
import Testing

/// Where `StageReaderView` lays a page's detail tiles: in the page's frame,
/// turned with the page at each quarter turn of the stage's view rotation,
/// over the part of the page on screen, where the overlays place the same
/// page points.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct StagePageLayersTests {
  @Test(arguments: [0.0, 90.0, 180.0, 270.0])
  func theTilesCoverThePartOfThePageOnScreen(turn: Double) async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await model.stage.setViewRotation(turn)
    // Zoomed about the viewport's top left, so the part of the page on
    // screen sits near one corner of the page as shown.
    try await model.stage.zoomTo(.level(level: 8), around: Point(x: 0, y: 0))
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let page = try #require(model.visiblePages.first { model.detailTiles[$0.page] != nil })
    #expect(page.transform.rotation == turn)
    let tiles = try #require(model.detailTiles[page.page])
    let tileModel = try #require(model.tiledPageModel(for: page.page))
    let size = StageReaderModel.pointSize(of: page)
    await tileModel.update(deviceScale: tiles.deviceScale, unrotatedWidth: size.width, visibleRect: tiles.visibleRect)
    #expect(!tileModel.tiles.isEmpty)

    let info = PageInfo(page: page.page, index: 0, width: size.width, height: size.height, rotation: 0)
    let scale = 0.05
    let renderer = ImageRenderer(
      content: ZStack(alignment: .topLeading) {
        Color.red
        StagePageLayers(page: page, model: model, showsSpinner: false)
      }
      .frame(width: page.transform.viewWidth, height: page.transform.viewHeight))
    renderer.scale = scale
    let image = try #require(renderer.cgImage)
    let shown = tiles.visibleRect
    let onScreen = Point(x: shown.x + shown.width / 2, y: shown.y + shown.height / 2)
    let opposite = Point(x: size.width - onScreen.x, y: size.height - onScreen.y)
    #expect(try !isRed(image, at: page.localPoint(onScreen, info: info), scale: scale))
    #expect(try isRed(image, at: page.localPoint(opposite, info: info), scale: scale))
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// After an edit the tiles and the whole-page image render apart, and
  /// the annotation overlay holds a committed drawing until the image shows
  /// the edit. Tiles that land first would show the drawing under the held
  /// one, doubling a translucent stroke; an image that lands first would
  /// show under tiles made before the edit. So the tiles show only while
  /// they were made for the revision the image shows, in either order.
  @Test
  func theTilesShowOnlyOverAnImageOfTheirRevision() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await model.stage.zoomTo(.level(level: 8), around: Point(x: 0, y: 0))
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let page = try #require(model.visiblePages.first { model.detailTiles[$0.page] != nil })
    let tiles = try #require(model.detailTiles[page.page])
    let tileModel = try #require(model.tiledPageModel(for: page.page))
    let size = StageReaderModel.pointSize(of: page)
    let info = PageInfo(page: page.page, index: 0, width: size.width, height: size.height, rotation: 0)
    let shown = tiles.visibleRect
    let onScreen = page.localPoint(Point(x: shown.x + shown.width / 2, y: shown.y + shown.height / 2), info: info)
    func tilesShow() throws -> Bool {
      let scale = 0.05
      let renderer = ImageRenderer(
        content: ZStack(alignment: .topLeading) {
          Color.red
          StagePageLayers(page: page, model: model, showsSpinner: false)
        }
        .frame(width: page.transform.viewWidth, height: page.transform.viewHeight))
      renderer.scale = scale
      return try !isRed(try #require(renderer.cgImage), at: onScreen, scale: scale)
    }
    func update(revision: Int) async {
      await tileModel.update(
        deviceScale: tiles.deviceScale, unrotatedWidth: size.width, visibleRect: shown, revision: revision, over: 0)
    }

    // The tiles land first.
    await update(revision: 1)
    #expect(!tileModel.tiles.isEmpty)
    #expect(try !tilesShow())
    model.pagePresented(page.page, revision: 1)
    #expect(try tilesShow())
    // The image lands first.
    model.pagePresented(page.page, revision: 2)
    #expect(try !tilesShow())
    await update(revision: 2)
    #expect(try tilesShow())
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// The stage lays out two pages past each end of the viewport, none of
  /// them on screen. At a deep zoom on a middle page their whole-page
  /// images render within the off-screen budget, not at the zoom's capped
  /// scale, which would hold a whole-page budget's raster for each of four
  /// pages nobody sees.
  @Test
  func theOverscanPagesRenderWithinTheOffScreenBudgetAtADeepZoom() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let middle = try await model.stage.pageCount() / 2
    try await model.stage.goToPageIndex(middle, options: StageGoToOptions(behavior: .instant))
    try await model.stage.zoomTo(.level(level: 8))
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let offScreen = model.visiblePages.filter { !Self.isOnScreen($0) }
    #expect(offScreen.count == 4)
    #expect(model.visiblePages.contains(where: Self.isOnScreen))
    for page in model.visiblePages {
      let options = StagePageLayers(page: page, model: model).pageImageOptions
      let full = StageReaderModel.renderScale(for: page)
      guard !Self.isOnScreen(page) else {
        expectNoDifference(options, RenderPageOptions(scale: full))
        continue
      }
      let scale = try #require(options.scale)
      #expect(scale < full)
      let size = StageReaderModel.pointSize(of: page)
      #expect(scale * scale * size.width * size.height <= StageReaderModel.maxOffScreenPagePixels)
      let image = try await model.render.renderPage(page.page, options: options)
      #expect(Double(image.width * image.height) <= StageReaderModel.maxOffScreenPagePixels)
    }
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// At the default zoom an overscan page renders at the scale it will
  /// show at, so a page scrolling into view is sharp already, not an
  /// upscaled thumbnail until its full render lands.
  @Test
  func theOverscanPagesRenderAtTheirOnScreenScaleAtTheDefaultZoom() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let middle = try await model.stage.pageCount() / 2
    try await model.stage.goToPageIndex(middle, options: StageGoToOptions(behavior: .instant))
    let task = Task { await model.task() }
    try await expectObserved({ model.visiblePages.contains { !Self.isOnScreen($0) } }, equals: true) {}
    let offScreen = model.visiblePages.filter { !Self.isOnScreen($0) }
    #expect(!offScreen.isEmpty)
    for page in offScreen {
      let options = StagePageLayers(page: page, model: model).pageImageOptions
      expectNoDifference(options, RenderPageOptions(scale: StageReaderModel.renderScale(for: page)))
    }
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  static func isOnScreen(_ page: StageVisiblePage) -> Bool {
    page.visibleRect.width > 0 && page.visibleRect.height > 0
  }

  /// Whether the pixel at `local`, a point in the page's frame, is the red
  /// under the layers.
  func isRed(_ image: CGImage, at local: CGPoint, scale: Double) throws -> Bool {
    let x = min(max(Int(local.x * scale), 0), image.width - 1)
    let y = min(max(Int(local.y * scale), 0), image.height - 1)
    let space = try #require(CGColorSpace(name: CGColorSpace.sRGB))
    let context = try #require(
      CGContext(
        data: nil, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: space,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    context.draw(
      image,
      in: CGRect(x: -x, y: y - image.height + 1, width: image.width, height: image.height))
    let pixel = try #require(context.data).assumingMemoryBound(to: UInt8.self)
    return pixel[0] > 200 && pixel[1] < 120 && pixel[2] < 120
  }
}
