import CustomDump
@_spi(Testing) import EmbedPDF
import Foundation
import Testing

/// A ``SyncStorage`` that keeps each slot as a JSON file in a folder, as an
/// app's own store might: one writer per slot, compare-and-set commits, and
/// each table in insertion order.
final class FileSyncStorage: SyncStorage, @unchecked Sendable {
  struct Row: Codable, Equatable { var key: String; var json: String; var deleted: Bool }
  struct Waiting: Codable, Equatable { var key: String; var position: UInt64; var submissionId: String; var changeJson: String }
  struct Bytes: Codable, Equatable { var id: String; var bytes: Data }
  struct Slot: Codable {
    var version: UInt32
    var owner: String
    var generation: String
    var effective: [Row] = []
    var keptAside: [Row] = []
    var pending: [Waiting] = []
    var resources: [Bytes] = []
  }

  /// What one commit does in place of storing at once: throw, answer
  /// `.stale` or `.aborted` without writing, or wait `late` first, ignoring
  /// the host's cancellation as a store that can't stop a write would, then
  /// give `answer` or, without one, store.
  enum Commit: Sendable {
    case fail
    case answer(SyncCommitOutcome)
    case late(Duration, answer: SyncCommitOutcome? = nil)
  }

  let folder: URL
  let options: SyncStorageOptions
  private let lock = NSLock()
  private var holders: [String: UInt64] = [:]
  private var reservations: UInt64 = 0
  private var failing = false
  private var plan: [Commit] = []
  /// The scope of the last reservation asked for.
  private(set) var lastScope: SyncCheckpointScope?
  private(set) var commits = 0
  /// The generation of every batch a commit was asked to store, in order.
  private(set) var generations: [String] = []
  /// How many `late` commits found their task cancelled when they woke.
  private(set) var cancelledLate = 0
  /// One element each time a commit the plan answers starts.
  let started: AsyncStream<Void>
  private let start: AsyncStream<Void>.Continuation

  init(options: SyncStorageOptions = SyncStorageOptions()) throws {
    self.options = options
    (started, start) = AsyncStream<Void>.makeStream()
    folder = FileManager.default.temporaryDirectory.appending(path: "sync-storage-\(UUID().uuidString)")
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
  }

  deinit { try? FileManager.default.removeItem(at: folder) }

  /// Whether every commit throws from now on.
  func failCommits(_ fail: Bool) { lock.withLock { failing = fail } }

  /// The next commits, one each; after them commits store as usual.
  func plan(_ commits: [Commit]) { lock.withLock { plan = commits } }

  func file(of scope: SyncCheckpointScope) -> URL {
    folder.appending(path: "\(scope.userId)-\(scope.base.sha256)-\(scope.base.layerSha256 ?? "none").json")
  }

  func acquire(_ scope: SyncCheckpointScope) async throws -> (any SyncStorageSession)? {
    let name = file(of: scope).lastPathComponent
    lock.withLock { lastScope = scope }
    let reservation: UInt64? = lock.withLock {
      guard holders[name] == nil else { return nil }
      reservations += 1
      holders[name] = reservations
      return reservations
    }
    return reservation.map { Session(storage: self, scope: scope, reservation: $0) }
  }

  func read(_ scope: SyncCheckpointScope) throws -> Slot? {
    let url = file(of: scope)
    guard FileManager.default.fileExists(atPath: url.path()) else { return nil }
    return try JSONDecoder().decode(Slot.self, from: Data(contentsOf: url))
  }

  struct Session: SyncStorageSession {
    let storage: FileSyncStorage
    let scope: SyncCheckpointScope
    let reservation: UInt64

    var name: String { storage.file(of: scope).lastPathComponent }

    func load() async throws -> SyncCheckpoint? {
      guard let slot = try storage.read(scope) else { return nil }
      let record = { (row: Row) in SyncRecord(key: nil, deleted: row.deleted, json: row.json) }
      return SyncCheckpoint(
        format: "embedpdf/sync-checkpoint", version: slot.version, base: scope.base, userId: scope.userId,
        generation: slot.generation, effective: slot.effective.map(record), keptAside: slot.keptAside.map(record),
        pending: slot.pending.map {
          StoredSyncSubmission(position: $0.position, submissionId: $0.submissionId, changeJson: $0.changeJson)
        },
        resources: slot.resources.map { SyncResource(id: $0.id, bytes: $0.bytes) })
    }

