internal import EmbedPDFBindings
import Foundation

/// What every viewer and capability call throws.
///
/// `code` is a ``Code``: one of the kernel's nine plugin error codes, the
/// `PluginErrorCode` vocabulary of the TypeScript kernel's `toPluginError`,
/// the bindings' own `invalid-state`, or any other string the kernel adds
/// later. See ``Code`` for what each one means.
///
/// The kernel maps engine codes such as `NotFound` and `DocPasswordIncorrect`
/// as `toPluginError` does. Swift adds no code to the front of `detail`, the
/// message from the engine, your app or the operating system. Match `code`.
/// Keep the error and its `detail` out of logs. Check `name` before recording it.
/// It says what raised the error, such as `PluginError`, `EngineError`,
/// `AbortError` or a foreign error's type.
///
/// Match a code in a `catch` the way `URLError` allows:
///
/// ```swift
/// do {
///   try await viewer.unlock(document, password: password)
/// } catch PDFError.Code.permissionDenied {
///   // Wrong password.
/// }
/// ```
public struct PDFError: Error, Sendable, Equatable {
  /// A kernel error code. `rawValue` is the wire string.
  ///
  /// The set is open, so this is a struct rather than an enum, the way
  /// `URLError.Code` is: a code the kernel adds later needs no new constant
  /// to round-trip, and adding one breaks no caller's `switch`. A string
  /// literal is a code: `error.code == "quota-exceeded"`.
  public struct Code: RawRepresentable, Hashable, Sendable, Codable, ExpressibleByStringLiteral,
    CustomStringConvertible
  {
    public let rawValue: String

    /// A code from its wire string, such as `"not-found"`. Any string is
    /// accepted.
    public init(rawValue: String) { self.rawValue = rawValue }

    /// A code from its wire string, without the `rawValue:` label.
    public init(_ rawValue: String) { self.rawValue = rawValue }

    /// A code written as a string literal: `"quota-exceeded"`.
    public init(stringLiteral rawValue: String) { self.rawValue = rawValue }

    public var description: String { rawValue }

    /// `permission-denied`: the scope, the document's permissions or its
    /// password refused it (a wrong `unlock` password is this).
    public static let permissionDenied = Code("permission-denied")
    /// `unsupported`: the plugin isn't in the `ViewerConfig`, the engine
    /// can't do it, or nobody saves or picks a file: set a
    /// ``ViewerFileSaver`` or a ``ViewerFilePicker`` with
    /// ``PDFViewer/setPlatform(_:)``.
    public static let unsupported = Code("unsupported")
    /// `not-found`: no such document, page, annotation or other resource.
    public static let notFound = Code("not-found")
    /// `not-ready`: the document is still loading, is locked, or failed.
    public static let notReady = Code("not-ready")
    /// `invalid-input`: an argument, or a document downloaded from a URL
    /// whose body isn't a PDF. Opening bytes that aren't a PDF is
    /// `operation-failed`.
    public static let invalidInput = Code("invalid-input")
    /// `conflict`: the document changed under the call.
    public static let conflict = Code("conflict")
    /// `instance-closed`: the document closed or the viewer shut down.
    public static let instanceClosed = Code("instance-closed")
    /// `operation-cancelled`: the task was cancelled.
    public static let operationCancelled = Code("operation-cancelled")
    /// `operation-failed`: anything else.
    public static let operationFailed = Code("operation-failed")
    /// `invalid-state`, the bindings' own code: a value that didn't survive
    /// the trip across the boundary (a record the kernel answered without a
    /// field, a count past `UInt32`, a raster Core Graphics refused). It is
    /// a bug to report, not something a caller did.
    public static let invalidState = Code("invalid-state")
    /// `sync-disabled`: a sync call on a document opened without `sync:`
    /// (``DocumentSync/disabled``).
    public static let syncDisabled = Code("sync-disabled")
    /// `other-version`: a sync change or snapshot of another file, or of
    /// another saved layer, or of the file before a completed signature.
    public static let otherVersion = Code("other-version")
    /// `needs-new-base`: pages were added, deleted, restored, reordered or
    /// rotated, or redactions changed the document since it was opened.
    /// ``DocumentSync``'s `apply` and `snapshot()` throw
    /// it until the document is saved and opened again, also after an undo.
    /// `observeChanges()` doesn't throw it: its stream goes silent.
    public static let needsNewBase = Code("needs-new-base")
    /// `wrong-sync-order`: a call of one sync order on a document opened
    /// in the other, such as ``ServerDocumentSync/pending()`` on a
    /// client-order document.
    public static let wrongSyncOrder = Code("wrong-sync-order")
    /// `pending-submissions`: a server-order document refused a page edit
    /// or a signing while submissions wait for the server's answer.
    public static let pendingSubmissions = Code("pending-submissions")
    /// `recovery-required`: a storage failure left the document refusing
    /// edits, reads and saves. ``SyncRecovery`` says what can still be done.
    public static let recoveryRequired = Code("recovery-required")
    /// `storage-unavailable`: the ``SyncStorage`` failed to reserve or read
    /// the slot, so the open failed.
    public static let storageUnavailable = Code("storage-unavailable")
    /// `storage-timeout`: a storage call didn't answer before its deadline.
    public static let storageTimeout = Code("storage-timeout")
    /// `storage-busy`: another editor holds the storage slot.
    public static let storageBusy = Code("storage-busy")
    /// `storage-release-failed`: giving a storage slot back failed when the
    /// document closed. It is reported, not thrown.
    public static let storageReleaseFailed = Code("storage-release-failed")
    /// `no-storage-retry`: ``SyncRecovery/retry()`` with nothing to store
    /// again.
    public static let noStorageRetry = Code("no-storage-retry")
    /// `no-recovery-copy`: ``SyncRecovery/downloadCopy()`` when no storage
    /// failure left a copy to take.
    public static let noRecoveryCopy = Code("no-recovery-copy")
    /// `recovery-copy-timeout`: the recovery copy didn't finish in time.
    public static let recoveryCopyTimeout = Code("recovery-copy-timeout")
    /// `restore-timeout`: restoring the stored checkpoint at open didn't
    /// finish in time.
    public static let restoreTimeout = Code("restore-timeout")
    /// `missing-checkpoint`: the storage has no slot, and its options say
    /// one must exist.
    public static let missingCheckpoint = Code("missing-checkpoint")
    /// `invalid-checkpoint`: the stored checkpoint doesn't read. One of another
    /// file is ``otherVersion``, and one of another user ``permissionDenied``.
    public static let invalidCheckpoint = Code("invalid-checkpoint")
    /// `stale-checkpoint`: another generation holds the storage slot.
    public static let staleCheckpoint = Code("stale-checkpoint")
    /// `mixed-base-change`: one write would change records of two files.
    public static let mixedBaseChange = Code("mixed-base-change")
    /// `sync-too-complex`: a change past the engine's limits.
    public static let syncTooComplex = Code("sync-too-complex")
    /// `pending-full`: the submissions waiting for the server reach their
    /// limit.
    public static let pendingFull = Code("pending-full")

    /// Matches a thrown error whose code is this one, so a `catch` can name
    /// the code: `catch PDFError.Code.notFound`.
    public static func ~= (code: Code, error: any Error) -> Bool {
      (error as? PDFError)?.code == code
    }

    /// Matches a `PDFError` whose code is this one, for a `catch` in a
    /// `throws(PDFError)` context and a `switch` over the error.
    public static func ~= (code: Code, error: PDFError) -> Bool {
      error.code == code
    }
  }

