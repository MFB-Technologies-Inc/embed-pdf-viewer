import CustomDump
@_spi(Testing) import EmbedPDF
import Foundation
import Testing

extension BaseSuite {
  /// `doc.sync` through ``DocumentSync``: the checks every wrapper makes.
  @Suite struct SyncTests {
    static let square = #"{"subtype": "square", "box": {"x": 72, "y": 72, "width": 100, "height": 50}}"#

    struct Copy {
      let document: DocumentInfo
      let sync: ClientDocumentSync
      let annotations: AnnotationCapability
      let page: PageRef
    }

    func started() async throws -> PDFViewer {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", pageEdit: true))
      try await viewer.start()
      return viewer
    }

    func copy(
      in viewer: PDFViewer, of file: String = "report", sync: OpenSync? = .client, namePrefix: String? = nil
    ) async throws -> Copy {
      let document = try await viewer.open(
        Fixture.data(file), sync: sync, annotationNamePrefix: namePrefix)
      return Copy(
        document: document, sync: viewer.clientSync(for: document),
        annotations: try await viewer.annotations(for: document),
        page: try #require(try await viewer.pages(of: document).first).page)
    }

    /// The change a square drawn on `copy` sends, and the square.
    func squareChange(on copy: Copy) async throws -> (SyncChange, AnnotationRef) {
      var changes = try await copy.sync.observeChanges().makeAsyncIterator()
      let square = try await copy.annotations.create(Self.square, on: copy.page)
      return (try #require(await changes.next()), square)
    }

    /// Whether `stream` finishes by itself within ten seconds.
    func finishes<Element: Sendable>(_ stream: AsyncStream<Element>) async -> Bool {
      await withTaskGroup(of: Bool.self) { group in
        group.addTask {
          for await _ in stream {}
          return !Task.isCancelled
        }
        group.addTask {
          try? await Task.sleep(for: .seconds(10))
          return false
        }
        let finished = await group.next() ?? false
        group.cancelAll()
        return finished
      }
    }

    @Test func optInOffAnswersSyncDisabled() async throws {
      let viewer = try await started()
      let plain = try await copy(in: viewer, sync: nil)
      let snapshot = await #expect(throws: PDFError.self) { try await plain.sync.snapshot() }
      expectNoDifference(snapshot?.code, .syncDisabled)
      let changes = await #expect(throws: PDFError.self) { try await plain.sync.observeChanges() }
      expectNoDifference(changes?.code, .syncDisabled)
      try await viewer.destroy()
    }

    @Test func aRecordFromOneDocumentAppliedToASecondCopyShowsTheAnnotation() async throws {
      let viewer = try await started()
      let first = try await copy(in: viewer)
      let second = try await copy(in: viewer)
      let (change, square) = try await squareChange(on: first)
      let key = try #require(try await first.sync.keyOf(square))
      expectNoDifference(change.records.map(\.key), [key])
      let before = try await second.sync.refOf(key)
      expectNoDifference(before, nil)
      // As an app moves it: through the text form.
      let result = try await second.sync.apply(
        DocumentSync.parseChange(DocumentSync.stringifyChange(change)))
      expectNoDifference(result.applied.map(\.key), [key])
      expectNoDifference(result.dropped, [])
      let shown = try #require(try await second.sync.refOf(key))
      let listed = try await second.annotations.list().map(\.annotationRef)
      expectNoDifference(listed, [shown])
      let snapshot = try await second.sync.snapshot()
      expectNoDifference(snapshot.records.map(\.key), [key])
      try await viewer.destroy()
    }

    @Test func anAuthorWithoutRightsIsRefused() async throws {
      let viewer = try await started()
      let first = try await copy(in: viewer)
      let second = try await copy(in: viewer)
      let (change, _) = try await squareChange(on: first)
      let reader = SyncAuthor(
        identity: SyncIdentity(userId: "reader"), scope: ["annotations:update:self"])
      let ofChange = try await second.sync.apply(change, author: reader)
      let ofSnapshot = try await second.sync.apply(first.sync.snapshot(), author: reader)
      for result in [ofChange, ofSnapshot] {
        expectNoDifference(result.applied, [])
        expectNoDifference(result.dropped.map(\.reason), [.permissionDenied])
        expectNoDifference(result.dropped.map(\.authorId), ["reader"])
      }
      let records = try await second.sync.snapshot().records
      expectNoDifference(records, [])
      let listed = try await second.annotations.list()
      expectNoDifference(listed, [])
      try await viewer.destroy()
    }

    @Test func theStreamEndsWhenItsDocumentCloses() async throws {
      let viewer = try await started()
      let closing = try await copy(in: viewer)
      let other = try await copy(in: viewer)
      let ending = try await closing.sync.observeChanges()
      let others = try await other.sync.observeChanges()
      try await viewer.close(closing.document)
      #expect(await finishes(ending))
      // The other document's goes on, until the viewer is destroyed.
      _ = try await other.annotations.create(Self.square, on: other.page)
      var iterator = others.makeAsyncIterator()
      let change = await iterator.next()
      expectNoDifference(change?.records.count, 1)
      try await viewer.destroy()
      #expect(await finishes(others))
    }

    @Test func aSnapshotAppliedToASecondCopyShowsTheAnnotation() async throws {
      let viewer = try await started()
      let first = try await copy(in: viewer)
      let second = try await copy(in: viewer)
      let square = try await first.annotations.create(Self.square, on: first.page)
      let key = try #require(try await first.sync.keyOf(square))
      let result = try await second.sync.apply(first.sync.snapshot())
      expectNoDifference(result.applied.map(\.key), [key])
      expectNoDifference(result.dropped, [])
      let shown = try #require(try await second.sync.refOf(key))
      let listed = try await second.annotations.list().map(\.annotationRef)
      expectNoDifference(listed, [shown])
      try await viewer.destroy()
    }

    @Test func theNamePrefixStartsTheNameOfAnAnnotationTheDocumentMakes() async throws {
      let viewer = try await started()
      let copy = try await copy(in: viewer, namePrefix: "alice:")
      let square = try await copy.annotations.create(Self.square, on: copy.page)
      let key = try await copy.sync.keyOf(square)
      guard case let .named(_, name) = key else {
        Issue.record("not a named key: \(String(describing: key))")
        return
      }
      #expect(name.hasPrefix("alice:") && name.count > "alice:".count, "\(name)")
      try await viewer.destroy()
    }

    @Test func aChangeOfAnotherFileIsRefusedAsOtherVersion() async throws {
      let viewer = try await started()
      let first = try await copy(in: viewer)
      let other = try await copy(in: viewer, of: "colors")
      let (change, _) = try await squareChange(on: first)
      let error = await #expect(throws: PDFError.self) { try await other.sync.apply(change) }
      expectNoDifference(error?.code, .otherVersion)
      try await viewer.destroy()
    }

    @Test func aPageEditRefusesEveryExchangeAsNeedsNewBase() async throws {
      let viewer = try await started()
      let first = try await copy(in: viewer)
      let second = try await copy(in: viewer)
      let (change, _) = try await squareChange(on: first)
      _ = try await viewer.pageEdit(for: second.document).rotate([second.page], by: .clockwise)
      let applied = await #expect(throws: PDFError.self) { try await second.sync.apply(change) }
      expectNoDifference(applied?.code, .needsNewBase)
      let read = await #expect(throws: PDFError.self) { try await second.sync.snapshot() }
      expectNoDifference(read?.code, .needsNewBase)
      try await viewer.destroy()
    }

    @Test func anApplyWithAnOriginPublishesTheAnnotation() async throws {
      let viewer = try await started()
      let first = try await copy(in: viewer)
      let second = try await copy(in: viewer)
      let (change, _) = try await squareChange(on: first)
      let events = second.annotations.events
      let origin = SyncApplyOrigin(
        sessionId: "peer-1", at: "2026-12-14T10:00:00.000Z", serverSequence: 7)
      // No public annotation event carries an origin, so this checks what
      // crosses; `an_applied_origin_reaches_the_published_event` in
      // `crates/epdf-viewer-host/src/sync.rs` checks the rest of the way.
      expectNoDifference(DocumentSync.applyOptions(author: nil, origin: origin).origin, origin)
      _ = try await second.sync.apply(change, origin: origin)
      var created: AnnotationRef?
      for await event in events {
        guard case let .created(event) = event else { continue }
        created = event.annotationInfo.annotationRef
        break
      }
      let listed = try await second.annotations.list().map(\.annotationRef)
      expectNoDifference(listed, [created])
      try await viewer.destroy()
    }

    @Test func anApplyMadeInACancelledTaskWritesNothing() async throws {
      let viewer = try await started()
      let first = try await copy(in: viewer)
      let second = try await copy(in: viewer)
      let (change, _) = try await squareChange(on: first)
      await expectCancelledBeforeItStarts { try await second.sync.apply(change) }
      let listed = try await second.annotations.list()
      expectNoDifference(listed, [])
      try await viewer.destroy()
    }

    /// The order a document was opened with decides its case, and a call of
    /// the other order is refused as `wrong-sync-order`.
    @Test func aCallOfTheOtherOrderIsRefusedAsWrongSyncOrder() async throws {
      let viewer = try await started()
      let client = try await viewer.open(Fixture.data("report"), sync: .client)
      let server = try await viewer.open(Fixture.data("report"), sync: .server)
      let plain = try await viewer.open(Fixture.data("report"))
      let orders = [
        try await viewer.sync(for: client).order, try await viewer.sync(for: server).order,
        try await viewer.sync(for: plain).order,
      ]
      expectNoDifference(orders, [.client, .server, nil])
      let pending = await #expect(throws: PDFError.self) { try await viewer.serverSync(for: client).pending() }
      expectNoDifference(pending?.code, .wrongSyncOrder)
      let hints = await #expect(throws: PDFError.self) { try await viewer.serverSync(for: client).observePending() }
      expectNoDifference(hints?.code, .wrongSyncOrder)
      let changes = await #expect(throws: PDFError.self) { try await viewer.clientSync(for: server).observeChanges() }
      expectNoDifference(changes?.code, .wrongSyncOrder)
      let off = await #expect(throws: PDFError.self) { try await viewer.serverSync(for: plain).pending() }
      expectNoDifference(off?.code, .syncDisabled)
      try await viewer.destroy()
    }

    /// The server's answer that confirms every record of `submission`.
    static func confirm(_ submission: SyncSubmission) -> SyncAnswer {
      SyncAnswer(
        base: submission.change.base, submissionId: submission.submissionId,
        records: submission.change.records, none: [], resources: submission.change.resources)
    }

    /// An edit waits as a submission until the server settles it. An answer
    /// that keeps the server's row refuses a later delete, and the square
    /// comes back.
    @Test func aServerSettlesOneSubmissionAndRefusesAnotherWhoseAnnotationReturns() async throws {
      let viewer = try await started()
      let document = try await viewer.open(Fixture.data("report"), sync: .server)
      guard case let .server(sync) = try await viewer.sync(for: document) else {
        Issue.record("not server order")
        return
      }
      let annotations = try await viewer.annotations(for: document)
      let page = try #require(try await viewer.pages(of: document).first).page
      var hints = try await sync.observePending().makeAsyncIterator()
      let square = try await annotations.create(Self.square, on: page)
      #expect(await hints.next() != nil)
      let created = try await sync.pending()
      expectNoDifference(created.map(\.change.records.count), [1])
      // The answer crosses as text, as a server's would.
      let confirmed = try DocumentSync.parseAnswer(DocumentSync.stringifyAnswer(Self.confirm(created[0])))
      let settled = try await sync.answer(confirmed)
      expectNoDifference(settled, .settled)
      let again = try await sync.answer(confirmed)
      expectNoDifference(again, .ignored)
      let left = try await sync.pending()
      expectNoDifference(left, [])

      try await annotations.delete(square)
      let deleted = try await sync.pending()
      expectNoDifference(deleted.map(\.change.records.first?.deleted), [true])
      let refusal = SyncAnswer(
        base: deleted[0].change.base, submissionId: deleted[0].submissionId,
        records: created[0].change.records, none: [], resources: created[0].change.resources)
      let refused = try await sync.answer(refusal)
      expectNoDifference(refused, .settled)
      let key = try #require(created[0].change.records.first?.key)
      let back = try await sync.refOf(key)
      #expect(back != nil)
      let listed = try await annotations.list().count
      expectNoDifference(listed, 1)
      try await viewer.destroy()
    }

    /// What a connection saw, in order.
    actor Log {
      var entries: [String] = []
      func add(_ entry: String) { entries.append(entry) }
    }

    /// One send held until `release()`.
    final class Gate: @unchecked Sendable {
      let released = DispatchSemaphore(value: 0)
      func wait() async { await withCheckedContinuation { c in DispatchQueue.global().async { self.released.wait(); c.resume() } } }
      func release() { released.signal() }
    }

    /// A close waits for the send the connection hasn't answered, then the
    /// connection aborts, then its cleanup runs, once.
    @Test func aCloseMidSendWaitsForTheSendThenEndsTheConnection() async throws {
      let log = Log()
      let gate = Gate()
      let viewer = try PDFViewer(
        ViewerConfigBuilder().interaction().annotation().sync(.client) { connection in
          guard case let .client(sync) = connection.sync else { throw PDFError(.invalidState, detail: "not client") }
          let sends = try await sync.observeSends()
          Task {
            for await send in sends {
              await log.add("send")
              await gate.wait()
              await log.add("sent")
              send.sent()
            }
          }
          return {
            await log.add(connection.isAborted ? "end after abort" : "end before abort")
          }
        })
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("report"))
      let page = try #require(try await viewer.pages(of: document).first).page
      _ = try await viewer.annotations(for: document).create(Self.square, on: page)
      while await !log.entries.contains("send") { try await Task.sleep(for: .milliseconds(10)) }
      let closing = Task { try await viewer.close(document) }
      try await Task.sleep(for: .milliseconds(300))
      let held = await log.entries
      expectNoDifference(held, ["send"])
      gate.release()
      try await closing.value
      let entries = await log.entries
      expectNoDifference(entries, ["send", "sent", "end after abort"])
      try await viewer.destroy()
    }

    /// A connect still running when the open is abandoned has its task
    /// cancelled, so a connect that never reads `isAborted` stops too.
    @Test func aConnectStillRunningIsCancelledWhenTheOpenIsAbandoned() async throws {
      let log = Log()
      let viewer = try PDFViewer(
        ViewerConfigBuilder().interaction().annotation().sync(.client) { _ in
          await log.add("connecting")
          do {
            try await Task.sleep(for: .seconds(30))
            await log.add("slept")
          } catch {
            await log.add("cancelled")
          }
          return nil
        })
      try await viewer.start()
      let opening = Task { try await viewer.open(Fixture.data("report")) }
      while await !log.entries.contains("connecting") { try await Task.sleep(for: .milliseconds(10)) }
      try await viewer.destroy()
      _ = await opening.result
      for _ in 0..<200 where await log.entries.count < 2 { try await Task.sleep(for: .milliseconds(10)) }
      let entries = await log.entries
      expectNoDifference(entries, ["connecting", "cancelled"])
    }

    /// A connect that throws fails the open with `operationFailed`, whatever
    /// it threw.
    @Test(arguments: [
      PDFError(.permissionDenied, detail: "the room is closed") as any Error,
      URLError(.cannotConnectToHost),
    ])
    func aConnectThatThrowsFailsTheOpenWithOperationFailed(thrown: any Error) async throws {
      let viewer = try PDFViewer(
        ViewerConfigBuilder().interaction().annotation().sync(.client) { _ in throw thrown })
      try await viewer.start()
      let refused = await #expect(throws: PDFError.self) { try await viewer.open(Fixture.data("report")) }
      expectNoDifference(refused?.code, .operationFailed)
      #expect(refused?.detail.hasPrefix("initial sync of") == true, "\(String(describing: refused))")
      try await viewer.destroy()
    }

    /// A cancelled `aborted()` returns at once, and a wait after it still
    /// returns when the connection aborts.
    @Test func aCancelledAbortWaitReturnsAndALaterOneStillSeesTheAbort() async throws {
      let connected = AsyncStream.makeStream(of: SyncConnection.self)
      let viewer = try PDFViewer(
        ViewerConfigBuilder().interaction().annotation().sync(.client) { connection in
          connected.continuation.yield(connection)
          return nil
        })
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("report"))
      var connections = connected.stream.makeAsyncIterator()
      let connection = try #require(await connections.next())
      let cancelled = Task { await connection.aborted() }
      cancelled.cancel()
      await cancelled.value
      #expect(!connection.isAborted)
      let waiting = Task { await connection.aborted() }
      try await viewer.close(document)
      await waiting.value
      #expect(connection.isAborted)
      try await viewer.destroy()
    }
  }
}
