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
      let sync: DocumentSync
      let annotations: AnnotationCapability
      let page: PageRef
    }

    func started() async throws -> PDFViewer {
      let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", pageEdit: true))
      try await viewer.start()
      return viewer
    }

    func copy(
      in viewer: PDFViewer, of file: String = "report", sync: Bool = true, namePrefix: String? = nil
    ) async throws -> Copy {
      let document = try await viewer.open(
        Fixture.data(file), sync: sync, annotationNamePrefix: namePrefix)
      return Copy(
        document: document, sync: viewer.sync(for: document),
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
      let plain = try await copy(in: viewer, sync: false)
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
  }
}
