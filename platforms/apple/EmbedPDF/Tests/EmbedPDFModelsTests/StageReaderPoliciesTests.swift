import CoreGraphics
import CustomDump
import EmbedPDF
@_spi(Testing) import EmbedPDFModels
import Foundation
import Testing

/// The pure parts of the reader's double-tap zoom policy and current-page
/// rule.
@Suite
struct StageReaderPolicyRuleTests {
  @Test
  func aToggleGoesToTheSecondLevelFromNearTheFirstAndToTheFirstOtherwise() {
    let toggle = StageReaderModel.DoubleTapZoom.toggle(1, 2)
    expectNoDifference(toggle.target(from: 1), 2)
    // Within the ±10% band around the first level.
    expectNoDifference(toggle.target(from: 0.95), 2)
    expectNoDifference(toggle.target(from: 1.09), 2)
    // Outside it, back to the first level.
    expectNoDifference(toggle.target(from: 2), 1)
    expectNoDifference(toggle.target(from: 1.1), 1)
    expectNoDifference(toggle.target(from: 0.5), 1)
    expectNoDifference(toggle.target(from: 3), 1)
  }

  @Test
  func betweenCloseLevelsAToggleLeavesTheNearerOne() {
    // The two bands overlap, so a zoom can sit in both; it goes to the level
    // it is not nearer to.
    let close = StageReaderModel.DoubleTapZoom.toggle(1, 1.05)
    expectNoDifference(close.target(from: 1), 1.05)
    expectNoDifference(close.target(from: 1.05), 1)
    expectNoDifference(close.target(from: 1.04), 1)
    expectNoDifference(close.target(from: 1.01), 1.05)
    // Outside both bands, back to the first level.
    expectNoDifference(close.target(from: 1.2), 1)
    // The order of the levels does not change which is nearer.
    let reversed = StageReaderModel.DoubleTapZoom.toggle(1.05, 1)
    expectNoDifference(reversed.target(from: 1), 1.05)
    expectNoDifference(reversed.target(from: 1.05), 1)
    // Equal levels always go to that level.
    expectNoDifference(StageReaderModel.DoubleTapZoom.toggle(2, 2).target(from: 2), 2)
  }

  @Test
  func onlyAToggleHasATarget() {
    #expect(StageReaderModel.DoubleTapZoom.stage.target(from: 1) == nil)
    #expect(StageReaderModel.DoubleTapZoom.off.target(from: 1) == nil)
  }

  let viewport = CGSize(width: 400, height: 800)

  /// A page whose footprint on screen is the given rect.
  func page(_ index: UInt32, x: Double = 0, y: Double, width: Double = 400, height: Double) -> StageVisiblePage {
    StageVisiblePage(
      page: PageRef(pageObjectNumber: index + 1), pageIndex: index, x: x, y: y, width: width, height: height,
      rotation: 0, contentScale: 1, screenX: x, screenY: y,
      transform: StagePageTransform(
        rotation: 0, viewWidth: width, viewHeight: height, contentWidth: width, contentHeight: height,
        deviceWidth: width, deviceHeight: height, renderScale: 1, viewScale: 1, baseScale: 1, zoom: 1),
      visibleRect: Rect(x: 0, y: 0, width: width, height: height))
  }

  @Test
  func theFractionRuleTakesThePageUnderTheLine() {
    let rule = StageReaderModel.CurrentPageRule.viewportFraction(0.25)
    // The line is at 200.
    let pages = [page(3, y: -300, height: 450), page(4, y: 160, height: 600)]
    expectNoDifference(rule.pageIndex(in: pages, viewportSize: viewport), 4)
    let higher = [page(3, y: -200, height: 450), page(4, y: 260, height: 600)]
    expectNoDifference(rule.pageIndex(in: higher, viewportSize: viewport), 3)
  }

  @Test
  func inAGapTheFractionRuleTakesTheNearestPageAbove() {
    let rule = StageReaderModel.CurrentPageRule.viewportFraction(0.25)
    let pages = [page(3, y: -300, height: 490), page(4, y: 210, height: 600)]
    expectNoDifference(rule.pageIndex(in: pages, viewportSize: viewport), 3)
  }

  @Test
  func withNoPageAboveTheLineTheFractionRuleTakesTheNearestPageBelow() {
    let rule = StageReaderModel.CurrentPageRule.viewportFraction(0.25)
    let pages = [page(0, y: 300, height: 400), page(1, y: 710, height: 400)]
    expectNoDifference(rule.pageIndex(in: pages, viewportSize: viewport), 0)
  }

  @Test
  func acrossARowTheFractionRuleTakesThePageShowingMostOfTheLine() {
    let rule = StageReaderModel.CurrentPageRule.viewportFraction(0.25)
    // A spread shown whole: both pages show the same stretch, so the lower
    // display index wins.
    let spread = [page(5, x: 0, y: 0, width: 200, height: 300), page(6, x: 200, y: 0, width: 200, height: 300)]
    expectNoDifference(rule.pageIndex(in: spread, viewportSize: viewport), 5)
    // A horizontal strip: the page with more of its width on screen wins.
    let strip = [page(2, x: -300, y: 0, width: 400, height: 800), page(3, x: 110, y: 0, width: 400, height: 800)]
    expectNoDifference(rule.pageIndex(in: strip, viewportSize: viewport), 3)
  }