    func commit(_ batch: SyncStorageBatch) async throws -> SyncCommitOutcome {
      let planned: Commit? = storage.lock.withLock {
        storage.commits += 1
        storage.generations.append(batch.generation)
        return storage.plan.isEmpty ? nil : storage.plan.removeFirst()
      }
      if planned != nil { storage.start.yield() }
      switch planned {
      case .fail: throw CocoaError(.fileWriteUnknown)
      case .answer(let outcome): return outcome
      case .late(let delay, let answer):
        await withCheckedContinuation { (woken: CheckedContinuation<Void, Never>) in
          let ms = Int(delay.components.seconds * 1000 + delay.components.attoseconds / 1_000_000_000_000_000)
          DispatchQueue.global().asyncAfter(deadline: .now() + .milliseconds(ms)) { woken.resume() }
        }
        if Task.isCancelled { storage.lock.withLock { storage.cancelledLate += 1 } }
        if let answer { return answer }
      case nil: break
      }
      return try storage.lock.withLock {
        if storage.failing { throw CocoaError(.fileWriteUnknown) }
        guard storage.holders[name] == reservation else { return .stale }
        let current = try storage.read(scope)
        if let current {
          if current.version != batch.version { return .stale }
          if current.generation == batch.generation && current.owner == batch.owner { return .stored }
        }
        if current?.generation != batch.expected { return .stale }
        var slot = current ?? Slot(version: batch.version, owner: batch.owner, generation: batch.generation)
        if let changes = batch.changes {
          if slot.owner != batch.owner { return .stale }
          for entry in changes.effective { Self.put(&slot.effective, entry) }
          for entry in changes.keptAside { Self.put(&slot.keptAside, entry) }
          for entry in changes.pending {
            slot.pending.removeAll { $0.key == entry.key }
            if let waiting = entry.submission {
              slot.pending.append(
                Waiting(key: entry.key, position: waiting.position, submissionId: waiting.submissionId, changeJson: waiting.changeJson))
            }
          }
          for resource in changes.resources where !slot.resources.contains(where: { $0.id == resource.id }) {
            slot.resources.append(Bytes(id: resource.id, bytes: resource.bytes))
          }
          slot.resources.removeAll { changes.released.contains($0.id) }
        } else {
          slot.version = batch.version
          slot.owner = batch.owner
        }
        slot.generation = batch.generation
        try JSONEncoder().encode(slot).write(to: storage.file(of: scope), options: .atomic)
        return .stored
      }
    }

    /// A row replaced where it stands, added last, or removed.
    static func put(_ rows: inout [Row], _ entry: SyncCheckpointEntry) {
      let row = entry.record.map { Row(key: entry.key, json: $0.json, deleted: $0.deleted) }
      if let at = rows.firstIndex(where: { $0.key == entry.key }) {
        if let row { rows[at] = row } else { rows.remove(at: at) }
      } else if let row {
        rows.append(row)
      }
    }

    func release() throws {
      storage.lock.withLock {
        if storage.holders[name] == reservation { storage.holders[name] = nil }
      }
    }
  }
}

extension BaseSuite {
  /// A ``SyncStorage`` of the app's own: upstream's storage conformance
  /// cases (`runSyncStorageConformance.ts`) over ``FileSyncStorage``, and the
  /// viewer storing, restoring and recovering through it.
  @Suite
  struct SyncStorageTests {
    static let scope = SyncCheckpointScope(
      base: SyncBase(sha256: String(repeating: "a", count: 64), sizeBytes: 2048, layerSha256: nil), userId: "ann")
    static let claim = SyncStorageBatch(version: 1, owner: "writer", generation: "g1", expected: nil, changes: nil)

    static func batch(_ owner: String, _ expected: String, _ generation: String, _ changes: SyncCheckpointChanges?)
      -> SyncStorageBatch
    {
      SyncStorageBatch(version: 1, owner: owner, generation: generation, expected: expected, changes: changes)
    }

    static func changes(
      effective: [SyncCheckpointEntry] = [], keptAside: [SyncCheckpointEntry] = [],
      pending: [SyncStoredSubmissionEntry] = [], resources: [SyncResource] = [], released: [String] = []
    ) -> SyncCheckpointChanges {
      SyncCheckpointChanges(
        effective: effective, keptAside: keptAside, pending: pending, resources: resources, released: released)
    }

    /// A deleted annotation `name` on page 3, by `ann`, at revision `n`.
    static func deletion(_ name: String, n: Int = 1) -> SyncRecord {
      let json = #"{"type":"annotation","key":{"kind":"named","page":{"kind":"objectNumber","objectNumber":3},"name":"\#(name)"},"rev":{"n":\#(n),"session":"writer"},"data":null,"owner":{"userId":"ann","author":null,"groupId":null,"createdBy":null},"resources":{}}"#
      return SyncRecord(key: nil, deleted: true, json: json)
    }

