import CustomDump
import EmbedPDF
@_spi(Testing) @testable import EmbedPDFModels
import Foundation
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct SearchModelTests {
  /// Set in the task that clears, so a test's `readFinished` can tell the
  /// clear's refresh from the observation's.
  @TaskLocal static var clearing = false
  /// Set in the task that steps to a hit, so a test's `readFinished` can
  /// tell the step's refresh from the observation's.
  @TaskLocal static var stepping = false

  func model() async throws -> (SearchModel, SearchCapability) {
    let url = try #require(
      Bundle.module.url(forResource: "report", withExtension: "pdf", subdirectory: "Fixtures"))
    let viewer = try PDFViewer(ViewerConfig(search: SearchConfig()))
    try await viewer.start()
    let document = try await viewer.open(Data(contentsOf: url))
    let search = try await viewer.search(for: document)
    return (SearchModel(search: search), search)
  }

  func opened() async throws -> (PDFViewer, DocumentInfo, SearchCapability, SearchModel) {
    let viewer = try PDFViewer(ViewerConfig(search: SearchConfig(), pageEdit: true))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let search = try await viewer.search(for: document)
    return (viewer, document, search, SearchModel(search: search))
  }

  @Test func revealingTheActiveHitLeavesItActive() async throws {
    let viewer = try PDFViewer(ViewerConfig(search: SearchConfig(), render: RenderConfig(), stage: StageConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let stage = try await viewer.stage(for: document)
    try await stage.setViewportSize(Size(width: 400, height: 600))
    let model = SearchModel(search: try await viewer.search(for: document))
    model.text = "the"
    await model.searchSubmitted()
    await model.nextButtonTapped()
    expectNoDifference(model.activeHitIndex, 1)
    let active = try #require(model.activeHit)
    // The step already revealed the hit, so scroll away from it first.
    let last = try #require(try await viewer.pages(of: document).last)
    #expect(last.page != active.page)
    try await stage.goToPage(last.page, options: StageGoToOptions(behavior: .instant))
    #expect(!(try await stage.isPageVisible(active.page)))
    await model.revealActiveHit()
    // The search settings reveal with a smooth scroll.
    let deadline = ContinuousClock.now + .seconds(5)
    while !(try await stage.isPageVisible(active.page)), ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(20))
    }
    #expect(try await stage.isPageVisible(active.page))
    // Safe to repeat.
    await model.revealActiveHit()
    expectNoDifference(model.error, nil)
    expectNoDifference(model.activeHitIndex, 1)
    let kernel: Int? = try await viewer.search(for: document).activeHitIndex()
    expectNoDifference(kernel, 1)
    try await viewer.destroy()
  }

  @Test func revealingWithNoActiveHitOrNoStageIsNotAnError() async throws {
    let (model, _) = try await self.model()
    await model.revealActiveHit()
    expectNoDifference(model.error, nil)
    model.text = "the"
    await model.searchSubmitted()
    await model.revealActiveHit()
    expectNoDifference(model.error, nil)
    expectNoDifference(model.activeHitIndex, 0)
  }

  @Test func revealingOnAClosedDocumentSetsTheError() async throws {
    let (viewer, document, _, model) = try await opened()
    try await viewer.close(document)
    await model.revealActiveHit()
    #expect(model.error != nil)
    try await viewer.destroy()
  }

  /// Moves `page` to the end and waits for the search plugin's own rerun
  /// of the query to finish. The plugin starts it 250 ms after the edit
  /// (`RERUN_DELAY_MS` in `crates/plugins/search/src/controller.rs`) and it
  /// supersedes a search still running then, so a search submitted before it
  /// can return with the rerun's empty start.
  func moveToEndAndAwaitRerun(
    _ page: PageRef, viewer: PDFViewer, document: DocumentInfo, search: SearchCapability,
    hits before: [SearchHit]
  ) async throws {
    _ = try await viewer.pageEdit(for: document).movePages([page], to: .end)
    let deadline = ContinuousClock.now + .seconds(10)
    while ContinuousClock.now < deadline {
      if try await search.status() == .complete, try await search.hits() != before { return }
      try await Task.sleep(for: .milliseconds(20))
    }
    Issue.record("the plugin's rerun after the move did not finish")
  }

  @Test func resubmittingAfterAnEditRereadsHitsWhoseCountDidNotChange() async throws {
    let (viewer, document, search, model) = try await opened()
    model.text = "the"
    await model.searchSubmitted()
    let before = model.hits
    let page = try #require(before.first).page
    try await moveToEndAndAwaitRerun(page, viewer: viewer, document: document, search: search, hits: before)
    await model.searchSubmitted()
    let kernel = try await search.hits()
    // The rerun finds as many hits, at other positions.
    expectNoDifference(kernel.count, before.count)
    #expect(kernel != before)
    expectNoDifference(model.hits, kernel)
    try await viewer.destroy()
  }

  @Test func aRefreshThatOvertakesTheSubmittedOneStillRereadsHits() async throws {
    let (viewer, document, search, model) = try await opened()
    model.text = "the"
    await model.searchSubmitted()
    let before = model.hits
    let page = try #require(before.first).page
    try await moveToEndAndAwaitRerun(page, viewer: viewer, document: document, search: search, hits: before)
    // A revision lands while the submitted refresh is reading: the newer
    // refresh supersedes it and must still reread the hit list.
    var overtaken = false
    model.snapshots.readFinished = {
      guard !overtaken else { return }
      overtaken = true
      await model.refresh()
    }
    await model.searchSubmitted()
    model.snapshots.readFinished = nil
    #expect(overtaken)
    let kernel = try await search.hits()
    expectNoDifference(kernel.count, before.count)
    #expect(kernel != before)
    expectNoDifference(model.hits, kernel)
    try await viewer.destroy()
  }

  @Test func closingTheDocumentEndsTheTaskAndEmptiesTheModel() async throws {
    let (viewer, document, _, model) = try await opened()
    let observing = Task { await model.task() }
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.hitCount > 1)
    try await viewer.close(document)
    await observing.value
    expectNoDifference(model.hits, [])
    expectNoDifference(model.hitCount, 0)
    expectNoDifference(model.activeHitIndex, nil)
    expectNoDifference(model.status, .idle)
    expectNoDifference(model.progress, SearchProgress(pagesSearched: 0, pageCount: 0))
    expectNoDifference(model.error?.code, .instanceClosed)
    try await viewer.destroy()
  }

  @Test func aRefreshNotifiesObserversOfEachProperty() async throws {
    let (viewer, _, search, model) = try await opened()
    _ = try await search.search(SearchQuery(text: "the"))
    _ = try await search.nextHit()
    let page = try #require(try await search.hits().first).page
    let changes = [
      armObservation { model.status }, armObservation { model.activeHitIndex },
      armObservation { model.hitCount }, armObservation { model.progress },
      armObservation { model.hitCount(on: page) },
    ]
    await model.refresh()
    expectNoDifference(changes.map(\.value), [true, true, true, true, true])
    try await viewer.destroy()
  }

  @Test func aBackgroundRefreshKeepsAnActionsError() async throws {
    // Without doc.text.search the search itself is refused, while the
    // session reads still answer.
    let viewer = try PDFViewer(ViewerConfig(scope: ["doc.open", "doc.render"], search: SearchConfig()))
    try await viewer.start()
    let model = SearchModel(search: try await viewer.search(for: try await viewer.open(pluginFixture())))
    model.text = "the"
    await model.searchSubmitted()
    let refused = try #require(model.error)
    await model.refresh()
    expectNoDifference(model.error, refused)
    expectNoDifference(model.status, .error)
    try await viewer.destroy()
  }

  @Test func clearingAfterARefusedSearchLeavesTheErrorStatus() async throws {
    let viewer = try PDFViewer(ViewerConfig(scope: ["doc.open", "doc.render"], search: SearchConfig()))
    try await viewer.start()
    let model = SearchModel(search: try await viewer.search(for: try await viewer.open(pluginFixture())))
    model.text = "the"
    await model.searchSubmitted()
    expectNoDifference(model.status, .error)
    await model.clearButtonTapped()
    expectNoDifference(model.status, .idle)
    try await viewer.destroy()
  }

  /// The bar draws ``SearchModel/error``; a clear that succeeds leaves
  /// nothing under the empty field.
  @Test func aSuccessfulClearClearsARefusedSearchsError() async throws {
    let viewer = try PDFViewer(ViewerConfig(scope: ["doc.open", "doc.render"], search: SearchConfig()))
    try await viewer.start()
    let model = SearchModel(search: try await viewer.search(for: try await viewer.open(pluginFixture())))
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.error != nil)
    await model.clearButtonTapped()
    expectNoDifference(model.error, nil)
    try await viewer.destroy()
  }

  @Test func thePluginsOwnRerunAfterAnEditReachesTheObservingModel() async throws {
    let (viewer, document, search, model) = try await opened()
    model.text = "the"
    await model.searchSubmitted()
    let before = model.hits
    let page = try #require(before.first).page
    let deadline = ContinuousClock.now + .seconds(10)
    func rerunFinished() async -> Bool {
      guard (try? await search.status()) == .complete, let hits = try? await search.hits() else { return false }
      // The two reads aren't one snapshot: a rerun that starts between them
      // pairs the old search's status with its own empty or partial hits.
      return hits.count == before.count && hits != before
    }
    // Hold every read until the rerun has finished, so the model never applies
    // the searching state in between: the count, query and status it then reads
    // are the ones it already holds, and only the search events say the hits
    // moved.
    model.snapshots.readFinished = {
      while ContinuousClock.now < deadline, !(await rerunFinished()) {
        try? await Task.sleep(for: .milliseconds(20))
      }
    }
    let task = Task { await model.task() }
    defer { task.cancel() }
    // Nobody resubmits: the plugin reruns the query 250 ms after the move.
    _ = try await viewer.pageEdit(for: document).movePages([page], to: .end)
    let kernel = try await {
      while ContinuousClock.now < deadline, !(await rerunFinished()) {
        try await Task.sleep(for: .milliseconds(20))
      }
      return try await search.hits()
    }()
    while ContinuousClock.now < deadline, model.hits != kernel {
      try await Task.sleep(for: .milliseconds(20))
    }
    model.snapshots.readFinished = nil
    // The rerun finds as many hits, at other positions.
    expectNoDifference(kernel.count, before.count)
    #expect(kernel != before)
    expectNoDifference(model.hits, kernel)
    try await viewer.destroy()
  }

  @Test func submittingASearchFillsHitsAndNavigationMovesTheActiveHit() async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    expectNoDifference(model.status, .complete)
    #expect(model.hits.count > 1)
    expectNoDifference(model.activeHitIndex, 0)
    await model.nextButtonTapped()
    expectNoDifference(model.activeHitIndex, 1)
    await model.previousButtonTapped()
    expectNoDifference(model.activeHitIndex, 0)
  }

  @Test func goingToAHitMakesItActiveAndUpdatesTheModel() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.hits.count > 2)
    await model.goToHit(2)
    expectNoDifference(model.activeHitIndex, 2)
    expectNoDifference(model.activeHit, model.hits[2])
    expectNoDifference(model.error, nil)
    let kernel: Int? = try await search.activeHitIndex()
    expectNoDifference(kernel, 2)
    await model.goToHit(0)
    expectNoDifference(model.activeHitIndex, 0)
  }

  /// The engine makes a hit active before it reveals it, and a reveal
  /// throws only when the stage can't be made, which a test can't arrange.
  /// The hook throws after a step that succeeded, which leaves the engine as
  /// such a failure does.
  func failingNextStep(of model: SearchModel) -> PDFError {
    let failure = PDFError(.operationFailed, detail: "a reveal the test failed")
    model.hitStepReturned = { () throws(PDFError) in
      model.hitStepReturned = nil
      throw failure
    }
    return failure
  }

  @Test func aStepWhoseRevealFailsStillMovesTheActiveHit() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.hits.count > 2)
    let failure = failingNextStep(of: model)
    await model.goToHit(2)
    expectNoDifference(model.error, failure)
    let kernel: Int? = try await search.activeHitIndex()
    expectNoDifference(kernel, 2)
    expectNoDifference(model.activeHitIndex, 2)
    expectNoDifference(model.activeHit, model.hits[2])
    let next = failingNextStep(of: model)
    await model.nextButtonTapped()
    expectNoDifference(model.error, next)
    expectNoDifference(model.activeHitIndex, 3)
    let previous = failingNextStep(of: model)
    await model.previousButtonTapped()
    expectNoDifference(model.error, previous)
    expectNoDifference(model.activeHitIndex, 2)
  }

  @Test func goingToAHitAfterAnUnobservedEditRereadsHitsThatMoved() async throws {
    let (viewer, document, search, model) = try await opened()
    model.text = "the"
    await model.searchSubmitted()
    let before = model.hits
    let page = try #require(before.first).page
    // No task runs, so the model doesn't see the plugin's rerun, which finds
    // as many hits in other places.
    try await moveToEndAndAwaitRerun(page, viewer: viewer, document: document, search: search, hits: before)
    let kernel = try await search.hits()
    expectNoDifference(kernel.count, before.count)
    let moved = try #require(kernel.indices.first { kernel[$0] != before[$0] })
    await model.goToHit(moved)
    expectNoDifference(model.hits, kernel)
    expectNoDifference(model.activeHitIndex, moved)
    expectNoDifference(model.activeHit, kernel[moved])
    try await viewer.destroy()
  }

  @Test func aFailedRevealAfterAnUnobservedEditRereadsHitsThatMoved() async throws {
    let (viewer, document, search, model) = try await opened()
    model.text = "the"
    await model.searchSubmitted()
    let before = model.hits
    let page = try #require(before.first).page
    try await moveToEndAndAwaitRerun(page, viewer: viewer, document: document, search: search, hits: before)
    let kernel = try await search.hits()
    expectNoDifference(kernel.count, before.count)
    let moved = try #require(kernel.indices.first { kernel[$0] != before[$0] })
    let failure = failingNextStep(of: model)
    await model.goToHit(moved)
    expectNoDifference(model.error, failure)
    expectNoDifference(model.hits, kernel)
    expectNoDifference(model.activeHitIndex, moved)
    expectNoDifference(model.activeHit, kernel[moved])
    try await viewer.destroy()
  }

  @Test func goingToAnIndexPastTheLastHitWrapsAsTheCapabilityDoes() async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    let count = model.hits.count
    await model.goToHit(count + 1)
    expectNoDifference(model.activeHitIndex, 1)
    expectNoDifference(model.error, nil)
  }

  @Test func goingToANegativeIndexSetsTheErrorAndKeepsTheActiveHit() async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    await model.nextButtonTapped()
    await model.goToHit(-1)
    #expect(model.error != nil)
    expectNoDifference(model.activeHitIndex, 1)
  }

  @Test func goingToAnIndexPastTheWireRangeSetsTheErrorAndKeepsTheActiveHit() async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    await model.nextButtonTapped()
    await model.goToHit(Int.max)
    #expect(model.error != nil)
    expectNoDifference(model.activeHitIndex, 1)
  }

  @Test func goingToAHitWithNoHitsLeavesNoneActive() async throws {
    let (model, _) = try await model()
    await model.goToHit(0)
    expectNoDifference(model.activeHitIndex, nil)
    expectNoDifference(model.error, nil)
  }

  /// The summary's text with both numbers in the host locale's digits and
  /// grouping, as `String(localized:)` formats them.
  func summary(_ position: Int, of count: Int) -> String {
    "\(position.formatted()) of \(count.formatted())"
  }

  @Test func theSummaryGroupsALargeCountAsTheLocaleDoes() {
    expectNoDifference(
      SearchModel.summary(activeHitIndex: 1233, hitCount: 12345, status: .complete), summary(1234, of: 12345))
  }

  @Test func clearIsAvailableForTextHitsOrASessionThatIsNotIdle() async throws {
    let (model, _) = try await model()
    #expect(!model.canClear)
    model.text = "trace"
    #expect(model.canClear)
    await model.searchSubmitted()
    // The field emptied by hand leaves the hits to clear.
    model.text = ""
    #expect(model.hitCount > 0)
    #expect(model.canClear)
    await model.clearButtonTapped()
    #expect(!model.canClear)
  }

  @Test func clearIsAvailableAfterARefusedSearchWithAnEmptyField() async throws {
    let viewer = try PDFViewer(ViewerConfig(scope: ["doc.open", "doc.render"], search: SearchConfig()))
    try await viewer.start()
    let model = SearchModel(search: try await viewer.search(for: try await viewer.open(pluginFixture())))
    model.text = "the"
    await model.searchSubmitted()
    model.text = ""
    expectNoDifference(model.status, .error)
    expectNoDifference(model.hitCount, 0)
    #expect(model.canClear)
    await model.clearButtonTapped()
    #expect(!model.canClear)
    try await viewer.destroy()
  }

  @Test func theActiveHitAndSummaryFollowNavigation() async throws {
    let (model, _) = try await model()
    expectNoDifference(model.activeHit, nil)
    expectNoDifference(model.summary, nil)
    model.text = "trace"
    await model.searchSubmitted()
    expectNoDifference(model.status, .complete)
    #expect(model.hitCount > 1)
    expectNoDifference(model.activeHit, model.hits[0])
    expectNoDifference(model.summary, summary(1, of: model.hitCount))
    await model.nextButtonTapped()
    expectNoDifference(model.activeHit, model.hits[1])
    expectNoDifference(model.summary, summary(2, of: model.hitCount))
    await model.clearButtonTapped()
    expectNoDifference(model.activeHit, nil)
    expectNoDifference(model.summary, nil)
  }

  @Test func theSummaryMarksACountThatIsStillGrowing() {
    // A running scan has found 12 hits so far, not 12 in all.
    expectNoDifference(SearchModel.summary(activeHitIndex: 2, hitCount: 12, status: .searching), summary(3, of: 12) + "+")
    expectNoDifference(SearchModel.summary(activeHitIndex: 2, hitCount: 12, status: .complete), summary(3, of: 12))
    // A cancelled scan keeps its hits and finds no more.
    expectNoDifference(SearchModel.summary(activeHitIndex: 2, hitCount: 12, status: .cancelled), summary(3, of: 12))
    expectNoDifference(SearchModel.summary(activeHitIndex: nil, hitCount: 12, status: .complete), nil)
    expectNoDifference(SearchModel.summary(activeHitIndex: nil, hitCount: 0, status: .searching), nil)
    // The index and the count come from separate reads and can disagree
    // for one refresh.
    expectNoDifference(SearchModel.summary(activeHitIndex: 12, hitCount: 12, status: .complete), nil)
  }

  @Test func clearingEmptiesTheModel() async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    await model.clearButtonTapped()
    expectNoDifference(model.hits, [])
    expectNoDifference(model.activeHitIndex, nil)
    expectNoDifference(model.status, .idle)
  }

  @Test func aClearLandsWhenTheObservationEndsMeanwhile() async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    let page = try #require(model.hits.first).page
    let (reached, reach) = AsyncStream<Void>.makeStream()
    var released = false
    // The clear's read waits for the release. The observation's reads wait
    // until it is cancelled, so none of them empties the model.
    model.snapshots.readFinished = {
      if Self.clearing { reach.yield(()) }
      while !released, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(5)) }
    }
    let observing = Task { await model.task() }
    let clear = Task { await Self.$clearing.withValue(true) { await model.clearButtonTapped() } }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    observing.cancel()
    await observing.value
    released = true
    await clear.value
    expectNoDifference(model.hits, [])
    expectNoDifference(model.hitCount, 0)
    expectNoDifference(model.hitCount(on: page), 0)
    expectNoDifference(model.activeHitIndex, nil)
    expectNoDifference(model.progress, SearchProgress(pagesSearched: 0, pageCount: 0))
    expectNoDifference(model.status, .idle)
  }

  /// Steps to hit 2 while an observation runs, holds the step's first read
  /// until the observation has been cancelled and has returned, then lets
  /// the step finish. The observation's reads wait until it is cancelled,
  /// so none of them moves the model.
  func stepToHit2WhileTheObservationEnds(_ model: SearchModel) async {
    let (reached, reach) = AsyncStream<Void>.makeStream()
    var released = false
    model.snapshots.readFinished = {
      if Self.stepping { reach.yield(()) }
      while !released, !Task.isCancelled { try? await Task.sleep(for: .milliseconds(5)) }
    }
    let observing = Task { await model.task() }
    let step = Task { await Self.$stepping.withValue(true) { await model.goToHit(2) } }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    observing.cancel()
    await observing.value
    released = true
    await step.value
  }

  @Test func aHitStepLandsWhenTheObservationEndsMeanwhile() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.hits.count > 2)
    expectNoDifference(model.activeHitIndex, 0)
    await stepToHit2WhileTheObservationEnds(model)
    let kernel: Int? = try await search.activeHitIndex()
    expectNoDifference(kernel, 2)
    expectNoDifference(model.activeHitIndex, 2)
    expectNoDifference(model.error, nil)
  }

  @Test func aFailedHitStepLandsWhenTheObservationEndsMeanwhile() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.hits.count > 2)
    expectNoDifference(model.activeHitIndex, 0)
    let failure = failingNextStep(of: model)
    await stepToHit2WhileTheObservationEnds(model)
    let kernel: Int? = try await search.activeHitIndex()
    expectNoDifference(kernel, 2)
    expectNoDifference(model.activeHitIndex, 2)
    expectNoDifference(model.error, failure)
  }

  /// The capability call can't be cancelled, so a step whose task is
  /// cancelled after the engine moved the active hit still lands, with no
  /// observation running to correct the model later. A failed reveal moves
  /// the hit too.
  @Test(arguments: [false, true])
  func aHitStepLandsWhenItsOwnTaskIsCancelled(revealFails: Bool) async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.hits.count > 2)
    expectNoDifference(model.activeHitIndex, 0)
    let failure = revealFails ? failingNextStep(of: model) : nil
    let (reached, release) = holdingFirstRead(of: model.snapshots)
    let step = Task { await model.goToHit(2) }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    step.cancel()
    release()
    await step.value
    let kernel: Int? = try await search.activeHitIndex()
    expectNoDifference(kernel, 2)
    expectNoDifference(model.activeHitIndex, 2)
    expectNoDifference(model.error, failure)
  }

  @Test func anEarlierHitStepNeverOverwritesALaterOne() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    #expect(model.hits.count > 2)
    let (reached, release) = holdingFirstRead(of: model.snapshots)
    let earlier = Task { await model.goToHit(1) }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    await model.goToHit(2)
    expectNoDifference(model.activeHitIndex, 2)
    release()
    await earlier.value
    let kernel: Int? = try await search.activeHitIndex()
    expectNoDifference(kernel, 2)
    expectNoDifference(model.activeHitIndex, 2)
  }

  /// A failed step's error lands before its refresh, and a clear or a
  /// search that succeeds while that refresh is out clears ``error``. The
  /// step's error is older, so it stays cleared.
  @Test(arguments: [true, false])
  func aClearOrSearchDuringAFailedStepsRefreshKeepsTheErrorCleared(clears: Bool) async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    await model.nextButtonTapped()
    let (reached, release) = holdingFirstRead(of: model.snapshots)
    let failed = Task { await model.goToHit(-1) }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    if clears {
      await model.clearButtonTapped()
    } else {
      await model.searchSubmitted()
    }
    expectNoDifference(model.error, nil)
    release()
    await failed.value
    expectNoDifference(model.error, nil)
    expectNoDifference(model.status, clears ? .idle : .complete)
  }

  /// `error` is the latest failure: a clear refused while a failed step's
  /// refresh is out wins over the step's older error.
  @Test func aFailureDuringAFailedStepsRefreshWinsOverTheStepsError() async throws {
    let (viewer, document, _, model) = try await opened()
    model.text = "the"
    await model.searchSubmitted()
    await model.nextButtonTapped()
    let (reached, release) = holdingFirstRead(of: model.snapshots)
    let failed = Task { await model.goToHit(-1) }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    // The plugin refuses a closed document's clear.
    try await viewer.close(document)
    await model.clearButtonTapped()
    expectNoDifference(model.error?.code, .instanceClosed)
    release()
    await failed.value
    expectNoDifference(model.error?.code, .instanceClosed)
    try await viewer.destroy()
  }

  /// Of two failed steps, the later one's error stays, whichever refresh
  /// lands last.
  @Test func aLaterFailedStepsErrorWinsOverAnEarlierOnesRefresh() async throws {
    let (model, _) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    await model.nextButtonTapped()
    let (reached, release) = holdingFirstRead(of: model.snapshots)
    let first = Task { await model.goToHit(-1) }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    await model.goToHit(Int.max)
    let later = try #require(model.error)
    release()
    await first.value
    expectNoDifference(model.error, later)
  }

  @Test func aSearchRightAfterAClearKeepsItsHits() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    await model.clearButtonTapped()
    await model.searchSubmitted()
    let kernel = try await search.hits()
    #expect(kernel.count > 1)
    expectNoDifference(model.hits, kernel)
    expectNoDifference(model.status, .complete)
  }

  @Test func aSearchStartedWhileAClearRefreshesKeepsItsHits() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    let (reached, release) = holdingFirstRead(of: model.snapshots)
    let clear = Task { await model.clearButtonTapped() }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    await model.searchSubmitted()
    release()
    await clear.value
    let kernel = try await search.hits()
    #expect(kernel.count > 1)
    expectNoDifference(model.hits, kernel)
    expectNoDifference(model.status, .complete)
  }

  @Test func aRefusedClearKeepsTheHits() async throws {
    let (viewer, document, _, model) = try await opened()
    model.text = "the"
    await model.searchSubmitted()
    let before = model.hits
    #expect(before.count > 1)
    // The plugin refuses a closed document's clear.
    try await viewer.close(document)
    await model.clearButtonTapped()
    expectNoDifference(model.error?.code, .instanceClosed)
    expectNoDifference(model.hits, before)
    expectNoDifference(model.hitCount, before.count)
    expectNoDifference(model.status, .complete)
    try await viewer.destroy()
  }

  @Test func activeHitChangesFromTheCapabilityReachTheModel() async throws {
    let (model, search) = try await model()
    model.text = "the"
    await model.searchSubmitted()
    let task = Task { await model.task() }
    defer { task.cancel() }
    _ = try await search.goToHit(2)
    let deadline = ContinuousClock.now + .seconds(10)
    while model.activeHitIndex != 2, ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(20))
    }
    expectNoDifference(model.activeHitIndex, 2)
  }

  @Test func theHighlightFollowsTheSearchSettings() async throws {
    let (model, search) = try await model()
    expectNoDifference(
      model.highlight,
      SearchHighlightSettings(color: "#ffd500", activeColor: "#ff9632", blendMode: .multiply))
    let task = Task { await model.task() }
    defer { task.cancel() }
    try await search.updateSettings(
      SearchSettingsPatch(highlight: SearchHighlightPatch(color: "#00ff00")))
    let deadline = ContinuousClock.now + .seconds(10)
    while model.highlight.color != "#00ff00", ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(20))
    }
    expectNoDifference(model.highlight.color, "#00ff00")
    expectNoDifference(model.highlight.activeColor, "#ff9632")
  }

  @Test func aNewModelHasNoSearch() async throws {
    let (model, _) = try await model()
    expectNoDifference(model.status, .idle)
    expectNoDifference(model.activeHitIndex, nil)
    expectNoDifference(model.hitCount, 0)
    expectNoDifference(model.progress, SearchProgress(pagesSearched: 0, pageCount: 0))
    expectNoDifference(model.hits, [])
    expectNoDifference(model.error, nil)
  }

  @Test func aSearchRunElsewhereReachesTheObservingModel() async throws {
    let (model, search) = try await model()
    let observing = Task { await model.task() }
    defer { observing.cancel() }
    _ = try await search.search(SearchQuery(text: "the"))
    let hitCount: Int = try await search.hitCount()
    #expect(hitCount > 1)
    try await expectObserved({ model.hitCount }, equals: hitCount) {}
    try await expectObserved({ model.status }, equals: try await search.status()) {}
    let progress = try await search.progress()
    let activeHitIndex: Int? = try await search.activeHitIndex()
    expectNoDifference(model.progress, progress)
    expectNoDifference(model.activeHitIndex, activeHitIndex)
    expectNoDifference(model.hits.count, hitCount)
    let page = try #require(model.hits.first).page
    let onPage: Int = try await search.hitCount(on: page)
    expectNoDifference(model.hitCount(on: page), onPage)
    try await expectObserved({ model.hitCount }, equals: 0) { try await search.clear() }
    expectNoDifference(model.hitCount(on: page), 0)
    expectNoDifference(model.hits, [])
  }

  @Test func aCancelledTaskReleasesTheModel() async throws {
    weak var released: SearchModel?
    do {
      let (model, search) = try await model()
      released = model
      let observing = Task { await model.task() }
      _ = try await search.search(SearchQuery(text: "the"))
      let hitCount: Int = try await search.hitCount()
      try await expectObserved({ model.hitCount }, equals: hitCount) {}
      observing.cancel()
      await observing.value
    }
    #expect(released == nil)
  }

  @Test func anOlderReadCannotOverwriteANewerOne() async throws {
    let (model, _) = try await model()
    let (reached, release) = holdingFirstRead(of: model.snapshots)
    let stale = Task { await model.refresh() }
    var held = reached.makeAsyncIterator()
    _ = await held.next()
    model.text = "the"
    await model.searchSubmitted()
    let hitCount = model.hitCount
    #expect(hitCount > 1)
    release()
    await stale.value
    expectNoDifference(model.hitCount, hitCount)
    expectNoDifference(model.status, .complete)
    expectNoDifference(model.activeHitIndex, 0)
  }
}
