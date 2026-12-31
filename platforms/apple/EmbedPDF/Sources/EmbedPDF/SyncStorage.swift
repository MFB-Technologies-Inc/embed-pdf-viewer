public import EmbedPDFBindings

/// Who a storage slot belongs to: one exact file and saved layer (`base`),
/// for one user (`userId`, the viewer's ``SyncIdentity``).
public typealias SyncCheckpointScope = EmbedPDFBindings.SyncCheckpointScope
/// How a document uses its ``SyncStorage``.
///
/// `requireExisting` refuses an absent slot with
/// ``PDFError/Code/missingCheckpoint``. Each deadline is whole milliseconds
/// from 1 to 2,147,483,647, else the open fails with
/// ``PDFError/Code/invalidInput`` before any slot is acquired:
/// `storageTimeoutMs` (each storage call, 30 seconds when `nil`),
/// `workerTimeoutMs` (each write, unlock check, restore or recovery copy,
/// 120 seconds) and `retryDecisionTimeoutMs` (how long a failed edit waits for
/// ``SyncRecovery/retry()``, 5 minutes).
public typealias SyncStorageOptions = EmbedPDFBindings.SyncStorageOptions
/// One row of a stored table by its key: the record, or `nil` to remove the
/// row. `key` is the engine's text form of a ``SyncKey``.
public typealias SyncCheckpointEntry = EmbedPDFBindings.SyncCheckpointEntry
/// A local change waiting for its server answer, as storage keeps it: its
/// `position` in the queue (it survives removals and retries), its
/// `submissionId`, and `changeJson`, which you store as it is.
public typealias StoredSyncSubmission = EmbedPDFBindings.StoredSyncSubmission
/// One entry of the waiting submissions by submission id: the submission,
/// or `nil` to remove it.
public typealias SyncStoredSubmissionEntry = EmbedPDFBindings.SyncStoredSubmissionEntry
/// Bytes a stored row names, by their id (`sha256-…`).
public typealias SyncResource = EmbedPDFBindings.SyncResource
/// What one committed write changed. Apply each list in order, all of it or
/// none: `effective` rows, `keptAside` rows, `pending` submissions,
/// `resources` to add and the ids of `released` bytes.
public typealias SyncCheckpointChanges = EmbedPDFBindings.SyncCheckpointChanges
/// One complete generation, as ``SyncStorageSession/load()`` answers it.
/// Keep each list in the order it was written.
public typealias SyncCheckpoint = EmbedPDFBindings.SyncCheckpoint
/// One atomic publication. Without `changes` it claims the slot for a new
/// `owner`; with them it updates the slot `owner` holds, from generation
/// `expected` to `generation`.
public typealias SyncStorageBatch = EmbedPDFBindings.SyncStorageBatch
/// What a commit did: `.stored` (by this attempt or an earlier one),
/// `.stale` (another generation, owner or version holds the slot), or
/// `.aborted` (this attempt definitely installed nothing).
public typealias SyncCommitOutcome = EmbedPDFBindings.SyncCommitOutcome

/// Your app's store for server-order documents: where a document keeps what
/// the server hasn't confirmed, so an edit survives a restart.
///
/// Pass one to `PDFViewer.open(_:name:password:activate:sync:syncStorage:annotationNamePrefix:)`
/// with `sync: .server`, in a viewer with an ``SyncIdentity`` whose `userId`
/// isn't blank. The open restores the stored checkpoint before the first
/// read, and each edit finishes once what it changed is stored.
///
/// Cancelling the task of a call is how the viewer gives up on it: a call
/// that ignores cancellation runs into its deadline. Whatever a call does,
/// no edit is reported done without a stored answer: a throw from `commit`
/// leaves the document needing recovery (``ServerDocumentSync/recovery()``).
public protocol SyncStorage: Sendable {
  /// The options the document uses this storage with. The default is
  /// `SyncStorageOptions()`: an absent slot is fine, and the deadlines are
  /// the engine's.
  var options: SyncStorageOptions { get }