  /// What raised the error: `PluginError`, `EngineError`, `AbortError`, or a
  /// foreign error's type name, for example. Check it before recording it.
  /// Match on ``code`` instead.
  public let name: String
  /// The kernel error code, the part of the error to match on.
  public let code: Code
  /// The human-readable message, such as `no page p9`. It's also the
  /// `localizedDescription`. The wording can change between releases, so
  /// don't parse it.
  public let detail: String

  init(_ error: ViewerError) {
    switch error {
    case let .Kernel(name, code, detail):
      self.name = name
      self.code = code.map(Code.init(rawValue:)) ?? .operationFailed
      self.detail = detail
    case .Closed:
      name = "Closed"
      code = .instanceClosed
      detail = "The viewer has shut down."
    }
  }

  init(_ error: any Error) {
    if let error = error as? ViewerError {
      self.init(error)
    } else if let error = error as? PDFError {
      self = error
    } else if error is CancellationError {
      self = PDFError(name: "AbortError", code: .operationCancelled, detail: "operation cancelled")
    } else {
      self = PDFError(name: String(describing: type(of: error)), code: .operationFailed, detail: readable(error))
    }
  }

  /// For a handler or port that fails with a kernel code of its own, such
  /// as `permission-denied`. The completion it fails passes the code on.
  /// Most callers keep `PluginError` for `name`. Check it before recording it.
  public init(_ code: Code, detail: String, name: String = "PluginError") {
    self.init(name: name, code: code, detail: detail)
  }

  /// ``init(_:detail:name:)`` with every member named.
  public init(name: String, code: Code, detail: String) {
    self.name = name
    self.code = code
    self.detail = detail
  }
}

extension PDFError: LocalizedError {
  /// `detail`, so `localizedDescription` and SwiftUI's `alert(isPresented:error:)`
  /// show the message in place of a bridged error number. Its language depends
  /// on where the message came from.
  public var errorDescription: String? { detail }
}

extension PDFError: CustomStringConvertible {
  /// The code and the detail, as in `not-found: no page p9`. Log only `code`.
  public var description: String { "\(code.rawValue): \(detail)" }
}

/// A message for an error nobody gave a code: never a struct dump.
func readable(_ error: any Error) -> String {
  if let described = (error as? LocalizedError)?.errorDescription { return described }
  // On the metatype: a value cast to `CustomStringConvertible` always
  // succeeds, through its bridge to `NSError`.
  let type = type(of: error)
  if !(type is NSError.Type), type is any CustomStringConvertible.Type { return String(describing: error) }
  return (error as NSError).localizedDescription
}

func bridged<T>(_ body: () async throws -> T) async throws(PDFError) -> T {
  do {
    return try await body()
  } catch {
    throw PDFError(error)
  }
}

/// `bridged` for a call that takes a `CancelToken`. UniFFI's Swift does not
/// cancel the Rust future when the task is cancelled, so cancelling the task
/// cancels the token instead, which aborts the call on the kernel thread.
/// Pass the token it hands you; a `CancelToken()` made inline is never
/// cancelled.
func bridgedCancellable<T>(_ body: (CancelToken) async throws -> T) async throws(PDFError) -> T {
  let token = CancelToken()
  return try await bridged {
    try await withTaskCancellationHandler {
      try await body(token)
    } onCancel: {
      token.cancel()
    }
  }
}
