import EmbedPDF
@testable import EmbedPDFModels
import Foundation
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct TiledPageModelTests {
  private func withModel(_ body: (TiledPageModel, PageInfo) async throws -> Void) async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    do {
      let url = try #require(Bundle.module.url(forResource: "report", withExtension: "pdf", subdirectory: "Fixtures"))
      let document = try await viewer.open(Data(contentsOf: url))
      let page = try await viewer.pages(of: document)[0]
      let render = try await viewer.render(for: document)
      let demand = try await render.viewDemand("c8-pages")
      let model = TiledPageModel(render: render, demand: demand, page: page.page)
      do {
        try await body(model, page)
      } catch {
        await model.release()
        try? await demand.dispose()
        throw error
      }
      await model.release()
      try await demand.dispose()
    } catch {
      try? await viewer.destroy()
      throw error
    }
    try await viewer.destroy()
  }

  /// With the tile plane's `settleMs` at 500, a level change waits half a
  /// second before the engine fetches the new tiles, with nothing in flight
  /// and the plan unchanged meanwhile. The update keeps polling past that
  /// wait, so it returns with the new level's tiles, not the old one's.
  @Test func aLevelChangeWaitsOutALongSettle() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(settleMs: 500))))
    let demand = try await render.viewDemand("long-settle")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    let visible = Rect(x: 0, y: 0, width: page.width / 4, height: page.height / 8)
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
    let first = Set(model.tiles.map(\.id))
    #expect(!first.isEmpty)
    await model.update(deviceScale: 12, unrotatedWidth: page.width, visibleRect: visible)
    let plan = try await demand.plan(page.page)
    #expect(plan.fetching.isEmpty)
    #expect(plan.paint.contains { !first.contains($0.key) })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// The engine lists a tile as fetching only once its fetch starts, so
  /// after a level change's settle, while the new level's first tile waits
  /// for a slot or renders slowly, the plan can show the old level alone,
  /// with nothing in flight and its stamp unchanged. The update keeps
  /// polling while the plan holds no tile of the level it asked for, so it
  /// returns with the new level's tiles, not the old one's.
  @Test func aSlowFirstTileOfANewLevelKeepsTheUpdatePolling() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    let demand = try await render.viewDemand("slow-first-tile")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    let visible = Rect(x: 0, y: 0, width: page.width / 4, height: page.height / 8)
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
    let first = Set(model.tiles.map(\.id))
    #expect(!first.isEmpty)
    // The old level's plan stands in for the engine's for the first 16
    // polls, half a second at least: twice the quiet period.
    let old = try await demand.plan(page.page)
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return polls.count <= 16 ? old : plan
    }
    await model.update(deviceScale: 12, unrotatedWidth: page.width, visibleRect: visible)
    #expect(polls.count > 16)
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { !first.contains($0.key) })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// With the tile plane's `maxScale` at 2, the engine still sends tiles
  /// for a deep zoom, at 2 device pixels a point, since it judges against
  /// its own 640-pixel whole-page budget. A host whose own whole-page image
  /// is sharper than that would get coarse tiles over it, so a tiles-only
  /// update over a base scale leaves out the tiles no sharper than it.
  @Test func tilesNoSharperThanTheHostsBaseAreLeftOut() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(maxScale: 2))))
    let demand = try await render.viewDemand("low-tile-ceiling")
    let model = TiledPageModel(tilesOnly: render, demand: demand, page: page.page, after: nil)
    let visible = Rect(x: 0, y: 0, width: page.width / 4, height: page.height / 8)
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible, over: 5.88)
    let plan = try await demand.plan(page.page)
    #expect(plan.engaged && !plan.paint.isEmpty && plan.paint.allSatisfy { $0.scale <= 2 })
    #expect(model.tiles.isEmpty)
    // Tiles sharper than the base show.
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(maxScale: 128))))
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible, over: 5.88)
    #expect(!model.tiles.isEmpty)
    #expect(model.tiles.allSatisfy { tile in plan.paint.allSatisfy { $0.key != tile.id } })
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// The tile level an update asks for, as the engine picks it: the
  /// demanded width itself up to `maxScale` for exact tiles, or the ladder's
  /// first scale at or above the demand, else its top.
  @Test func theRequestedLevelFollowsTheTilePlane() {
    let exact = RenderTilesSettings()
    #expect(TiledPageModel.tileLevel(deviceScale: 8, unrotatedWidth: 600, tiles: exact) == 8)
    var capped = exact
    capped.maxScale = 2
    #expect(TiledPageModel.tileLevel(deviceScale: 8, unrotatedWidth: 600, tiles: capped) == 2)
    var ladder = exact
    ladder.quantize = .ladder(widths: [16, 2, 4])
    #expect(TiledPageModel.tileLevel(deviceScale: 3, unrotatedWidth: 600, tiles: ladder) == 4)
    #expect(TiledPageModel.tileLevel(deviceScale: 40, unrotatedWidth: 600, tiles: ladder) == 16)
    #expect(TiledPageModel.tileLevel(deviceScale: 8, unrotatedWidth: 600, tiles: nil) == nil)
  }

  /// A tile plane whose settle outlasts the poll limit still gets its
  /// fetches seen: the limit counts from the end of the settle.
  @Test func thePollLimitAllowsForTheSettle() {
    #expect(TiledPageModel.pollLimit(settleMs: nil) == .seconds(5))
    #expect(TiledPageModel.pollLimit(settleMs: 7000) == .seconds(12))
  }

  @Test func smallDemandOnlyNeedsTheBase() async throws {
    try await withModel { model, page in
      await model.update(deviceScale: 256 / page.width, unrotatedWidth: page.width, visibleRect: nil)
      #expect(model.base != nil)
      #expect(model.tiles.isEmpty)
    }
  }

  @Test func visibleDeepDemandAddsDetailOverTheBudgetedBase() async throws {
    try await withModel { model, page in
      let visible = Rect(x: 0, y: 0, width: page.width / 2, height: page.height / 4)
      await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
      let base = try #require(model.base)
      #expect(base.width <= 640)
      #expect(!model.tiles.isEmpty)
      for tile in model.tiles {
        #expect(tile.rect.x < visible.width + 1)
        #expect(tile.rect.y < visible.height + 1)
      }
    }
  }

  @Test func offscreenDemandRetiresTilesAndReturningRestoresThem() async throws {
    try await withModel { model, page in
      let visible = Rect(x: 0, y: 0, width: page.width / 2, height: page.height / 4)
      await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
      #expect(!model.tiles.isEmpty)
      await model.update(deviceScale: 256 / page.width, unrotatedWidth: page.width,
                         visibleRect: Rect(x: 0, y: 0, width: 0, height: 0))
      #expect(model.tiles.isEmpty)
      let base = try #require(model.base)
      #expect(base.width <= 256)
      await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
      #expect(!model.tiles.isEmpty)
    }
  }

  @Test func releaseDropsTilesAndThePageCanAppearAgain() async throws {
    try await withModel { model, page in
      let visible = Rect(x: 0, y: 0, width: page.width / 2, height: page.height / 4)
      await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
      let base = try #require(model.base)
      #expect(!model.tiles.isEmpty)
      await model.release()
      #expect(model.tiles.isEmpty)
      #expect(model.base === base)
      await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
      #expect(!model.tiles.isEmpty)
    }
  }

  @Test func paintAcknowledgementsDoNotDropTheCurrentTiles() async throws {
    try await withModel { model, page in
      let visible = Rect(x: 0, y: 0, width: page.width / 2, height: page.height / 4)
      let update = Task { await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible) }
      let clock = ContinuousClock()
      let deadline = clock.now + .seconds(5)
      while model.tiles.isEmpty && clock.now < deadline { try await Task.sleep(for: .milliseconds(5)) }
      for tile in model.tiles { await model.tileDisplayed(tile.id) }
      await update.value
      let keys = model.tiles.map(\.id)
      #expect(!keys.isEmpty)
      #expect(Set(keys).count == keys.count)
      await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
      #expect(model.tiles.map(\.id) == keys)
    }
  }
}

/// A count a main-actor closure keeps.
@MainActor
private final class Counter {
  var count = 0
}