    static func submission(_ id: String, _ position: UInt64, _ row: SyncRecord) -> StoredSyncSubmission {
      let change = #"{"format":"embedpdf/sync-change","version":1,"base":{"sha256":"\#(scope.base.sha256)","sizeBytes":2048},"opId":"\#(id)","records":[\#(row.json)],"resources":[]}"#
      return StoredSyncSubmission(position: position, submissionId: id, changeJson: change)
    }

    // ts: packages/engine/core/src/conformance/runSyncStorageConformance.ts, `exclusive claim, idempotent retry, stale generation and owner`
    @Test
    func exclusiveClaimIdempotentRetryStaleGenerationAndOwner() async throws {
      let store = try FileSyncStorage()
      let first = try #require(try await store.acquire(Self.scope))
      let absent = try await first.load()
      #expect(absent == nil, "a new slot is absent")
      let other = try await store.acquire(Self.scope)
      try other?.release()
      #expect(other == nil, "a second writer must not acquire a held slot")
      let claimed = try await first.commit(Self.claim)
      expectNoDifference(claimed, .stored)
      let repeated = try await first.commit(Self.claim)
      expectNoDifference(repeated, .stored, "a repeated claim is stored")
      var stale = Self.claim
      stale.generation = "stale"
      let refused = try await first.commit(stale)
      expectNoDifference(refused, .stale)
      try first.release()

      let next = try #require(try await store.acquire(Self.scope))
      let loaded = try await next.load()?.generation
      expectNoDifference(loaded, "g1")
      let handed = try await next.commit(Self.batch("next", "g1", "g2", nil))
      expectNoDifference(handed, .stored)
      let byAnother = try await next.commit(Self.batch("writer", "g2", "g3", Self.changes()))
      expectNoDifference(byAnother, .stale, "an edit by another owner")
      let kept = try await next.load()?.generation
      expectNoDifference(kept, "g2")
      try next.release()
    }

    // ts: packages/engine/core/src/conformance/runSyncStorageConformance.ts, `updates keep insertion order, removals append on reinsertion and submissions keep their positions`
    @Test
    func updatesKeepInsertionOrderRemovalsAppendOnReinsertionAndSubmissionsKeepTheirPositions() async throws {
      let store = try FileSyncStorage()
      let z = Self.deletion("z")
      let a = Self.deletion("a")
      let newZ = Self.deletion("z", n: 2)
      let zk = "named:3:z"
      let ak = "named:3:a"
      let first = Self.submission("z", 3, z)
      let second = Self.submission("a", 7, a)
      let id = "sha256-ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
      let resource = SyncResource(id: id, bytes: Data([97, 98, 99]))
      let initial = Self.batch(
        "writer", "g1", "g2",
        Self.changes(
          effective: [SyncCheckpointEntry(key: zk, record: z), SyncCheckpointEntry(key: ak, record: a)],
          pending: [
            SyncStoredSubmissionEntry(key: "z", submission: first), SyncStoredSubmissionEntry(key: "a", submission: second),
          ],
          resources: [resource]))

      let session = try #require(try await store.acquire(Self.scope))
      var outcomes = [try await session.commit(Self.claim), try await session.commit(initial)]
      outcomes.append(try await session.commit(initial))
      outcomes.append(
        try await session.commit(
          Self.batch(
            "writer", "g2", "g3",
            Self.changes(
              effective: [SyncCheckpointEntry(key: zk, record: newZ)],
              keptAside: [SyncCheckpointEntry(key: zk, record: z)]))))
      expectNoDifference(outcomes, [.stored, .stored, .stored, .stored], "a retried batch is stored")
      try session.release()

      let reopened = try #require(try await store.acquire(Self.scope))
      let loaded = try #require(try await reopened.load())
      expectNoDifference(loaded.format, "embedpdf/sync-checkpoint")
      expectNoDifference(loaded.version, 1)
      expectNoDifference(loaded.base, Self.scope.base)
      expectNoDifference(loaded.userId, "ann")
      expectNoDifference(loaded.generation, "g3")
      expectNoDifference(loaded.effective.map(\.json), [newZ.json, a.json])
      expectNoDifference(loaded.keptAside.map(\.json), [z.json])
      expectNoDifference(loaded.pending, [first, second])
      expectNoDifference(loaded.resources, [resource])
      var later = [try await reopened.commit(Self.batch("resumed", "g3", "g4", nil))]
      later.append(
        try await reopened.commit(
          Self.batch(
            "resumed", "g4", "g5",
            Self.changes(
              effective: [SyncCheckpointEntry(key: zk, record: nil)], keptAside: [SyncCheckpointEntry(key: zk, record: nil)],
              pending: [SyncStoredSubmissionEntry(key: "z", submission: nil)], released: [id]))))
      later.append(
        try await reopened.commit(
          Self.batch("resumed", "g5", "g6", Self.changes(effective: [SyncCheckpointEntry(key: zk, record: z)]))))
      expectNoDifference(later, [.stored, .stored, .stored])
      let last = try #require(try await reopened.load())
      expectNoDifference(last.generation, "g6")
      expectNoDifference(last.effective.map(\.json), [a.json, z.json], "a removed key comes back last")
      expectNoDifference(last.keptAside, [])
      expectNoDifference(last.pending, [second])
      expectNoDifference(last.resources, [], "a released resource is gone")
      try reopened.release()
    }

