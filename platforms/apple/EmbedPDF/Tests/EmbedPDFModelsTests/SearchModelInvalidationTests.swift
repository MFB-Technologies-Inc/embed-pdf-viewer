import CustomDump
import EmbedPDF
@_spi(Testing) import EmbedPDFModels
import Foundation
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct SearchModelInvalidationTests {
  /// Holds its caller at `wait()` until `release()`, and tells `reached()`
  /// once a caller is there.
  @MainActor
  final class Gate {
    private let arrivals = AsyncStream<Void>.makeStream()
    private let releases = AsyncStream<Void>.makeStream()

    func wait() async {
      arrivals.continuation.yield(())
      for await _ in releases.stream { break }
    }

    func reached() async {
      for await _ in arrivals.stream { break }
    }

    func release() { releases.continuation.finish() }
  }

  /// A failed hit step's refresh reads the hits. A page move then reorders
  /// them, keeping their count, and a resubmitted search starts a second
  /// refresh. The step's refresh lands before the second one decides whether
  /// to reread the list, which it must still do.
  @Test
  func anOlderRefreshThatLandsFirstLeavesTheNewerOnesRereadDue() async throws {
    let viewer = try PDFViewer(ViewerConfig(search: SearchConfig(), pageEdit: true))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture())
    let search = try await viewer.search(for: document)
    let model = SearchModel(search: search)
    model.text = "the"
    await model.searchSubmitted()
    let before = model.hits
    let page = try #require(before.first).page

    let older = Gate()
    model.refreshReadFinished = {
      model.refreshReadFinished = nil
      await older.wait()
    }
    let step = Task { await model.goToHit(-1) }
    await older.reached()

    // The plugin reruns the query by itself after the move. Its end is
    // awaited, so no rerun changes the hits or the status later on.
    let events = search.events
    _ = try await viewer.pageEdit(for: document).movePages([page], to: .end)
    for await case .completed in events { break }

    let newer = Gate()
    model.hitListCheckReached = {
      model.hitListCheckReached = nil
      await newer.wait()
    }
    let submission = Task { await model.searchSubmitted() }
    await newer.reached()
    older.release()
    await step.value
    // The older refresh landed: the model still holds the old order.
    expectNoDifference(model.hits, before)
    newer.release()
    await submission.value

    let kernel = try await search.hits()
    expectNoDifference(kernel.count, before.count)
    #expect(kernel != before)
    expectNoDifference(model.hits, kernel)
    try await viewer.destroy()
  }
}
