import CustomDump
import EmbedPDF
@testable import EmbedPDFModels
@testable import EmbedPDFUI
import Foundation
import Observation
import SwiftUI
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct StageReaderModelTests {
  @Test func rustInvalidationRefreshesOnlyItsPagesWithoutMovingTheCamera() async throws {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let pages = try await viewer.pages(of: document)
    let stage = try await viewer.stage(for: document)
    let render = try await viewer.render(for: document)
    try await stage.setViewportSize(Size(width: 800, height: 600))
    let model = StageReaderModel(stage: stage, render: render)
    let observing = Task { await model.task() }
    defer { observing.cancel() }
    try await expectObserved({ !model.visiblePages.isEmpty }, equals: true) {}
    let before = model.renderRevision(for: pages[0].page)
    let other = model.renderRevision(for: pages[1].page)
    let camera = try await stage.camera()
    try await expectObserved({ model.renderRevision(for: pages[0].page) > before }, equals: true) {
      try await render.invalidate([pages[0].page], scope: .annotations)
    }
    expectNoDifference(model.renderRevision(for: pages[1].page), other)
    let after = try await stage.camera()
    expectNoDifference(after, camera)
    try await viewer.destroy()
    await observing.value
  }

  func model() async throws -> (StageReaderModel, Task<Void, Never>) {
    let viewer = try PDFViewer(ViewerConfig(render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let url = try #require(Bundle.module.url(forResource: "report", withExtension: "pdf", subdirectory: "Fixtures"))
    let document = try await viewer.open(try Data(contentsOf: url))
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    let task = Task { await model.task() }
    return (model, task)
  }

  /// Whether `condition` holds within ten seconds, polled, for state that
  /// isn't observable or a wait that must not hang the suite.
  func eventually(_ condition: @MainActor () -> Bool) async throws -> Bool {
    let deadline = ContinuousClock.now + .seconds(10)
    while !condition() {
      guard ContinuousClock.now < deadline else { return false }
      try await Task.sleep(for: .milliseconds(20))
    }
    return true
  }

  @Test func sizingShowsPages() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    #expect(!model.visiblePages.isEmpty)
    expectNoDifference(model.pageIndex, 0)
  }

  @Test func draggingScrollsAndUpdatesTheVisiblePages() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let before = model.camera
    await model.dragChanged(translation: CGSize(width: 0, height: -400))
    await model.dragEnded(velocity: .zero)
    #expect(model.camera != before)
  }

  /// A drag sample does not read the camera back itself: the stage's camera
  /// event brings it, with the pages it now shows.
  @Test func aDragSampleReachesTheModelThroughTheStageEvents() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let before = model.visiblePages
    await model.dragChanged(translation: CGSize(width: 0, height: -400))
    let camera = try await model.stage.camera()
    let pages = try await model.stage.visiblePages()
    #expect(pages != before)
    try await expectObserved({ model.camera }, equals: camera) {}
    try await expectObserved({ model.visiblePages }, equals: pages) {}
    await model.dragEnded(velocity: .zero)
  }

  @Test func resizingKeepsTheCurrentPage() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    for _ in 0..<12 {
      await model.dragChanged(translation: CGSize(width: 0, height: -800))
      await model.dragEnded(velocity: .zero)
    }
    let page = model.pageIndex
    #expect(page > 0)
    await model.sizeChanged(CGSize(width: 844, height: 390), displayScale: 3)
    expectNoDifference(model.pageIndex, page)
    #expect(!model.visiblePages.isEmpty)
  }

  /// SwiftUI delivers a tap's change and end back to back, each in its own
  /// task. The gesture bracket must still open before it closes, or the
  /// stage keeps an elastic overscroll it never springs back from.
  @Test func backToBackGestureCallsKeepTheBracketOrdered() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let resting = try await model.stage.camera()
    for _ in 0..<20 {
      let change = Task { await model.dragChanged(translation: CGSize(width: 0, height: 300)) }
      let end = Task { await model.dragEnded(velocity: .zero) }
      await change.value
      await end.value
    }
    // The host clock runs frames, so the spring-back after the last end
    // animates. Wait for the motion to stop, bounded so a bracket that never
    // closes still fails.
    let deadline = ContinuousClock.now + .seconds(20)
    while try await model.stage.isMoving(), ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(50))
    }
    let camera = try await model.stage.camera()
    expectNoDifference(camera, resting)
  }

  /// Until the reader draws tiles, a deep zoom would render each page whole
  /// at the zoomed scale: 7200 by 9600 pixels for a 600-point page at zoom 4
  /// on a 3x screen. The scale it renders at is capped by pixel count.
  @Test func aDeepZoomRendersAtACappedScale() {
    let capped = StageReaderModel.renderScale(12, contentWidth: 600, contentHeight: 800)
    #expect(capped < 12)
    #expect(600 * capped * 800 * capped <= StageReaderModel.maxPagePixels * 1.000001)
  }

  /// While zooming, under the cap, the page renders at the stage's scale
  /// rounded up to a width band, so a pinch within one band keeps the render
  /// it has.
  @Test func whileZoomingTheRenderScaleRoundsUpToAWidthBand() {
    let scale = StageReaderModel.renderScale(2, contentWidth: 600, contentHeight: 800, zooming: true)
    expectNoDifference(scale, PageRenderResolution.bandedScale(2, pageWidth: 600))
    expectNoDifference(
      StageReaderModel.renderScale(2.1, contentWidth: 600, contentHeight: 800, zooming: true), scale)
    #expect(scale >= 2.1)
  }

  /// Otherwise the page renders at the stage's scale itself: a 612-point
  /// page at 2 is 1224 pixels wide, not the 1280 of its band.
  @Test func atRestTheRenderScaleIsTheStageScale() {
    expectNoDifference(StageReaderModel.renderScale(2, contentWidth: 612, contentHeight: 792), 2)
    expectNoDifference(StageReaderModel.renderScale(2.05, contentWidth: 612, contentHeight: 792), 2.05)
    let zooming = StageReaderModel.renderScale(2, contentWidth: 612, contentHeight: 792, zooming: true)
    expectNoDifference((zooming * 612).rounded(), 1280)
    // The cap holds either way.
    expectNoDifference(
      StageReaderModel.renderScale(12, contentWidth: 600, contentHeight: 800),
      StageReaderModel.renderScale(12, contentWidth: 600, contentHeight: 800, zooming: true))
  }

  /// The scale each visible page renders at, as `StageReaderView` asks for it.
  func renderScales(_ model: StageReaderModel) -> [Double] {
    model.visiblePages.map { StageReaderModel.renderScale(for: $0, zooming: model.isZooming) }
  }

  /// A pan, a fling and a tap (a zero-distance drag) change no scale, so the
  /// reader never zooms and every page keeps its at-rest render scale: the
  /// view starts no new render for them.
  @Test func aDragWithNoZoomKeepsTheRestingRenderScale() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let resting = renderScales(model)
    #expect(!resting.isEmpty)
    // `isZooming` is written only when it changes, so any write is a zoom.
    let written = Written()
    withObservationTracking { _ = model.isZooming } onChange: { written.set() }
    // A tap.
    await model.dragChanged(translation: .zero)
    await model.dragEnded(velocity: .zero)
    expectNoDifference(renderScales(model), resting)
    // A pan, then a fling.
    for step in 1...5 {
      await model.dragChanged(translation: CGSize(width: 0, height: -40 * Double(step)))
      #expect(!model.isZooming)
    }
    await model.dragEnded(velocity: CGSize(width: 0, height: -1500))
    let deadline = ContinuousClock.now + .seconds(20)
    while try await model.stage.isMoving(), ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(50))
    }
    #expect(!written.value, "a drag made the reader zoom")
    #expect(!model.isZooming)
    // Same zoom, other pages: each still renders at its own at-rest scale.
    for page in model.visiblePages {
      expectNoDifference(
        StageReaderModel.renderScale(for: page, zooming: model.isZooming),
        StageReaderModel.renderScale(for: page))
    }
  }

  /// A pinch zooms from its first change until its end and any animation
  /// after it settle.
  @Test func aPinchZoomsUntilItSettles() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    #expect(!model.isZooming)
    model.magnifyChanged(1.2, at: CGPoint(x: 195, y: 422))
    #expect(model.isZooming)
    try await expectObserved({ model.isZooming }, equals: false) {
      await model.magnifyEnded()
    }
  }

  /// A pinch SwiftUI cancels without calling its end: the model's cancel
  /// ends the zoom, and the next pinch zooms by its own magnification, not
  /// by its ratio to where the dropped one stopped.
  @Test func aCancelledPinchSettlesAndTheNextStartsFresh() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let center = CGPoint(x: 195, y: 422)
    model.magnifyChanged(1.5, at: center)
    #expect(model.isZooming)
    try await expectObserved({ model.isZooming }, equals: false) {
      await model.magnifyCancelled()
    }
    let dropped = try await model.stage.camera().zoom
    model.magnifyChanged(1.2, at: center)
    let next = try await model.stage.camera().zoom
    #expect(abs(next / dropped - 1.2) < 0.01, "zoomed by \(next / dropped)")
    try await expectObserved({ model.isZooming }, equals: false) {
      await model.magnifyEnded()
    }
  }

  /// A pinch still open when `task()` ends, as when the view goes away mid
  /// pinch, does not hold the zoom: the next run settles it, and the next
  /// pinch starts fresh.
  @Test func aPinchOpenWhenTheTaskEndsDoesNotOutliveIt() async throws {
    let (model, task) = try await model()
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let center = CGPoint(x: 195, y: 422)
    model.magnifyChanged(1.5, at: center)
    task.cancel()
    await task.value
    let next = Task { await model.task() }
    defer { next.cancel() }
    try await expectObserved({ model.isZooming }, equals: false) {}
    let dropped = try await model.stage.camera().zoom
    model.magnifyChanged(1.2, at: center)
    let zoomed = try await model.stage.camera().zoom
    #expect(abs(zoomed / dropped - 1.2) < 0.01, "zoomed by \(zoomed / dropped)")
  }

  /// A view rebuilt mid pinch starts its new `task()` before the old one
  /// returns, so no run ends with none left. The pinch belongs to the view
  /// that went away: the new run lets go of it, so the zoom settles and the
  /// next pinch starts fresh.
  @Test func aPinchOpenWhenAnotherRunStartsDoesNotOutliveTheOldRun() async throws {
    let (model, old) = try await model()
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    // The surface id isn't observable; poll it.
    #expect(try await eventually { model.tileSurfaceID != nil })
    let oldSurface = model.tileSurfaceID
    let center = CGPoint(x: 195, y: 422)
    model.magnifyChanged(1.5, at: center)
    #expect(model.isZooming)
    let new = Task { await model.task() }
    defer { new.cancel() }
    // The new run has started once its surface is the newest.
    #expect(try await eventually { model.tileSurfaceID != oldSurface })
    old.cancel()
    await old.value
    #expect(try await eventually { !model.isZooming })
    let dropped = try await model.stage.camera().zoom
    model.magnifyChanged(1.2, at: center)
    let zoomed = try await model.stage.camera().zoom
    #expect(abs(zoomed / dropped - 1.2) < 0.01, "zoomed by \(zoomed / dropped)")
  }

  /// A double tap's zoom animation zooms until the stage settles.
  @Test func aDoubleTapZoomsUntilItSettles() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await expectObserved({ model.isZooming }, equals: false) {
      await model.doubleTapped(at: CGPoint(x: 195, y: 422))
    }
    #expect(try await !model.stage.isMoving())
  }

  /// A refresh that runs while a double tap's stage call is still on its way
  /// reads the stage before the zoom starts and finds it still. That read
  /// must not end the zoom the tap then starts.
  @Test func aRefreshAheadOfTheDoubleTapDoesNotEndItsZoom() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    let size = CGSize(width: 390, height: 844)
    await model.sizeChanged(size, displayScale: 3)
    let (reached, reach) = AsyncStream<Void>.makeStream()
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    model.zoomStartReached = {
      reach.yield(())
      for await _ in gate { break }
    }
    let tap = Task { await model.doubleTapped(at: CGPoint(x: 195, y: 422)) }
    for await _ in reached { break }
    #expect(try await !model.stage.isMoving())
    // Ends in a refresh, which reads the still stage.
    await model.sizeChanged(size, displayScale: 3)
    open.yield(())
    open.finish()
    await tap.value
    #expect(try await model.stage.isMoving())
    #expect(model.isZooming)
    try await expectObserved({ model.isZooming }, equals: false) {}
    #expect(try await !model.stage.isMoving())
  }

  /// A refresh that began before a double tap, with no zoom start in flight,
  /// reads the still stage. If that read lands only after the tap has started
  /// its zoom, it must not end that zoom.
  @Test func aReadTakenBeforeTheDoubleTapDoesNotEndItsZoom() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let (reached, reach) = AsyncStream<Void>.makeStream()
    let (gate, open) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
    var held = false
    model.zoomReadReturned = {
      guard !held else { return }
      held = true
      reach.yield(())
      for await _ in gate { break }
    }
    // A pinch starts no motion, so its end's refresh reads the still stage
    // and is held there.
    model.magnifyChanged(1.2, at: CGPoint(x: 195, y: 422))
    let pinch = Task { await model.magnifyEnded() }
    for await _ in reached { break }
    // The held read saw a still stage. If it had seen motion, applying it
    // late would be harmless and this test would not cover the epoch check.
    #expect(try await !model.stage.isMoving())
    await model.doubleTapped(at: CGPoint(x: 195, y: 422))
    #expect(try await model.stage.isMoving())
    #expect(model.isZooming)
    // The held read must leave `isZooming` alone. This relies on the 240 ms
    // tween outlasting the hops from the tap's return to here.
    let ended = await observationFires({ model.isZooming }) {
      open.yield(())
      open.finish()
      await pinch.value
    }
    #expect(!ended, "a read taken before the double tap ended its zoom")
    #expect(model.isZooming)
    try await expectObserved({ model.isZooming }, equals: false) {}
    #expect(try await !model.stage.isMoving())
  }

  /// A double tap while a pinch is open starts a zoom animation. When that
  /// animation settles the pinch is still open, so the reader keeps zooming
  /// until the pinch ends too.
  @Test func aDoubleTapDuringAPinchKeepsZoomingUntilThePinchEnds() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    let size = CGSize(width: 390, height: 844)
    await model.sizeChanged(size, displayScale: 3)
    model.magnifyChanged(1.2, at: CGPoint(x: 195, y: 422))
    #expect(model.isZooming)
    await model.doubleTapped(at: CGPoint(x: 195, y: 422))
    #expect(model.isZooming)
    let fired = armObservation { model.isZooming }
    let deadline = ContinuousClock.now + .seconds(20)
    while try await model.stage.isMoving(), ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(50))
    }
    #expect(try await !model.stage.isMoving())
    // Ends in a refresh, which reads the still stage with no start in flight.
    await model.sizeChanged(size, displayScale: 3)
    #expect(!fired.value, "the double tap's settling ended the zoom under an open pinch")
    #expect(model.isZooming)
    try await expectObserved({ model.isZooming }, equals: false) {
      await model.magnifyEnded()
    }
  }

  /// A pinch's end reads the still stage. If a new pinch starts before that
  /// read lands, the read must not end the new pinch's zoom.
  @Test func aPinchStartedWhileASettleReadIsOutKeepsZooming() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    let size = CGSize(width: 390, height: 844)
    await model.sizeChanged(size, displayScale: 3)
    let (reached, reach) = AsyncStream<Void>.makeStream()
    // Every settle read is held, not only the first: a refresh the first
    // pinch's `zoomChanged` event started can reach the hook ahead of the
    // pinch end's own, and its read is the one the epoch check drops.
    var isOpen = false
    var held: [CheckedContinuation<Void, Never>] = []
    model.zoomReadReturned = {
      reach.yield(())
      if !isOpen { await withCheckedContinuation { held.append($0) } }
    }
    // A pinch starts no motion, so the refresh at its end reads the still
    // stage and is held there.
    model.magnifyChanged(1.2, at: CGPoint(x: 195, y: 422))
    let pinch = Task { await model.magnifyEnded() }
    for await _ in reached { break }
    // The pinch end's refresh makes three stage calls before the hook. Three
    // more from here return after them, so its read is held by now too.
    for _ in 1...3 { #expect(try await !model.stage.isMoving()) }
    model.magnifyChanged(1.1, at: CGPoint(x: 195, y: 422))
    #expect(model.isZooming)
    let ended = await observationFires({ model.isZooming }) {
      isOpen = true
      for continuation in held { continuation.resume() }
      held = []
      await pinch.value
    }
    #expect(!ended, "a settle read taken before the pinch ended its zoom")
    #expect(model.isZooming)
    try await expectObserved({ model.isZooming }, equals: false) {
      await model.magnifyEnded()
    }
  }

  @Test func disablingPanLeavesTheCameraAlone() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    let before = try await model.stage.camera()
    model.isPanEnabled = false
    await model.dragChanged(translation: CGSize(width: 0, height: -200))
    await model.dragEnded(velocity: .zero)
    let after = try await model.stage.camera()
    expectNoDifference(after, before)
  }

  @Test func disablingPanMidDragClosesTheStageGesture() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    await model.dragChanged(translation: CGSize(width: 0, height: -50))
    #expect(model.gestureOpen)
    // SwiftUI cancels a disabled gesture without calling onEnded, so no
    // dragEnded arrives. A no-op chained call waits for the queued end.
    model.isPanEnabled = false
    await model.dragChanged(translation: .zero)
    #expect(!model.gestureOpen)
  }

  /// The gesture system can take a pan away without ending it. The dropped
  /// pan closes the stage gesture, and the next drag begins a gesture of its
  /// own and pans by its own translation, not from where the dropped one
  /// stopped.
  @Test func aDroppedPanClosesTheGestureAndTheNextDragDoesNotJump() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    // Scrolled down first, so the drags stay inside the document.
    await model.dragChanged(translation: CGSize(width: 0, height: -400))
    await model.dragEnded(velocity: .zero)
    try await untilStill(model)
    await model.dragChanged(translation: CGSize(width: 0, height: -50))
    #expect(model.gestureOpen)
    await model.dragCancelled()
    #expect(!model.gestureOpen)
    try await untilStill(model)
    let dropped = try await model.stage.camera()
    await model.dragChanged(translation: .zero)
    #expect(model.gestureOpen)
    let began = try await model.stage.camera()
    expectNoDifference(began, dropped)
    await model.dragChanged(translation: CGSize(width: 0, height: -30))
    let panned = try await model.stage.camera()
    #expect(panned.y > dropped.y, "the new drag did not pan: y \(dropped.y) to \(panned.y)")
    await model.dragEnded(velocity: .zero)
  }

  /// By default a touch opens the stage gesture before it moves, which is
  /// what stops a fling under the finger.
  @Test func aZeroTranslationChangeBeginsAPanByDefault() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    #expect(!model.panBeginsOnMovement)
    await model.dragChanged(translation: .zero)
    #expect(model.gestureOpen)
    await model.dragEnded(velocity: .zero)
    #expect(!model.gestureOpen)
  }

  @Test func withPanBeginsOnMovementAPanBeginsPastTenPoints() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    model.panBeginsOnMovement = true
    let before = try await model.stage.camera()
    await model.dragChanged(translation: .zero)
    #expect(!model.gestureOpen)
    await model.dragChanged(translation: CGSize(width: 0, height: -50))
    #expect(model.gestureOpen)
    await model.dragEnded(velocity: .zero)
    #expect(!model.gestureOpen)
    let after = try await model.stage.camera()
    #expect(after.y > before.y, "the pan did not follow the finger")
  }

  /// Under a long-press overlay a tap's drag reports only at the lift, so
  /// its zero-translation change and end reach the stage after the double
  /// tap has started its zoom. They must leave the zoom running.
  @Test func aTapsLateDragLeavesADoubleTapZooming() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    model.panBeginsOnMovement = true
    let before = try await model.stage.camera().zoom
    await model.doubleTapped(at: CGPoint(x: 195, y: 422))
    await model.dragChanged(translation: .zero)
    await model.dragEnded(velocity: .zero)
    try await untilStill(model)
    let after = try await model.stage.camera().zoom
    #expect(after > before, "the tap's drag cancelled the zoom: \(before) to \(after)")
  }

  /// A finger's tap moves a fraction of a point or a few points, and under
  /// a long-press overlay its drag's first change arrives at the lift with
  /// that translation. Within 10 points it opens no stage gesture and its
  /// end flings nothing, so the double tap's zoom keeps running.
  @Test func aTapThatMovesWithinTenPointsLeavesADoubleTapZooming() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    model.panBeginsOnMovement = true
    let before = try await model.stage.camera().zoom
    await model.doubleTapped(at: CGPoint(x: 195, y: 422))
    await model.dragChanged(translation: CGSize(width: 3, height: 4))
    #expect(!model.gestureOpen)
    // Exactly 10 points is still within the slop.
    await model.dragChanged(translation: CGSize(width: 6, height: 8))
    #expect(!model.gestureOpen)
    await model.dragEnded(velocity: CGSize(width: 30, height: 40))
    #expect(!model.gestureOpen)
    try await untilStill(model)
    let after = try await model.stage.camera().zoom
    #expect(after > before, "the tap's drag cancelled the zoom: \(before) to \(after)")
  }

  /// With the switch on, the pan begins where the drag crosses 10 points,
  /// not where the touch landed: a drag to (3, 4) and then (30, 40) crosses
  /// at (6, 8) and pans by (24, 32), which is where a default reader's drag
  /// of (24, 32) leaves the camera. Later changes follow the finger.
  @Test func withPanBeginsOnMovementThePanStartsAtTheCrossingWithNoJump() async throws {
    let crossing = try await cameraDuringDrag(
      [CGSize(width: 3, height: 4), CGSize(width: 30, height: 40), CGSize(width: 40, height: 60)],
      panBeginsOnMovement: true)
    let plain = try await cameraDuringDrag(
      [.zero, CGSize(width: 24, height: 32), CGSize(width: 34, height: 52)], panBeginsOnMovement: false)
    expectNoDifference(crossing.start, plain.start)
    #expect(crossing.afterFirst == crossing.start, "a change within 10 points moved the page")
    #expect(crossing.end != crossing.start, "the drag did not pan")
    #expect(
      abs(crossing.end.x - plain.end.x) < 1e-6 && abs(crossing.end.y - plain.end.y) < 1e-6,
      "the pan jumped: \(crossing.end) against \(plain.end)")
    expectNoDifference(crossing.end.zoom, plain.end.zoom)
  }

  /// The stage's camera before a drag through `steps`, after its first
  /// step, and after its last with the gesture still open. Each call uses
  /// its own reader, first scrolled 400 points down so the drag stays
  /// inside the document vertically.
  func cameraDuringDrag(
    _ steps: [CGSize], panBeginsOnMovement: Bool
  ) async throws -> (start: Camera, afterFirst: Camera, end: Camera) {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    await model.dragChanged(translation: CGSize(width: 0, height: -400))
    await model.dragEnded(velocity: .zero)
    try await untilStill(model)
    model.panBeginsOnMovement = panBeginsOnMovement
    let start = try await model.stage.camera()
    var afterFirst = start
    for (index, step) in steps.enumerated() {
      await model.dragChanged(translation: step)
      if index == 0 { afterFirst = try await model.stage.camera() }
    }
    let end = try await model.stage.camera()
    await model.dragEnded(velocity: .zero)
    return (start, afterFirst, end)
  }

  /// The same late drag after a tap on a link that goes to another page
  /// must leave the stage moving to the destination.
  @Test func aTapsLateDragLeavesALinksRevealMoving() async throws {
    let reader = PDFReaderModel()
    await reader.open(try pluginFixture("features"), name: "features.pdf")
    guard case let .ready(session) = reader.phase else {
      Issue.record("expected .ready, got \(reader.phase)")
      return
    }
    let model = session.reader
    let task = Task { await model.task() }
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 402, height: 470), displayScale: 3)
    model.panBeginsOnMovement = true
    // The link on page 1 that goes to page 3.
    let links = try await session.viewer.link(for: session.document)
    let page = try #require(session.pages.first?.page)
    // With the annotation plugin the links come from its model, which reads
    // the document after the open returns.
    var listed: LinkItem?
    let deadline = ContinuousClock.now + .seconds(10)
    while listed == nil, ContinuousClock.now < deadline {
      listed = try await links.links(on: page).first { $0.targetJson.contains("goto") }
      if listed == nil { try await Task.sleep(for: .milliseconds(20)) }
    }
    let link = try #require(listed, "the page listed no goto link in 10 seconds")
    let center = Point(x: link.bounds.x + link.bounds.width / 2, y: link.bounds.y + link.bounds.height / 2)
    let spot = try #require(try await model.stage.pageToViewport(page, center))
    let activations = model.linkActivations
    // The link tap handler registers in `task()`.
    try await expectObserved({ model.activeToolID != nil }, equals: true) {}
    let before = try await model.stage.camera()
    let (lifted, lift) = AsyncStream<Void>.makeStream()
    model.pointerSampleDispatched = { sample in
      if sample.phase == .up { lift.yield(()) }
    }
    model.tapped(at: CGPoint(x: spot.x, y: spot.y))
    // The drag reports once the tap's up has gone to the hub.
    for await _ in lifted { break }
    await model.dragChanged(translation: .zero)
    await model.dragEnded(velocity: .zero)
    let activation = await firstValue(of: activations, within: .seconds(10))
    expectNoDifference(activation, .revealed)
    try await untilStill(model)
    let after = try await model.stage.camera()
    #expect(after.y > before.y + 100, "the tap's drag cancelled the reveal: y \(before.y) to \(after.y)")
    await reader.close()
  }

  /// Waits for the stage's motion to end, and fails when it has not ended
  /// in 10 seconds.
  func untilStill(_ model: StageReaderModel) async throws {
    let deadline = ContinuousClock.now + .seconds(10)
    // A zoom or a reveal starts within a few hops of the call that asked.
    try await Task.sleep(for: .milliseconds(100))
    while try await model.stage.isMoving() {
      guard ContinuousClock.now < deadline else {
        Issue.record("the stage was still moving after 10 seconds")
        throw CancellationError()
      }
      try await Task.sleep(for: .milliseconds(50))
    }
  }

  @Test func overlayOriginIsThePageOrigin() async throws {
    let (model, task) = try await model()
    defer { task.cancel() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 3)
    try await expectObserved({ !model.visiblePages.isEmpty }, equals: true) {}
    let page = try #require(model.visiblePages.first)
    let origin = try #require(try await model.stage.pageToViewport(page.page, Point(x: 0, y: 0)))
    let local = page.viewportPoint(.zero)
    #expect(abs(origin.x - local.x) <= 1.0 / 3 && abs(origin.y - local.y) <= 1.0 / 3)
  }

  @Test func bothInitializersBuild() {
    let model: StageReaderModel? = nil
    if let model {
      _ = StageReaderView(model: model)
      _ = StageReaderView(model: model) { page in Text("\(page.pageIndex)") }
      _ = StageReaderView(model: model, onLinkActivation: { _ in })
      _ = StageReaderView(
        model: model, pageOverlay: { page in Text("\(page.pageIndex)") }, onLinkActivation: { _ in })
      _ = StageReaderView(model: model)
        .pageBackground { _ in Color.white.shadow(radius: 2) }
        .onPagePhase { _, _ in }
      _ = StageReaderView(model: model) { page in Text("\(page.pageIndex)") }
        .pageBackground { page in Text("\(page.pageIndex)") }
    }
  }
}

/// Set once, from any thread: an observation's `onChange`.
final class Written: @unchecked Sendable {
  private let lock = NSLock()
  private var written = false
  var value: Bool { lock.withLock { written } }
  func set() { lock.withLock { written = true } }
}