  @Test
  func theFractionRuleSkipsASpreadPageThatIsOffScreen() {
    let rule = StageReaderModel.CurrentPageRule.viewportFraction(0.25)
    // A spread panned so its tall left page sits wholly left of the view.
    // The stage still lists it, as it lists every page of a visible spread,
    // and it crosses the line; the short right page ends above the line.
    let spread = [page(5, x: -400, y: 0, width: 400, height: 800), page(6, x: 0, y: 0, width: 400, height: 150)]
    expectNoDifference(rule.pageIndex(in: spread, viewportSize: viewport), 6)
    // A page that only touches the view's edge is off screen too.
    let touching = [page(5, x: -400, y: 0, width: 400, height: 800), page(6, x: 0, y: 250, width: 400, height: 150)]
    expectNoDifference(rule.pageIndex(in: touching, viewportSize: viewport), 6)
    // With nothing on screen, the stage's page stands.
    let gone = [page(5, x: -400, y: 0, width: 400, height: 800)]
    #expect(rule.pageIndex(in: gone, viewportSize: viewport) == nil)
  }

  @Test
  func theFractionIsClampedToTheViewport() {
    let pages = [page(0, y: -100, height: 500), page(1, y: 410, height: 500)]
    expectNoDifference(
      StageReaderModel.CurrentPageRule.viewportFraction(-1).pageIndex(in: pages, viewportSize: viewport), 0)
    expectNoDifference(
      StageReaderModel.CurrentPageRule.viewportFraction(2).pageIndex(in: pages, viewportSize: viewport), 1)
    expectNoDifference(
      StageReaderModel.CurrentPageRule.viewportFraction(.nan).pageIndex(in: pages, viewportSize: viewport), 0)
  }

  @Test
  func theStageRuleAndAnEmptyViewHaveNoAnswerOfTheirOwn() {
    let pages = [page(0, y: 0, height: 500)]
    #expect(StageReaderModel.CurrentPageRule.stage.pageIndex(in: pages, viewportSize: viewport) == nil)
    #expect(StageReaderModel.CurrentPageRule.viewportFraction(0.25).pageIndex(in: [], viewportSize: viewport) == nil)
    #expect(
      StageReaderModel.CurrentPageRule.viewportFraction(0.25).pageIndex(in: pages, viewportSize: .zero) == nil)
  }
}