    func started() async throws -> PDFViewer {
      let viewer = try PDFViewer(
        ViewerConfigBuilder().identity(SyncIdentity(userId: "reviewer")).interaction().annotation())
      try await viewer.start()
      return viewer
    }

    func square(on document: DocumentInfo, in viewer: PDFViewer) async throws -> AnnotationRef {
      let page = try #require(try await viewer.pages(of: document).first).page
      return try await viewer.annotations(for: document).create(SyncTests.square, on: page)
    }

    /// An edit is in the file before it resolves, and the next open of the
    /// same file restores it and its submission.
    @Test
    func anEditIsStoredAndRestoredWhenTheDocumentOpensAgain() async throws {
      let viewer = try await started()
      let storage = try FileSyncStorage()
      let document = try await viewer.open(Fixture.data("report"), sync: .server, syncStorage: storage)
      let status = try await #require(try await viewer.serverSync(for: document).recovery()).status()
      expectNoDifference(status.state, .active)
      _ = try await square(on: document, in: viewer)
      let submitted = try await viewer.serverSync(for: document).pending().map(\.submissionId)
      expectNoDifference(submitted.count, 1)
      try await viewer.close(document)

      let again = try await viewer.open(Fixture.data("report"), sync: .server, syncStorage: storage)
      let restored = try await viewer.serverSync(for: again).pending().map(\.submissionId)
      expectNoDifference(restored, submitted)
      let listed = try await viewer.annotations(for: again).list().count
      expectNoDifference(listed, 1)
      try await viewer.destroy()
    }

    /// A commit that throws refuses the edit and leaves the document to
    /// reopen. `retry()` stores the same update, and the submission is kept.
    @Test
    func aCommitThatFailsNeedsRecoveryAndRetryStoresIt() async throws {
      let viewer = try await started()
      let storage = try FileSyncStorage()
      let document = try await viewer.open(Fixture.data("report"), sync: .server, syncStorage: storage)
      let recovery = try #require(try await viewer.serverSync(for: document).recovery())
      storage.failCommits(true)
      let refused = await #expect(throws: PDFError.self) { try await square(on: document, in: viewer) }
      expectNoDifference(refused?.code, .recoveryRequired)
      let afterRefusal = try await viewer.annotations(for: document).list().count
      expectNoDifference(afterRefusal, 0, "the refused edit is not in the PDF")
      let failed = try await recovery.status()
      expectNoDifference(failed.state, .reopen)
      #expect(failed.canRetry && failed.canDownloadCopy)
      let copy = try await recovery.downloadCopy()
      #expect(copy.starts(with: Data("%PDF".utf8)))

      storage.failCommits(false)
      try await recovery.retry()
      let scope = try #require(storage.lastScope)
      let slot = try #require(try storage.read(scope))
      expectNoDifference(slot.pending.count, 1, "the edit's submission is kept")
      expectNoDifference(slot.effective.count, 1)
      let afterRetry = try await viewer.annotations(for: document).list().count
      expectNoDifference(afterRetry, 0, "retry() stores the update without replaying the edit")
      try await viewer.destroy()
    }

