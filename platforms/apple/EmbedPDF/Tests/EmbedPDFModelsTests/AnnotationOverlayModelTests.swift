import CoreGraphics
import CustomDump
import EmbedPDF
@_spi(Testing) import EmbedPDFModels
import Observation
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct AnnotationOverlayModelTests {
  /// The render revision the overlay reads: the reader's own, unless a test
  /// froze a page's, so a re-render can land without the overlay seeing it.
  @MainActor
  @Observable
  final class Revisions {
    private var frozen: [PageRef: UInt64] = [:]
    @ObservationIgnored
    let reader: StageReaderModel

    init(_ reader: StageReaderModel) { self.reader = reader }

    func revision(for page: PageRef) -> UInt64 { frozen[page] ?? reader.renderRevision(for: page) }

    /// Holds `page`'s revision where it is now, and returns it.
    func freeze(_ page: PageRef) -> UInt64 {
      let now = reader.renderRevision(for: page)
      frozen[page] = now
      return now
    }

    func thaw(_ page: PageRef) { frozen[page] = nil }
  }

  /// A sleep that returns only once the test opens it, recording each
  /// duration asked for.
  @MainActor
  @Observable
  final class Cap {
    private(set) var requested: [Duration] = []
    @ObservationIgnored
    private var opened = false

    func sleep(for duration: Duration) async throws {
      requested.append(duration)
      while !opened { try await Task.sleep(for: .milliseconds(5)) }
    }

    func open() { opened = true }
  }

  struct Reader {
    let viewer: PDFViewer
    let model: StageReaderModel
    let annotations: AnnotationCapability
    let interaction: InteractionCapability
    let overlay: AnnotationOverlayModel
    let revisions: Revisions
    let page: PageRef
    let observing: Task<Void, Never>
    let following: Task<Void, Never>

    func close() async throws {
      try await viewer.destroy()
      await observing.value
      await following.value
    }
  }

  let view = AnnotationViewEnv(zoom: 1, rotation: 0)

  /// A sized reader over `annotation_kinds` under the ink tool, with an
  /// overlay model following the first visible page.
  func reader() async throws -> Reader {
    let viewer = try PDFViewer(
      ViewerConfig(render: RenderConfig(), interaction: true, stage: StageConfig(), annotation: ""))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("annotation_kinds"))
    let interaction = try await viewer.interaction(for: document)
    let model = StageReaderModel(
      stage: try await viewer.stage(for: document), render: try await viewer.render(for: document),
      interaction: interaction)
    let observing = Task { await model.task() }
    await model.sizeChanged(CGSize(width: 390, height: 844), displayScale: 2)
    try await expectObserved({ model.activeToolID != nil }, equals: true) {}
    let annotations = try await viewer.annotations(for: document)
    try await annotations.refresh()
    try await expectObserved({ model.forwardsDrags }, equals: true) {
      try await interaction.activateTool(.ink)
    }
    let revisions = Revisions(model)
    let overlay = AnnotationOverlayModel(drafts: annotations.drafts) { revisions.revision(for: $0) }
    let following = Task { await overlay.start() }
    // The stage lays out its pages after the resize, not during it.
    try await expectObserved({ model.visiblePages.isEmpty }, equals: false) {}
    let page = try #require(model.visiblePages.first?.page)
    await overlay.load(page, view: view)
    return Reader(
      viewer: viewer, model: model, annotations: annotations, interaction: interaction, overlay: overlay,
      revisions: revisions,
      page: page, observing: observing, following: following)
  }

  /// A viewport point inside the first visible page, `fraction` of the way
  /// across and down it.
  func point(in model: StageReaderModel, _ fraction: Double) throws -> CGPoint {
    let page = try #require(model.visiblePages.first)
    return CGPoint(
      x: page.screenX + page.transform.viewWidth * fraction,
      y: page.screenY + page.transform.viewHeight * fraction)
  }

  /// A down and two moves: an ink stroke still being drawn.
  func drawStroke(_ model: StageReaderModel) async throws {
    model.pointerDown(at: try point(in: model, 0.30))
    for fraction in [0.35, 0.40] {
      model.pointerMoved(to: try point(in: model, fraction))
      await model.pointerCallsFinished()
    }
  }

  /// A stroke drawn and lifted: the ink waits for its next stroke.
  func drawWaitingInk(_ reader: Reader) async throws {
    try await expectObserved({ reader.overlay.items(on: reader.page).map(\.source) }, equals: [.draft]) {
      try await drawStroke(reader.model)
      reader.model.pointerUp(at: try point(in: reader.model, 0.40))
      await reader.model.pointerCallsFinished()
    }
  }

  @Test
  func aStrokeBeingDrawnShowsOneDraftItem() async throws {
    let reader = try await reader()
    try await expectObserved({ reader.overlay.items(on: reader.page).map(\.source) }, equals: [.draft]) {
      try await drawStroke(reader.model)
    }
    #expect(reader.overlay.items(on: reader.page).first?.nodes.isEmpty == false)
    reader.model.pointerCancelled()
    await reader.model.pointerCallsFinished()
    try await reader.close()
  }

  /// The committed stroke stays drawn while the page's revision is the one
  /// it had at the commit, even after the engine re-renders, and goes once
  /// the overlay sees the revision move.
  @Test
  func aCommittedStrokeIsHeldUntilThePageRerenders() async throws {
    let reader = try await reader()
    let overlay = reader.overlay
    let page = reader.page
    try await drawWaitingInk(reader)
    let before = reader.revisions.freeze(page)
    try await expectObserved({ overlay.isHolding(page) }, equals: true) {
      try await reader.annotations.drafts.finishInkDraft()
    }
    let fresh = try await reader.annotations.drafts.overlayItems(on: page, view: view)
    expectNoDifference(fresh, [])
    expectNoDifference(overlay.items(on: page).map(\.source), [.draft])
    try await expectObserved({ reader.model.renderRevision(for: page) != before }, equals: true) {}
    expectNoDifference(overlay.items(on: page).count, 1)
    try await expectObserved({ overlay.items(on: page).isEmpty }, equals: true) {
      reader.revisions.thaw(page)
    }
    expectNoDifference(overlay.isHolding(page), false)
    try await reader.close()
  }

  /// A held stroke whose page never renders again stays until the hold's
  /// 2-second cap passes, and goes then.
  @Test
  func aHeldStrokeGoesAtTheCapWhenThePageNeverRerenders() async throws {
    let reader = try await reader()
    let overlay = reader.overlay
    let page = reader.page
    let cap = Cap()
    overlay.holdSleep = { try await cap.sleep(for: $0) }
    try await drawWaitingInk(reader)
    _ = reader.revisions.freeze(page)
    try await expectObserved({ overlay.isHolding(page) }, equals: true) {
      try await reader.annotations.drafts.finishInkDraft()
    }
    try await expectObserved({ cap.requested }, equals: [.seconds(2)]) {}
    expectNoDifference(overlay.items(on: page).map(\.source), [.draft])
    try await expectObserved({ overlay.items(on: page).isEmpty }, equals: true) { cap.open() }
    expectNoDifference(overlay.isHolding(page), false)
    try await reader.close()
  }

  @Test
  func aCancelledStrokeGoesAtOnce() async throws {
    let reader = try await reader()
    let overlay = reader.overlay
    let page = reader.page
    try await drawWaitingInk(reader)
    let before = reader.model.renderRevision(for: page)
    // A wrong hold keeps the items, so wait for either and then tell them
    // apart.
    try await expectObserved({ overlay.items(on: page).isEmpty || overlay.isHolding(page) }, equals: true) {
      try await reader.annotations.drafts.cancel()
    }
    expectNoDifference(overlay.isHolding(page), false)
    expectNoDifference(overlay.items(on: page), [])
    expectNoDifference(reader.model.renderRevision(for: page), before)
    try await reader.close()
  }

  /// A viewport point inside the first visible page, `x` of the way across
  /// it and `y` of the way down.
  func point(in model: StageReaderModel, x: Double, y: Double) throws -> CGPoint {
    let page = try #require(model.visiblePages.first)
    return CGPoint(
      x: page.screenX + page.transform.viewWidth * x, y: page.screenY + page.transform.viewHeight * y)
  }

  /// The eraser's trail is drawn while it moves, and stays after the release
  /// until the page's revision moves, as a committed stroke does.
  @Test
  func anEraseShowsItsTrailUntilThePageRedraws() async throws {
    let reader = try await reader()
    let overlay = reader.overlay
    let page = reader.page
    let inks = {
      try await reader.annotations.list(AnnotationFilter(pages: [page])).filter { $0.subtype == .ink }
    }
    let before = Set(try await inks().map(\.annotationRef))
    try await drawWaitingInk(reader)
    try await reader.annotations.drafts.finishInkDraft()
    try await expectObserved({ overlay.items(on: page).isEmpty && !overlay.isHolding(page) }, equals: true) {}
    try await reader.interaction.activateTool(.inkEraser)

    try await expectObserved({ overlay.items(on: page).map(\.source) }, equals: [.draft]) {
      reader.model.pointerDown(at: try point(in: reader.model, x: 0.40, y: 0.30))
      for fraction in [0.35, 0.30] {
        reader.model.pointerMoved(to: try point(in: reader.model, x: fraction, y: 0.70 - fraction))
        await reader.model.pointerCallsFinished()
      }
    }
    let revision = reader.revisions.freeze(page)
    try await expectObserved({ overlay.isHolding(page) }, equals: true) {
      reader.model.pointerUp(at: try point(in: reader.model, x: 0.30, y: 0.40))
      await reader.model.pointerCallsFinished()
    }
    let drawn = try await inks().filter { !before.contains($0.annotationRef) }
    expectNoDifference(drawn.map { $0.ink?.inkList.count }, [2])
    expectNoDifference(overlay.items(on: page).map(\.source), [.draft])
    try await expectObserved({ reader.model.renderRevision(for: page) != revision }, equals: true) {}
    expectNoDifference(overlay.items(on: page).count, 1)
    try await expectObserved({ overlay.items(on: page).isEmpty }, equals: true) {
      reader.revisions.thaw(page)
    }
    expectNoDifference(overlay.isHolding(page), false)
    try await reader.close()
  }

  @Test
  func aPageLoadedAgainShowsTheWaitingDrawing() async throws {
    let reader = try await reader()
    let overlay = reader.overlay
    let page = reader.page
    try await drawWaitingInk(reader)
    overlay.unload(page)
    expectNoDifference(overlay.items(on: page), [])
    await overlay.load(page, view: view)
    expectNoDifference(overlay.items(on: page).map(\.source), [.draft])
    try await reader.close()
  }
}