  /// Reserves the slot of `scope` for one writer.
  ///
  /// - Returns: The reservation, or `nil` when another editor holds the slot
  ///   (the open fails with ``PDFError/Code/storageBusy``). Never take a slot
  ///   away from a live writer.
  /// - Throws: Anything, which fails the open with
  ///   ``PDFError/Code/storageUnavailable``.
  func acquire(_ scope: SyncCheckpointScope) async throws -> (any SyncStorageSession)?
}

extension SyncStorage {
  /// `SyncStorageOptions()`.
  public var options: SyncStorageOptions { SyncStorageOptions() }
}

/// An exclusive reservation for one writer on one exact file and layer.
public protocol SyncStorageSession: Sendable {
  /// One consistent generation, or `nil` only for an absent slot. Leaves
  /// the slot as it is.
  func load() async throws -> SyncCheckpoint?

  /// Compares `batch.version` and `batch.expected` with the slot
  /// atomically, then installs it.
  ///
  /// A batch without changes claims the slot; for one with changes, check
  /// the owner too. A retry of an installed generation is `.stored`.
  /// `.aborted` means this attempt definitely installed nothing. Refuse late
  /// calls after ``release()``. Keep each list's order and apply the
  /// resources with the rows, all or none.
  func commit(_ batch: SyncStorageBatch) async throws -> SyncCommitOutcome

  /// Gives the reservation back, at once, also after a failed or cancelled
  /// open. A throw is reported when the document closes
  /// (``PDFError/Code/storageReleaseFailed``).
  func release() throws
}

/// The viewer's side of a ``SyncStorage``: each call runs in a task of its
/// own, as `ClosureDocumentVerb` runs a verb, and the viewer's cancel
/// cancels that task.
final class SyncStorageBridge: EmbedPDFBindings.SyncStorage, Sendable {
  let storage: any SyncStorage

  init(_ storage: any SyncStorage) {
    self.storage = storage
  }

  /// The storage and its options as an open takes them.
  static func config(_ storage: (any SyncStorage)?) -> SyncStorageConfig? {
    storage.map { SyncStorageConfig(storage: SyncStorageBridge($0), options: $0.options) }
  }

  func acquire(scope: SyncCheckpointScope, completion: SyncStorageAcquireCompletion) throws -> any SyncStorageCancellation {
    let storage = storage
    return TaskCancellation(Task {
      do {
        if let session = try await storage.acquire(scope) {
          completion.acquired(session: SyncStorageSessionBridge(session))
        } else {
          completion.busy()
        }
      } catch {
        completion.failWith(failure: HostFailure(error))
      }
    })
  }
}

final class SyncStorageSessionBridge: EmbedPDFBindings.SyncStorageSession, Sendable {
  let session: any SyncStorageSession

  init(_ session: any SyncStorageSession) {
    self.session = session
  }

  func load(completion: SyncStorageLoadCompletion) throws -> any SyncStorageCancellation {
    let session = session
    return TaskCancellation(Task {
      do {
        completion.loaded(checkpoint: try await session.load())
      } catch {
        completion.failWith(failure: HostFailure(error))
      }
    })
  }

  func commit(batch: SyncStorageBatch, completion: SyncStorageCommitCompletion) throws -> any SyncStorageCancellation {
    let session = session
    return TaskCancellation(Task {
      do {
        completion.committed(outcome: try await session.commit(batch))
      } catch {
        completion.failWith(failure: HostFailure(error))
      }
    })
  }

  func release() throws {
    do {
      try session.release()
    } catch {
      throw HostError.Failed(detail: readable(error))
    }
  }
}

/// Cancels one storage call's task.
final class TaskCancellation: SyncStorageCancellation, Sendable {
  let task: Task<Void, Never>

  init(_ task: Task<Void, Never>) {
    self.task = task
  }

  func cancel() { task.cancel() }
}