/// A `StageReaderModel` over `report.pdf` with each double-tap zoom policy
/// and current-page rule.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct StageReaderPoliciesTests {
  let size = CGSize(width: 390, height: 844)
  let center = CGPoint(x: 195, y: 422)

  func reader() async throws -> (PDFViewer, StageReaderModel, Task<Void, Never>) {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let task = Task { await model.task() }
    await model.sizeChanged(size, displayScale: 3)
    try await expectObserved({ !model.visiblePages.isEmpty }, equals: true) {}
    return (viewer, model, task)
  }

  func close(_ viewer: PDFViewer, _ task: Task<Void, Never>) async throws {
    task.cancel()
    await task.value
    try await viewer.destroy()
  }

  /// Waits for any zoom animation to stop, then for the model to see it.
  func settle(_ model: StageReaderModel) async throws {
    while try await model.stage.isMoving() { try await Task.sleep(for: .milliseconds(20)) }
    try await expectObserved({ model.isZooming }, equals: false) {}
  }

  @Test
  func theStagePolicyIsTheDefaultAndStepsTheStagesLadder() async throws {
    let (viewer, model, task) = try await reader()
    expectNoDifference(model.doubleTapZoom, .stage)
    let before = try await model.stage.camera().zoom
    await model.doubleTapped(at: center)
    try await settle(model)
    // At this width automatic is fit width, so the ladder's next rung is 2.5
    // times automatic.
    let after = try await model.stage.camera().zoom
    #expect(abs(after - before * 2.5) < 0.001)
    try await close(viewer, task)
  }

  @Test
  func aToggleGoesBetweenItsTwoLevelsAroundTheTappedPoint() async throws {
    let (viewer, model, task) = try await reader()
    model.doubleTapZoom = .toggle(1, 2)
    let point = CGPoint(x: 120, y: 300)
    let world = try await model.stage.viewportToWorld(Point(x: point.x, y: point.y))

    // Away from 1, so the first tap goes to 1.
    #expect(try await abs(model.stage.camera().zoom - 1) > 0.1)
    for expected in [1.0, 2, 1] {
      await model.doubleTapped(at: point)
      try await settle(model)
      let zoom = try await model.stage.camera().zoom
      #expect(abs(zoom - expected) < 0.0001, "zoom \(zoom), expected \(expected)")
      expectNoDifference(model.camera?.zoom, zoom)
      let under = try await model.stage.viewportToWorld(Point(x: point.x, y: point.y))
      #expect(abs(under.x - world.x) < 0.01 && abs(under.y - world.y) < 0.01, "\(under) vs \(world)")
    }
    #expect(model.error == nil)
    try await close(viewer, task)
  }

  /// A second tap that arrives while the first is between its zoom read and
  /// its zoom write must read the zoom the first one wrote, so two quick
  /// taps from the first level go there and back.
  @Test
  func overlappingTogglesEachReadTheZoomTheOneBeforeWrote() async throws {
    let (viewer, model, task) = try await reader()
    model.doubleTapZoom = .toggle(1, 2)
    await model.doubleTapped(at: center)
    try await settle(model)
    #expect(try await abs(model.stage.camera().zoom - 1) < 0.0001)

    let (reached, reach) = AsyncStream<Void>.makeStream()
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    var reads = 0
    model.toggleZoomRead = {
      reads += 1
      guard reads == 1 else { return }
      reach.yield(())
      for await _ in gate { break }
    }
    let first = Task { await model.doubleTapped(at: self.center) }
    for await _ in reached { break }
    let (queued, queue) = AsyncStream<Void>.makeStream()
    model.toggleQueued = { queue.yield(()) }
    let second = Task { await model.doubleTapped(at: self.center) }
    // The second tap's read and write are queued behind the first's. Were
    // they free to run, the read would reach the stage before the first
    // tap's write, which waits for the gate.
    for await _ in queued { break }
    expectNoDifference(reads, 1)
    open.yield(())
    open.finish()
    await first.value
    await second.value
    try await settle(model)
    expectNoDifference(reads, 2)
    let zoom = try await model.stage.camera().zoom
    #expect(abs(zoom - 1) < 0.0001, "zoom \(zoom)")
    #expect(model.error == nil)
    try await close(viewer, task)
  }

  @Test
  func theOffPolicyLeavesTheCameraAlone() async throws {
    let (viewer, model, task) = try await reader()
    model.doubleTapZoom = .off
    let camera = try await model.stage.camera()
    await model.doubleTapped(at: center)
    #expect(!model.isZooming)
    #expect(try await !model.stage.isMoving())
    let after = try await model.stage.camera()
    expectNoDifference(after, camera)
    expectNoDifference(model.camera, camera)
    try await close(viewer, task)
  }

  /// Drags until page 1's top sits at 35% of the viewport: page 1 fills
  /// most of the view, and the top quarter still shows page 0.
  func scrollPageOneToAThirdDown(_ model: StageReaderModel) async throws {
    let one = try #require(model.visiblePages.first { $0.pageIndex == 1 })
    let target = size.height * 0.35
    await model.dragChanged(translation: CGSize(width: 0, height: 0))
    await model.dragChanged(translation: CGSize(width: 0, height: target - one.screenY))
    await model.dragEnded(velocity: .zero)
    let moved = try #require(model.visiblePages.first { $0.pageIndex == 1 })
    #expect(abs(moved.screenY - target) < 1)
  }

  @Test
  func theFractionRuleReportsThePageUnderTheLineWhereTheStageSaysAnother() async throws {
    let (viewer, model, task) = try await reader()
    expectNoDifference(model.currentPageRule, .stage)
    model.currentPageRule = .viewportFraction(0.25)
    try await scrollPageOneToAThirdDown(model)
    let stagePage = try await model.stage.currentPageIndex()
    expectNoDifference(stagePage, 1)
    expectNoDifference(model.pageIndex, 0)
    try await close(viewer, task)
  }

  @Test
  func changingTheRuleUpdatesThePageWithoutAScroll() async throws {
    let (viewer, model, task) = try await reader()
    try await scrollPageOneToAThirdDown(model)
    expectNoDifference(model.pageIndex, 1)
    let camera = model.camera
    model.currentPageRule = .viewportFraction(0.25)
    expectNoDifference(model.pageIndex, 0)
    model.currentPageRule = .stage
    expectNoDifference(model.pageIndex, 1)
    expectNoDifference(model.camera, camera)
    try await close(viewer, task)
  }

  /// The stage moves while no ``StageReaderModel/task()`` runs, so no page
  /// event reaches the model, and the next run starts without a resize.
  @Test
  func aRestartedRunReadsTheStagesPageAfterNavigationItMissed() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let first = Task { await model.task() }
    await model.sizeChanged(size, displayScale: 3)
    try await expectObserved({ !model.visiblePages.isEmpty }, equals: true) {}
    try await scrollPageOneToAThirdDown(model)
    expectNoDifference(model.pageIndex, 1)
    model.currentPageRule = .viewportFraction(0.25)
    expectNoDifference(model.pageIndex, 0)
    first.cancel()
    await first.value

    let pages = try await viewer.pages(of: document)
    #expect(pages.count > 2)
    let last = try #require(pages.last)
    try await model.stage.goToPage(last.page, options: StageGoToOptions(behavior: .instant))
    let stagePage = try await model.stage.currentPageIndex()
    expectNoDifference(stagePage, pages.count - 1)

    let second = Task { await model.task() }
    try await expectObserved({ model.visiblePages.contains { $0.page == last.page } }, equals: true) {}
    model.currentPageRule = .stage
    expectNoDifference(model.pageIndex, pages.count - 1)
    try await close(viewer, second)
  }
}
