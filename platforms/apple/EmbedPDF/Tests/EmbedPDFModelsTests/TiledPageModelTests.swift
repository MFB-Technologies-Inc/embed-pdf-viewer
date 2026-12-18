import CoreGraphics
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

  /// A tile of the requested level doesn't settle the update by itself:
  /// the level's tiles must cover the visible rect. Back at a level after
  /// a deeper one, the engine keeps the level's old tiles while the settle
  /// holds the new ones back, so with the viewport moved past them the
  /// plan paints the level over part of it, with nothing in flight. The
  /// old tiles under the moved viewport stand in for that plan here.
  @Test func tilesOfTheLevelOverPartOfTheViewportKeepTheUpdatePolling() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    let demand = try await render.viewDemand("partial-level-coverage")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    let visible = Rect(x: 0, y: 0, width: page.width / 4, height: page.height / 8)
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
    let first = Set(model.tiles.map(\.id))
    #expect(!first.isEmpty)
    let moved = Rect(x: page.width / 8, y: 0, width: page.width / 4, height: page.height / 8)
    var old = try await demand.plan(page.page)
    old.paint = old.paint.filter { $0.rect.x + $0.rect.width > moved.x }
    #expect(!old.paint.isEmpty && old.paint.allSatisfy { $0.rect.x + $0.rect.width < moved.x + moved.width })
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return polls.count <= 16 ? old : plan
    }
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: moved)
    #expect(polls.count > 16)
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { !first.contains($0.key) })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// Tiles cover a rect when together they leave no gap wider and taller
  /// than the slack; a tile's rounding where it meets its neighbor isn't a
  /// gap. The part to cover is the visible rect within the page, or the
  /// whole page without one.
  @Test func theRequestedLevelsTilesMustCoverTheVisiblePage() {
    let target = Rect(x: 10, y: 10, width: 100, height: 50)
    let halves = [Rect(x: 0, y: 0, width: 60.0000001, height: 64), Rect(x: 60, y: 0, width: 64, height: 64)]
    #expect(TiledPageModel.covers(target, with: halves, slack: 0.0625))
    #expect(!TiledPageModel.covers(target, with: [halves[0]], slack: 0.0625))
    let gap = [Rect(x: 0, y: 0, width: 59, height: 64), Rect(x: 60, y: 0, width: 64, height: 64)]
    #expect(!TiledPageModel.covers(target, with: gap, slack: 0.0625))
    #expect(TiledPageModel.covers(Rect(x: 5, y: 5, width: 0, height: 20), with: [], slack: 0.0625))
    let rect = Rect(x: -10, y: 700, width: 100, height: 200)
    #expect(
      TiledPageModel.coverage(of: rect, unrotatedWidth: 612, unrotatedHeight: 792)
        == Rect(x: 0, y: 700, width: 90, height: 92))
    #expect(
      TiledPageModel.coverage(of: rect, unrotatedWidth: 612, unrotatedHeight: nil)
        == Rect(x: 0, y: 700, width: 90, height: 200))
    #expect(
      TiledPageModel.coverage(of: nil, unrotatedWidth: 612, unrotatedHeight: 792)
        == Rect(x: 0, y: 0, width: 612, height: 792))
    #expect(TiledPageModel.coverage(of: nil, unrotatedWidth: 612, unrotatedHeight: nil) == nil)
  }

  /// The same slow first tile for a whole-page demand, with no visible
  /// rect: going from 2 to 3 device pixels a point on a letter page, under
  /// the engine's whole-page clamp both times, the old level's tiles don't
  /// count as the new level's. The level holds whether the page's height
  /// comes from the host or from the update's own whole-page image.
  @Test(arguments: [false, true])
  func aSlowFirstTileOfANewWholePageLevelKeepsTheUpdatePolling(hostGivesHeight: Bool) async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    let demand = try await render.viewDemand("slow-first-whole-page-tile")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    func update(_ scale: Double) async {
      if hostGivesHeight {
        await model.update(
          deviceScale: scale, unrotatedWidth: page.width, unrotatedHeight: page.height, visibleRect: nil, over: 0)
      } else {
        await model.update(deviceScale: scale, unrotatedWidth: page.width, visibleRect: nil)
      }
    }
    await update(2)
    let first = Set(model.tiles.map(\.id))
    #expect(!first.isEmpty)
    let old = try await demand.plan(page.page)
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return polls.count <= 16 ? old : plan
    }
    await update(3)
    #expect(polls.count > 16)
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { !first.contains($0.key) })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// A whole-page demand whose height the update reads off its own
  /// whole-page image: on a 512-point square page under 512-pixel tiles
  /// and a ladder of 4 and 8, the 640-pixel image's rounding leaves room
  /// for a page a little taller, which the clamp would hold at 4. The
  /// engine picks 8, so the old level's tiles at 4 don't count as the new
  /// level's while the first tile at 8 is slow.
  @Test func aSlowFirstTileOfAnAmbiguousWholePageLevelKeepsTheUpdatePolling() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(squarePage(side: 512))
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(
      RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: 512, quantize: .ladder(widths: [4, 8])))))
    let demand = try await render.viewDemand("ambiguous-whole-page-level")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    await model.update(deviceScale: 4, unrotatedWidth: page.width, visibleRect: nil)
    let base = try #require(model.base)
    #expect(base.width == 640 && base.height == 640)
    let first = Set(model.tiles.map(\.id))
    #expect(!first.isEmpty)
    let old = try await demand.plan(page.page)
    #expect(old.paint.allSatisfy { $0.scale == 4 })
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return polls.count <= 16 ? old : plan
    }
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: nil)
    #expect(polls.count > 16)
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { $0.scale == 8 })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// An exact whole-page level whose height the update reads off its own
  /// whole-page image, two levels a device pixel apart.
  ///
  /// On a 256-point square page under 256-pixel tiles the 640-pixel image
  /// leaves room for a page up to 256.4 points tall, whose clamp would hold
  /// a 2048-pixel demand at 2046. The tiles of the 2047-pixel level before
  /// it end where the page does, at 256 points, where the engine clamps
  /// nothing and picks 2048.
  ///
  /// On a 526 by 296 point page under a 2048-pixel whole-page budget and
  /// 256-pixel tiles without bleed, the 2048 by 1152 image leaves room for
  /// a page up to 296.0757 points tall, whose clamp would hold a 2730-pixel
  /// demand at 2729. The engine, clamping at 296 points, picks 2730. The
  /// 2729 level's last row ends 0.289 device pixels short of a full tile,
  /// which reads as rounding, not the page's end, so nothing shows the
  /// height, and its tiles reach within the coverage slack of the tallest
  /// page.
  ///
  /// Either way, while the first tile of the new level is slow the old
  /// level's tiles don't settle the update or report it painted.
  ///
  /// Two levels stay well within the engine's tile cache here. The 256
  /// case at 512 points under 512-pixel tiles holds about 129 MiB of them,
  /// over the 128 MiB budget.
  @Test(arguments: [
    AdjacentLevels(width: 256, height: 256, tileSize: 256, bleedPx: nil, wholePageWidth: nil, from: 2047, to: 2048),
    AdjacentLevels(width: 526, height: 296, tileSize: 256, bleedPx: 0, wholePageWidth: 2048, from: 2729, to: 2730),
  ])
  func aSlowFirstTileOfAnAdjacentExactWholePageLevelKeepsTheUpdatePolling(_ levels: AdjacentLevels) async throws {
    let viewer = try PDFViewer(
      ViewerConfig(render: RenderConfig(fullPage: RenderFullPageOptions(maxWidth: levels.wholePageWidth))))
    try await viewer.start()
    let document = try await viewer.open(onePage(width: levels.width, height: levels.height))
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(
      RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: levels.tileSize, bleedPx: levels.bleedPx))))
    let demand = try await render.viewDemand("adjacent-exact-whole-page-level")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    await model.update(deviceScale: levels.from / page.width, unrotatedWidth: page.width, visibleRect: nil)
    let base = try #require(model.base)
    let budget = levels.wholePageWidth ?? 640
    #expect(base.width == Int(budget) && base.height == Int((budget * page.height / page.width).rounded()))
    let old = try await demand.plan(page.page)
    #expect(!old.paint.isEmpty && old.paint.allSatisfy { $0.scale == levels.from / page.width })
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return polls.count <= 16 ? old : plan
    }
    let paintedAt = Counter()
    await model.update(deviceScale: levels.to / page.width, unrotatedWidth: page.width, visibleRect: nil) {
      paintedAt.count = polls.count
    }
    #expect(polls.count > 16)
    #expect(paintedAt.count > 16)
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { $0.scale == levels.to / page.width })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// A visible rect down to the bottom of a page whose height the update
  /// reads off its own whole-page image: on a 512 by 513 point page the
  /// 640 by 641 pixel image leaves room for a page 512 points tall, whose
  /// eight rows of 8x tiles would end at its bottom. The page has a ninth
  /// row, and while it is slow the plan's first eight don't settle the
  /// update.
  @Test func aSlowLastRowUnderAnInferredHeightKeepsTheUpdatePolling() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(onePage(width: 512, height: 513))
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: 512))))
    let demand = try await render.viewDemand("slow-last-row")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    await model.update(
      deviceScale: 8, unrotatedWidth: page.width, visibleRect: Rect(x: 0, y: 384, width: 64, height: 128))
    let base = try #require(model.base)
    #expect(base.width == 640 && base.height == 641)
    var old = try await demand.plan(page.page)
    old.paint = old.paint.filter { $0.rect.y < 512 }
    #expect(old.paint.contains { $0.scale == 8 && abs($0.rect.y + $0.rect.height - 512) < 1 })
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return polls.count <= 16 ? old : plan
    }
    await model.update(
      deviceScale: 8, unrotatedWidth: page.width, visibleRect: Rect(x: 0, y: 448, width: 64, height: 65))
    #expect(polls.count > 16)
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { $0.scale == 8 && $0.rect.y + $0.rect.height > 512.5 })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// The engine cuts its tiles at the page's edge, bleed and all, so a
  /// tile of the last row shows where the page ends: one short of a full
  /// span and bleed below. Without bleed a page that ends on a row's edge
  /// leaves its last row whole, and nothing shows the end.
  @Test func aLastRowTileShowsWhereThePageEnds() {
    func tile(y: Double, height: Double) -> RenderTileSource {
      RenderTileSource(key: "t", scale: 8, rect: Rect(x: 0, y: y, width: 64.125, height: height), z: 0)
    }
    let heights = 512.0...513.6
    let inner = tile(y: 447.875, height: 64.25)
    let last = tile(y: 511.875, height: 1.125)
    #expect(TiledPageModel.pageBottom(in: [inner], tileSize: 512, bleedPx: 1, heights: heights) == nil)
    #expect(TiledPageModel.pageBottom(in: [inner, last], tileSize: 512, bleedPx: 1, heights: heights) == 513)
    let flush = tile(y: 447.875, height: 64.125)
    #expect(TiledPageModel.pageBottom(in: [flush], tileSize: 512, bleedPx: 1, heights: 511.2...512.8) == 512)
    let bare = tile(y: 448, height: 64)
    #expect(TiledPageModel.pageBottom(in: [bare], tileSize: 512, bleedPx: 0, heights: 511.2...512.8) == nil)
    #expect(TiledPageModel.pageBottom(in: [last], tileSize: 512, bleedPx: 1, heights: 400...420) == nil)
  }

  /// A whole-page demand past the engine's whole-page clamp gets tiles of
  /// the clamped level, and the update knows it: it settles on them rather
  /// than polling to its limit for a level that never comes.
  @Test func aClampedWholePageDemandSettlesOnTheClampedLevel() async throws {
    try await withModel { model, page in
      let polls = Counter()
      model.planReceived = { plan in
        polls.count += 1
        return plan
      }
      await model.update(deviceScale: 12, unrotatedWidth: page.width, visibleRect: nil)
      #expect(!model.tiles.isEmpty)
      // Five seconds of polls is about 150.
      #expect(polls.count < 60)
    }
  }

  /// A whole-page demand's level is clamped as the engine clamps it, so the
  /// page's whole-page tile count stays near 64: the widest level is the
  /// tile size times the square root of 64 times the page's width over its
  /// height, and a ladder takes its widest scale within that, else its
  /// smallest.
  @Test func theWholePageLevelFollowsTheEnginesClamp() {
    let exact = RenderTilesSettings()
    let shape: Double = (64 * 612 / 792.0).squareRoot()
    let widest: Double = (512 * shape).rounded(.down) / 612
    let widestSmall: Double = (256 * shape).rounded(.down) / 612
    #expect(TiledPageModel.tileLevel(deviceScale: 8, unrotatedWidth: 612, unrotatedHeight: 792, tiles: exact) == widest)
    #expect(TiledPageModel.tileLevel(deviceScale: 3, unrotatedWidth: 612, unrotatedHeight: 792, tiles: exact) == 3)
    var small = exact
    small.size = 256
    #expect(
      TiledPageModel.tileLevel(deviceScale: 8, unrotatedWidth: 612, unrotatedHeight: 792, tiles: small) == widestSmall)
    var ladder = exact
    ladder.quantize = .ladder(widths: [16, 2, 8, 4])
    #expect(TiledPageModel.tileLevel(deviceScale: 8, unrotatedWidth: 612, unrotatedHeight: 792, tiles: ladder) == 4)
    ladder.quantize = .ladder(widths: [16, 8])
    #expect(TiledPageModel.tileLevel(deviceScale: 12, unrotatedWidth: 612, unrotatedHeight: 792, tiles: ladder) == 8)
  }

  /// The engine re-plans a page's tiles when its pixels change before it
  /// tells anyone they did, so a poll already running for revision 1 can
  /// read tiles made after the change. They aren't revision 1's: the
  /// update's label drops, so a host shows them over no image until it
  /// updates for the revision that follows the change. The change here is
  /// a direct invalidation, the same engine path an annotation edit takes.
  @Test func tilesMadeAfterAnInvalidationDuringAPollLoseTheirRevision() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    let demand = try await render.viewDemand("invalidated-poll")
    let model = TiledPageModel(tilesOnly: render, demand: demand, page: page.page, after: nil)
    let visible = Rect(x: 0, y: 0, width: page.width / 4, height: page.height / 8)
    // Until the invalidation lands, each plan reads as changed, so the poll
    // keeps going.
    let invalidated = Flag()
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      guard !invalidated.isSet else { return plan }
      var plan = plan
      plan.stamp += "|poll\(polls.count)"
      return plan
    }
    let update = Task {
      await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible, revision: 1, over: 0)
    }
    try await expectObserved({ !model.tiles.isEmpty && model.revision == 1 }, equals: true) {}
    let first = Set(model.tiles.map(\.id))
    try await render.invalidate([page.page])
    invalidated.isSet = true
    await update.value
    let plan = try await demand.plan(page.page)
    #expect(!plan.paint.isEmpty && plan.paint.allSatisfy { !first.contains($0.key) })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    #expect(model.revision != 1)
    // The host's next update labels them again.
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible, revision: 2, over: 0)
    #expect(model.revision == 2)
    #expect(!model.tiles.isEmpty)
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

  /// The engine takes a ladder's rung from the demanded device width over
  /// the page's width, not from the scale, and compares it exactly: on a
  /// 612-point page, 7.2 device pixels a point demands 4406.400000000001
  /// pixels, which reads back as 7.200000000000001 and so takes the rung
  /// of 8, not the one of 7.2.
  @Test func theLadderRungFollowsTheDemandedWidth() {
    var ladder = RenderTilesSettings()
    ladder.quantize = .ladder(widths: [7.2, 8])
    #expect(7.2 * 612 / 612 > 7.2)
    #expect(TiledPageModel.tileLevel(deviceScale: 7.2, unrotatedWidth: 612, tiles: ladder) == 8)
    #expect(TiledPageModel.tileLevel(deviceScale: 7.2, unrotatedWidth: 600, tiles: ladder) == 7.2)
  }

  /// The same boundary on a real page: the update knows the engine paints
  /// the rung of 8 for a demand of 7.2 on the 612-point page, so it
  /// settles on those tiles rather than polling to its limit for tiles of
  /// 7.2 that never come.
  @Test func aDemandAtARungSettlesOnTheRungTheEnginePicks() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let page = try await viewer.pages(of: document)[0]
    #expect(page.width == 612)
    let render = try await viewer.render(for: document)
    try await render.updateSettings(
      RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(quantize: .ladder(widths: [7.2, 8])))))
    let demand = try await render.viewDemand("rung-boundary")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return plan
    }
    let painted = Flag()
    let visible = Rect(x: 0, y: 0, width: page.width / 4, height: page.height / 8)
    await model.update(deviceScale: 7.2, unrotatedWidth: page.width, visibleRect: visible) { painted.isSet = true }
    let plan = try await demand.plan(page.page)
    #expect(!plan.paint.isEmpty && plan.paint.allSatisfy { $0.scale == 8 })
    #expect(!model.tiles.isEmpty)
    #expect(painted.isSet)
    // Five seconds of polls is about 150.
    #expect(polls.count < 60)
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// Exact levels a pixel apart across the page are different levels: on
  /// a 512-point page the engine renders a demand of 4097 device pixels
  /// as tiles of 4097, not the 4096 it painted before, so while the new
  /// level's first tile is slow the old level's tiles neither settle the
  /// update nor report it painted.
  @Test func anAdjacentExactWidthKeepsTheUpdatePolling() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(squarePage(side: 512))
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: 512))))
    let demand = try await render.viewDemand("adjacent-exact-width")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    let visible = Rect(x: 0, y: 0, width: 128, height: 128)
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
    let old = try await demand.plan(page.page)
    #expect(!old.paint.isEmpty && old.paint.allSatisfy { $0.scale == 8 })
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return polls.count <= 16 ? old : plan
    }
    let paintedAt = Counter()
    await model.update(deviceScale: 4097.0 / 512, unrotatedWidth: page.width, visibleRect: visible) {
      paintedAt.count = polls.count
    }
    #expect(polls.count > 16)
    #expect(paintedAt.count > 16)
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { $0.scale == 4097.0 / 512 })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// The engine keys its plan by the visible rect rounded to whole
  /// points, so a pan of three eighths of a point can read back the plan
  /// of the rect before it, without the column of tiles the pan brought
  /// in, even with that column's tiles fetched by the prefetch ring. The
  /// update sends a rect grown out to whole points, whose key is its own,
  /// so it settles on the plan that covers it rather than polling to its
  /// limit.
  @Test func aSubPointPanReadsAPlanThatCoversIt() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(squarePage(side: 512))
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: 512))))
    let demand = try await render.viewDemand("sub-point-pan")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: Rect(x: 0, y: 0, width: 64, height: 64))
    let old = try await demand.plan(page.page)
    #expect(!old.paint.isEmpty && old.paint.allSatisfy { $0.rect.x + $0.rect.width < 65 })
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return plan
    }
    let painted = Flag()
    await model.update(
      deviceScale: 8, unrotatedWidth: page.width, visibleRect: Rect(x: 0.375, y: 0, width: 64, height: 64)
    ) { painted.isSet = true }
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { $0.rect.x > 63 })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    #expect(painted.isSet)
    // Five seconds of polls is about 150.
    #expect(polls.count < 60)
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// The engine keys a whole-page plan by the page's size rounded to
  /// whole points, so on a page 256.375 points wide a whole-page demand
  /// after a visible rect of the page's first 256 points would read back
  /// that rect's plan, without the last column of tiles, even with that
  /// column fetched by the prefetch ring. The update makes the engine plan
  /// the whole page afresh, so it settles on the plan that covers it
  /// rather than polling to its limit.
  @Test func aWholePageDemandAfterARectItsKeyMatchesCoversThePage() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig()))
    try await viewer.start()
    let document = try await viewer.open(onePage(width: 256.375, height: 128))
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: 512))))
    let demand = try await render.viewDemand("whole-page-after-rect")
    let model = TiledPageModel(render: render, demand: demand, page: page.page)
    let visible = Rect(x: 0, y: 0, width: 256, height: 128)
    // The second update queues the prefetch ring, the first's tiles all
    // fetched.
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: visible)
    let old = try await demand.plan(page.page)
    #expect(!old.paint.isEmpty && old.paint.allSatisfy { $0.rect.x + $0.rect.width < 256.2 })
    let polls = Counter()
    model.planReceived = { plan in
      polls.count += 1
      return plan
    }
    let painted = Flag()
    await model.update(deviceScale: 8, unrotatedWidth: page.width, visibleRect: nil) { painted.isSet = true }
    let plan = try await demand.plan(page.page)
    #expect(plan.paint.contains { $0.rect.x + $0.rect.width > 256.3 })
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    #expect(painted.isSet)
    // Five seconds of polls is about 150.
    #expect(polls.count < 60)
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
  }

  /// Only a whole-page demand after a rect the engine would key as the
  /// page goes by way of that rect a point wider, at the rect's level.
  @Test func aWholePageDemandDetoursOnlyPastARectWithThePagesKey() {
    let whole = RenderPageViewDemand(desiredDeviceWidth: 4000, visibleRect: nil)
    let corner = RenderPageViewDemand(desiredDeviceWidth: 2051, visibleRect: Rect(x: 0, y: 0, width: 256, height: 128))
    #expect(
      TiledPageModel.wholePageDetour(from: corner, to: whole, unrotatedWidth: 256.375)
        == RenderPageViewDemand(desiredDeviceWidth: 2051, visibleRect: Rect(x: 0, y: 0, width: 257, height: 128)))
    #expect(TiledPageModel.wholePageDetour(from: corner, to: whole, unrotatedWidth: 256.5) == nil)
    #expect(TiledPageModel.wholePageDetour(from: corner, to: corner, unrotatedWidth: 256.375) == nil)
    #expect(TiledPageModel.wholePageDetour(from: whole, to: whole, unrotatedWidth: 256.375) == nil)
    #expect(TiledPageModel.wholePageDetour(from: nil, to: whole, unrotatedWidth: 256.375) == nil)
    let shifted = RenderPageViewDemand(desiredDeviceWidth: 2051, visibleRect: Rect(x: 1, y: 0, width: 256, height: 128))
    #expect(TiledPageModel.wholePageDetour(from: shifted, to: whole, unrotatedWidth: 256.375) == nil)
  }

  /// A demand's visible rect grows out to whole points, as the engine
  /// keys its plan, and a page built but off screen keeps its rect empty.
  @Test func theDemandedRectGrowsOutToWholePoints() {
    #expect(
      TiledPageModel.demandRect(Rect(x: 0.375, y: 10.5, width: 64, height: 20.25))
        == Rect(x: 0, y: 10, width: 65, height: 21))
    let whole = Rect(x: 0, y: 0, width: 64, height: 64)
    #expect(TiledPageModel.demandRect(whole) == whole)
    let offscreen = Rect(x: 10.5, y: 3.25, width: 0, height: 8)
    #expect(TiledPageModel.demandRect(offscreen) == offscreen)
    #expect(TiledPageModel.demandRect(nil) == nil)
  }

  /// The engine's tile cache can evict a tile the host acknowledged:
  /// `tileDisplayed` doesn't pin it. On a 512-point square page under a
  /// 4096-pixel whole-page budget, a 16-point viewport at 16x lies inside
  /// one 512-pixel tile. Two 4096 by 4096 whole-page images of the same
  /// page fill the 128 MiB cache between them and evict every tile, the
  /// older entries. A 1-point pan inside the tile re-plans: the engine
  /// finds the tile's entry still there, so it doesn't fetch it, then finds
  /// its pixels gone and drops it, with nothing in flight, so the plan
  /// shows nothing. The update declares the same demand again, which
  /// fetches the tile, so it returns with the viewport covered and reports
  /// it painted, well within the poll limit.
  @Test func anAcknowledgedTileTheCacheEvictsIsFetchedAgain() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(fullPage: RenderFullPageOptions(maxWidth: 4096))))
    try await viewer.start()
    let document = try await viewer.open(squarePage(side: 512))
    let page = try await viewer.pages(of: document)[0]
    let render = try await viewer.render(for: document)
    try await render.updateSettings(RenderSettingsPatch(tiles: .on(options: RenderTilesOptions(size: 512))))
    let demand = try await render.viewDemand("evicted-acknowledged-tile")
    let model = TiledPageModel(tilesOnly: render, demand: demand, page: page.page, after: nil)
    await model.update(deviceScale: 16, unrotatedWidth: page.width, visibleRect: Rect(x: 0, y: 0, width: 16, height: 16))
    #expect(!model.tiles.isEmpty)
    let shown = try await demand.plan(page.page)
    for tile in model.tiles { await model.tileDisplayed(tile.id) }
    // The acknowledgment re-plans the page a frame later, which reads the
    // tile's pixels and so freshens it in the cache: wait for that, so the
    // tile is older than both images.
    let clock = ContinuousClock()
    let replanned = clock.now + .seconds(5)
    while try await demand.plan(page.page).stamp == shown.stamp, clock.now < replanned {
      try await Task.sleep(for: .milliseconds(5))
    }
    #expect(try await demand.plan(page.page).stamp != shown.stamp)
    let withAnnotations = try await render.sourceKey(page.page, scale: 8, includeAnnotations: .always)
    let withoutAnnotations = try await render.sourceKey(page.page, scale: 8, includeAnnotations: .never)
    #expect(withAnnotations != withoutAnnotations)
    for inclusion in [ContentInclusion.always, .never] {
      let image = try await render.renderSource(page.page, scale: 8, includeAnnotations: inclusion).image
      #expect(image.width == 4096 && image.height == 4096)
    }
    let evicted = try await demand.plan(page.page)
    #expect(evicted.engaged)
    let dropped = Flag()
    model.planReceived = { plan in
      if plan.paint.isEmpty { dropped.isSet = true }
      return plan
    }
    let painted = Flag()
    let start = clock.now
    await model.update(
      deviceScale: 16, unrotatedWidth: page.width, visibleRect: Rect(x: 1, y: 0, width: 16, height: 16)
    ) {
      painted.isSet = true
    }
    #expect(dropped.isSet)
    #expect(clock.now - start < TiledPageModel.pollLimit)
    #expect(painted.isSet)
    #expect(TiledPageModel.covers(
      Rect(x: 1, y: 0, width: 16, height: 16), with: model.tiles.map(\.rect), slack: 0))
    let plan = try await demand.plan(page.page)
    #expect(plan.fetching.isEmpty)
    #expect(Set(model.tiles.map(\.id)) == Set(plan.paint.map(\.key)))
    await model.release()
    try await demand.dispose()
    try await viewer.destroy()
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

