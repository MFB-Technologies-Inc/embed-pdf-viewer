import CoreGraphics
import EmbedPDF
@_spi(Testing) import EmbedPDFModels
import Foundation
import Testing

/// A `StageReaderModel` over `report.pdf` keeps detail tiles for the pages a
/// deep zoom renders past the whole-page cap, and none otherwise.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct StageReaderDetailTilesTests {
  @Test
  func aDeepZoomTilesTheVisiblePagesUntilTurnedOffOrZoomedOut() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let task = Task { await model.task() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await expectObserved({ !model.visiblePages.isEmpty }, equals: true) {}
    #expect(model.detailTiles.isEmpty)

    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {
      try await model.stage.zoomTo(.level(level: 8))
    }
    for (page, tiles) in model.detailTiles {
      let visible = try #require(model.visiblePages.first { $0.page == page })
      #expect(tiles.deviceScale == visible.transform.renderScale)
      #expect(tiles.visibleRect.width > 0 && tiles.visibleRect.height > 0)
      let tileModel = try #require(model.tiledPageModel(for: page))
      await tileModel.update(
        deviceScale: tiles.deviceScale,
        unrotatedWidth: visible.transform.contentWidth / visible.transform.viewScale,
        visibleRect: tiles.visibleRect)
      #expect(!tileModel.tiles.isEmpty)
    }

    model.drawsDetailTiles = false
    #expect(model.detailTiles.isEmpty)
    #expect(model.visiblePages.allSatisfy { model.tiledPageModel(for: $0.page) == nil })
    model.drawsDetailTiles = true
    #expect(!model.detailTiles.isEmpty)

    try await expectObserved({ model.detailTiles.isEmpty }, equals: true) {
      try await model.stage.zoomTo(.level(level: 1))
    }
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// A reader model over `report.pdf` on a 390 by 844 point screen, zoomed
  /// to 8 and still, with no `task()` running.
  func deepZoomedModel(_ viewer: PDFViewer) async throws -> StageReaderModel {
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await model.stage.zoomTo(.level(level: 8))
    return model
  }

  /// Whether the tile model of a tiled page fills with tiles when it
  /// updates, which it does only while the reader's tile surface is open.
  func tilesFill(_ model: StageReaderModel) async throws -> Bool {
    let (page, tiles) = try #require(model.detailTiles.first)
    let visible = try #require(model.visiblePages.first { $0.page == page })
    let tileModel = try #require(model.tiledPageModel(for: page))
    await tileModel.update(
      deviceScale: tiles.deviceScale,
      unrotatedWidth: visible.transform.contentWidth / visible.transform.viewScale,
      visibleRect: tiles.visibleRect)
    return !tileModel.tiles.isEmpty
  }

  /// A view that disappears and comes back starts a new `task()` before
  /// the old one has finished. The old run's surface, opening late, neither
  /// replaces the new run's nor takes it down as it closes, so the reader
  /// keeps its tiles.
  @Test func aTaskRestartedOverAnOldOneKeepsItsTileSurface() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let (reached, reach) = AsyncStream<Void>.makeStream()
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    // Waited for in a task of its own, so cancelling the old run, which
    // ends a stream wait in its own task, doesn't let it go early.
    let release = Task { for await _ in gate { break } }
    var held = false
    var oldReleased = false
    model.tileSurfaceOpened = {
      guard !held else { return }
      held = true
      reach.yield(())
      await release.value
      oldReleased = true
    }
    let old = Task { await model.task() }
    for await _ in reached { break }
    old.cancel()
    let new = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    // The new run's surface is open while the old one's is still held.
    #expect(!oldReleased)
    let newSurface = try #require(model.tileSurfaceID)
    open.yield(())
    await old.value

    #expect(oldReleased)
    #expect(model.tileSurfaceID == newSurface)
    #expect(!model.detailTiles.isEmpty)
    #expect(try await tilesFill(model))
    new.cancel()
    await new.value
    #expect(model.detailTiles.isEmpty)
    try await viewer.destroy()
  }

  /// Two runs of `task()` at once, as two views over one model make: the
  /// one that ends first takes down only its own surface, and the pages
  /// move to the other's.
  @Test func aRunThatEndsFirstLeavesTheOtherRunsSurface() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let first = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let page = try #require(model.detailTiles.keys.first)
    let firstModel = try #require(model.tiledPageModel(for: page))
    let second = Task { await model.task() }
    try await expectObserved({ model.tiledPageModel(for: page) !== firstModel }, equals: true) {}
    let secondModel = try #require(model.tiledPageModel(for: page))
    second.cancel()
    await second.value

    let current = try #require(model.tiledPageModel(for: page))
    #expect(current !== secondModel)
    #expect(try await tilesFill(model))
    first.cancel()
    await first.value
    #expect(model.detailTiles.isEmpty)
    try await viewer.destroy()
  }

  /// The engine keeps a record of each tile surface's view id for the
  /// document's life. A run of `task()` reuses the id of a surface an
  /// earlier run disposed of, so a view that comes and goes doesn't leave a
  /// record behind each time, and two runs open at once still get two.
  @Test func aRestartedTaskReusesTheSurfaceIdItsLastRunDisposedOf() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let first = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let id = try #require(model.tileSurfaceID)
    first.cancel()
    await first.value
    #expect(model.tileSurfaceID == nil)

    let second = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    #expect(model.tileSurfaceID == id)
    #expect(try await tilesFill(model))
    let page = try #require(model.detailTiles.keys.first)
    let secondModel = try #require(model.tiledPageModel(for: page))
    let third = Task { await model.task() }
    try await expectObserved({ model.tiledPageModel(for: page) !== secondModel }, equals: true) {}
    #expect(model.tileSurfaceID != nil)
    #expect(model.tileSurfaceID != id)
    third.cancel()
    await third.value
    second.cancel()
    await second.value
    try await viewer.destroy()
  }

  /// The limit `drawsDetailTiles` documents: the engine judges a page's
  /// need for tiles against the render plugin's whole-page budget, so with
  /// `maxWidth` raised to 8192 a page wanted 6120 pixels wide, past the
  /// reader's cap of about 3600, gets no tiles. With the default budget it
  /// does.
  @Test(arguments: [nil, 8192.0])
  func aRaisedWholePageBudgetLeavesABandWithoutTiles(maxWidth: Double?) async throws {
    let viewer = try PDFViewer(
      ViewerConfig(render: RenderConfig(fullPage: RenderFullPageOptions(maxWidth: maxWidth)), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await model.stage.zoomTo(.level(level: 2.5))
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let (page, tiles) = try #require(model.detailTiles.first)
    let width = StageReaderModel.pointSize(of: try #require(model.visiblePages.first { $0.page == page })).width
    #expect(tiles.deviceScale * width > 3601 && tiles.deviceScale * width < 8192)
    #expect(try await tilesFill(model) == (maxWidth == nil))
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// Whether `condition` holds within ten seconds, polled, so a wait for
  /// a change that never comes fails rather than hangs the suite.
  func eventually(_ condition: @MainActor () -> Bool) async throws -> Bool {
    let deadline = ContinuousClock.now + .seconds(10)
    while !condition() {
      guard ContinuousClock.now < deadline else { return false }
      try await Task.sleep(for: .milliseconds(20))
    }
    return true
  }

  /// A change to the render settings that changes the tile plan while
  /// tiles stay on, here the whole-page budget, gives each tiled page a new
  /// tile model, which the view updates, so the page gets the new plan's
  /// tiles without a camera move. Raised past the cap the engine sends no
  /// tiles; lowered again it does.
  @Test(arguments: [(nil, 8192.0), (8192.0, 640.0)])
  func aTilePlanSettingsChangeUpdatesTheTilesWithoutACameraMove(from: Double?, to: Double) async throws {
    let viewer = try PDFViewer(
      ViewerConfig(render: RenderConfig(fullPage: RenderFullPageOptions(maxWidth: from)), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await model.stage.zoomTo(.level(level: 2.5))
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let page = try #require(model.detailTiles.keys.first)
    #expect(try await tilesFill(model) == (from == nil))
    let before = try #require(model.tiledPageModel(for: page))
    let camera = model.camera

    try await model.render.updateSettings(RenderSettingsPatch(fullPage: RenderFullPageOptions(maxWidth: to)))
    #expect(try await eventually { model.tiledPageModel(for: page).map { $0 !== before } ?? false })
    #expect(model.camera == camera)
    #expect(try await tilesFill(model) == (to < 3600))
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// A reader started while the render plugin has tiles off draws none,
  /// and opens its tile surface once an app turns them on, while it runs.
  @Test func turningTilesOnWhileTheReaderRunsGivesItTiles() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    try await model.render.updateSettings(RenderSettingsPatch(tiles: .off))
    // `deepZoomedModel` already shows the pages, so wait for the reader's
    // own read of the setting: turning tiles on before it would let the
    // first read find them on.
    let (reads, read) = AsyncStream<Bool>.makeStream()
    model.tileSettingsRead = { read.yield($0) }
    let task = Task { await model.task() }
    #expect(await firstValue(of: reads, within: .seconds(10)) == false)
    #expect(model.detailTiles.isEmpty)
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {
      // An `.on` patch that names no option leaves tiles off.
      try await model.render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: 512))))
    }
    #expect(try await tilesFill(model))
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// Turning tiles off while the reader runs closes its tile surface: the
  /// pages drop their tiles and their tile models, and so the images the
  /// view shows.
  @Test func turningTilesOffWhileTheReaderRunsDropsItsTiles() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    #expect(try await tilesFill(model))
    let page = try #require(model.detailTiles.keys.first)
    try await expectObserved({ model.detailTiles.isEmpty }, equals: true) {
      try await model.render.updateSettings(RenderSettingsPatch(tiles: .off))
    }
    #expect(model.tiledPageModel(for: page) == nil)
    #expect(model.tileSurfaceID == nil)
    // And back on, from the settings as registered.
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {
      try await model.render.resetSettings()
    }
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// A page that loses its tiles and gets them back at once has a new tile
  /// model on the same surface. The model releases the old one's page
  /// itself, and the new one declares its demand only after that release,
  /// so a late release can't leave the page without tiles.
  @Test func aPagesReleaseRunsBeforeItsNextModelsDemand() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let (page, tiles) = try #require(model.detailTiles.first)
    let visible = try #require(model.visiblePages.first { $0.page == page })
    let (reached, reach) = AsyncStream<Void>.makeStream()
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    var order: [String] = []
    model.tileReleaseReached = { released in
      guard released == page else { return }
      reach.yield(())
      for await _ in gate { break }
      order.append("released")
    }
    model.drawsDetailTiles = false
    model.drawsDetailTiles = true
    #expect(await firstValue(of: reached, within: .seconds(10)) != nil)
    let successor = try #require(model.tiledPageModel(for: page))
    let (painted, paint) = AsyncStream<Void>.makeStream()
    let update = Task {
      await successor.update(
        deviceScale: tiles.deviceScale,
        unrotatedWidth: visible.transform.contentWidth / visible.transform.viewScale,
        visibleRect: tiles.visibleRect,
        onPainted: {
          order.append("painted")
          paint.yield(())
        })
    }
    // Held, the release keeps the successor from painting.
    #expect(await firstValue(of: painted, within: .milliseconds(500)) == nil)
    open.yield(())
    await update.value
    #expect(order == ["released", "painted"])
    #expect(!successor.tiles.isEmpty)
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// The reader draws its own whole-page image under the tiles, so its
  /// tile models render no base of their own.
  @Test func theReadersTileModelsRenderNoBase() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    #expect(try await tilesFill(model))
    let page = try #require(model.detailTiles.keys.first)
    #expect(model.tiledPageModel(for: page)?.base == nil)
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// A session that may not read annotations still gets tiles, drawn
  /// without the annotations, as its whole-page image is.
  @Test func aSessionThatMayNotReadAnnotationsGetsTiles() async throws {
    let viewer = try PDFViewer(
      ViewerConfig(scope: ["doc.open", "doc.render"], render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    #expect(try await tilesFill(model))
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// Past the cap the whole-page image renders at one scale whatever the
  /// zoom, so a pinch at deep zoom doesn't restart its render at each step.
  /// The stage rounds each page's height in device pixels on its own, so
  /// a size worked back from the view size drifts from step to step.
  @Test func pastTheCapTheWholePageScaleHoldsStillAcrossZooms() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    var scales: Set<Double> = []
    for step in 0..<12 {
      try await model.stage.zoomTo(.level(level: 6 + 0.37 * Double(step)))
      let page = try #require(try await model.stage.visiblePages().first { $0.pageIndex == 0 })
      scales.insert(StageReaderModel.renderScale(for: page))
      scales.insert(StageReaderModel.renderScale(for: page, zooming: true))
    }
    #expect(scales.count == 1)
    try await viewer.destroy()
  }

  /// The whole-page image a deep zoom renders, as the engine sizes it,
  /// stays within the cap: the engine rounds each side to whole pixels.
  @Test func theCappedWholePageRasterStaysWithinTheCap() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let page = try #require(try await model.stage.visiblePages().first { $0.pageIndex == 0 })
    let scale = StageReaderModel.renderScale(for: page)
    #expect(scale < page.transform.renderScale)
    let image = try await model.render.renderPage(page.page, options: RenderPageOptions(scale: scale))
    #expect(Double(image.width) * Double(image.height) <= StageReaderModel.maxPagePixels)
    try await viewer.destroy()
  }

  /// A pinch at deep zoom keeps each page's tile demand as it was when the
  /// pinch began, while the pages move and scale under it, and the tiles
  /// follow the pages again once the zoom settles.
  @Test func aPinchHoldsTheTilesUntilTheZoomSettles() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let task = Task { await model.task() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {
      try await model.stage.zoomTo(.level(level: 8))
    }
    // A level without a point to hold sets the zoom at once; the model has
    // caught up once it shows the stage's pages.
    let still = try await model.stage.visiblePages()
    try await expectObserved({ model.visiblePages }, equals: still) {}
    let resting = model.detailTiles
    let pagesBefore = model.visiblePages

    let center = CGPoint(x: 195, y: 422)
    for step in 1...5 {
      let shown = model.visiblePages
      try await expectObserved({ model.visiblePages != shown }, equals: true) {
        model.magnifyChanged(1 + 0.1 * Double(step), at: center)
      }
      #expect(model.isZooming)
      #expect(model.detailTiles == resting)
    }
    #expect(model.visiblePages != pagesBefore)

    try await expectObserved({ model.isZooming }, equals: false) {
      await model.magnifyEnded()
    }
    #expect(model.detailTiles != resting)
    for (page, tiles) in model.detailTiles {
      let visible = try #require(model.visiblePages.first { $0.page == page })
      #expect(tiles.deviceScale == visible.transform.renderScale)
    }
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// An app's instant `goToPage` stops a zoom still settling, here a long
  /// fling under a pinch's end, and the stage reports neither a motion end
  /// nor a zoom change for it, only the camera and the page. The reader
  /// checks the motion on that camera change, so the zoom ends and the page
  /// it lands on gets its tiles.
  @Test func anInstantJumpThatStopsASettlingZoomEndsIt() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let model = try await deepZoomedModel(viewer)
    let task = Task { await model.task() }
    try await expectObserved({ model.detailTiles.isEmpty }, equals: false) {}
    let zoom = try await model.stage.camera().zoom
    let last = try await model.stage.pageCount() - 1

    try await model.stage.fling(velocityX: 0, velocityY: -4000)
    await model.magnifyEnded()
    try #require(model.isZooming)
    try #require(try await model.stage.isMoving())
    try await model.stage.goToPageIndex(last, options: StageGoToOptions(behavior: .instant))
    #expect(try await !model.stage.isMoving())
    #expect(try await model.stage.camera().zoom == zoom)
    let target = try #require(try await model.stage.currentPage())

    try await expectObserved({ model.detailTiles[target] != nil }, equals: true) {}
    #expect(!model.isZooming)
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// A zoom-box drag an app begins and cancels during a settling fling
  /// stops the motion, and the stage reports nothing for either call: no
  /// motion end and no camera change. The reader checks a settling zoom's
  /// motion again after a delay, so the zoom ends anyway.
  @Test func aCancelledZoomDragThatStopsASettlingZoomEndsIt() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    // No `task()`, so no stage event can end the zoom.
    let model = try await deepZoomedModel(viewer)
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    model.settleCheckSleep = { _ in for await _ in gate { return } }

    try await model.stage.fling(velocityX: 0, velocityY: -4000)
    await model.magnifyEnded()
    try #require(model.isZooming)
    try #require(try await model.stage.isMoving())
    try await model.stage.beginZoomDrag(at: Point(x: 195, y: 422))
    try await model.stage.cancelZoomDrag()
    try #require(try await !model.stage.isMoving())

    open.yield()
    #expect(try await eventually { !model.isZooming })
    open.finish()
    try await viewer.destroy()
  }
}
