import CoreGraphics
import EmbedPDF
import EmbedPDFModels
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
    while try await model.stage.isMoving() { try await Task.sleep(for: .milliseconds(20)) }
    try await Task.sleep(for: .milliseconds(100))
    let resting = model.detailTiles
    let pagesBefore = model.visiblePages

    let center = CGPoint(x: 195, y: 422)
    for step in 1...5 {
      model.magnifyChanged(1 + 0.1 * Double(step), at: center)
      try await Task.sleep(for: .milliseconds(30))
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
}