/// A page and two exact whole-page levels a device pixel apart, `from`
/// and `to` device pixels wide, under tiles `tileSize` pixels a side with
/// `bleedPx` of bleed and a whole-page budget `wholePageWidth` pixels wide,
/// the engine's defaults where `nil`.
struct AdjacentLevels: Sendable, CustomTestStringConvertible {
  var width: Double
  var height: Double
  var tileSize: Double
  var bleedPx: Double?
  var wholePageWidth: Double?
  var from: Double
  var to: Double

  var testDescription: String { "\(width)x\(height) pt, \(from) to \(to) px" }
}

/// A count a main-actor closure keeps.
@MainActor
private final class Counter {
  var count = 0
}

/// A flag a main-actor closure reads.
@MainActor
private final class Flag {
  var isSet = false
}

/// A one-page PDF whose page is `side` points square.
private func squarePage(side: Double) throws -> Data {
  try onePage(width: side, height: side)
}

/// A one-page PDF whose page is `width` by `height` points.
private func onePage(width: Double, height: Double) throws -> Data {
  let side = min(width, height)
  let data = NSMutableData()
  var box = CGRect(x: 0, y: 0, width: width, height: height)
  let consumer = try #require(CGDataConsumer(data: data as CFMutableData))
  let context = try #require(CGContext(consumer: consumer, mediaBox: &box, nil))
  context.beginPDFPage(nil)
  context.setFillColor(gray: 0.5, alpha: 1)
  context.fill(CGRect(x: side / 4, y: side / 4, width: side / 2, height: side / 2))
  context.endPDFPage()
  context.closePDF()
  return data as Data
}