    /// A commit answered `.stale` lost the slot: the edit is refused at once,
    /// with no automatic retry and no wait even while a `failures()` stream
    /// is open, and there's nothing left to retry.
    @Test
    func aStaleCommitRefusesTheEditWithNothingToRetry() async throws {
      let viewer = try await started()
      let storage = try FileSyncStorage()
      let document = try await viewer.open(Fixture.data("report"), sync: .server, syncStorage: storage)
      let recovery = try #require(try await viewer.serverSync(for: document).recovery())
      _ = try await recovery.failures()
      let commits = storage.commits
      storage.plan([.answer(.stale)])
      let refused = await #expect(throws: PDFError.self) { try await square(on: document, in: viewer) }
      expectNoDifference(refused?.code, .recoveryRequired)
      expectNoDifference(storage.commits - commits, 1, "a stale answer isn't retried")
      let listed = try await viewer.annotations(for: document).list().count
      expectNoDifference(listed, 0, "the refused edit is not in the PDF")
      let status = try await recovery.status()
      expectNoDifference(status.state, .reopen)
      #expect(!status.canRetry)
      let retried = await #expect(throws: PDFError.self) { try await recovery.retry() }
      expectNoDifference(retried?.code, .noStorageRetry)
      let after = try await viewer.annotations(for: document).list().count
      expectNoDifference(after, 0)
      try await viewer.destroy()
    }

    /// The edit's first commit and its automatic retry both fail as
    /// `failing` says, with a `failures()` stream open: the status reads
    /// `.retrying` during the second, the stream hears `heard`, the status
    /// reads `.failed` while the edit waits (it's in the document, not yet
    /// answered), and `retry()` stores the same batch a third time and
    /// resumes the edit, which is in the PDF once, not replayed.
    func editWaitsThroughTwoFailuresAndRetryResumesIt(
      _ storage: FileSyncStorage, _ failing: [FileSyncStorage.Commit], heard expected: SyncFailureOutcome
    ) async throws {
      let viewer = try await started()
      let document = try await viewer.open(Fixture.data("report"), sync: .server, syncStorage: storage)
      let recovery = try #require(try await viewer.serverSync(for: document).recovery())
      var failures = try await recovery.failures().makeAsyncIterator()
      var starts = storage.started.makeAsyncIterator()
      let commits = storage.commits
      storage.plan(failing)
      let edit = Task { try await square(on: document, in: viewer) }

      _ = await starts.next()
      _ = await starts.next()
      let retrying = try await recovery.status().state
      expectNoDifference(retrying, .retrying, "the automatic retry runs")
      let heard = await failures.next()
      expectNoDifference(heard, expected)
      let failed = try await recovery.status()
      expectNoDifference(failed.state, .failed)
      #expect(failed.canRetry)
      let waiting = try await viewer.annotations(for: document).list().count
      expectNoDifference(waiting, 1, "the waiting edit is in the document, not refused")

      try await recovery.retry()
      _ = try await edit.value
      let resumed = try await recovery.status().state
      expectNoDifference(resumed, .active)
      let tried = Array(storage.generations.dropFirst(commits))
      expectNoDifference(tried.count, 3)
      expectNoDifference(Set(tried).count, 1, "every attempt stores the same batch")
      let listed = try await viewer.annotations(for: document).list().count
      expectNoDifference(listed, 1, "the edit lands once, not replayed")
      let pending = try await viewer.serverSync(for: document).pending().count
      expectNoDifference(pending, 1)
      let scope = try #require(storage.lastScope)
      let slot = try #require(try storage.read(scope))
      expectNoDifference(slot.pending.count, 1)
      try await viewer.destroy()
    }

    /// A commit answered `.aborted` stored nothing, so the edit waits for
    /// `retry()` and the stream hears `.aborted`.
    @Test
    func anAbortedCommitWaitsForRetry() async throws {
      // The automatic retry answers late, so the test sees `.retrying`.
      try await editWaitsThroughTwoFailuresAndRetryResumesIt(
        try FileSyncStorage(), [.answer(.aborted), .late(.milliseconds(500), answer: .aborted)], heard: .aborted)
    }

    /// A commit past `storageTimeoutMs` is cancelled and its late answer
    /// dropped: the storage may or may not hold the batch, so the stream
    /// hears `.unknown`, and the same batch stored again is idempotent.
    @Test
    func aCommitPastTheStorageTimeoutIsCancelledAndWaitsForRetry() async throws {
      let storage = try FileSyncStorage(options: SyncStorageOptions(storageTimeoutMs: 1000))
      try await editWaitsThroughTwoFailuresAndRetryResumesIt(
        storage, [.late(.milliseconds(1500)), .late(.milliseconds(1500))], heard: .unknown)
      #expect(storage.cancelledLate >= 1, "the host cancels a commit past its deadline")
    }
  }
}
