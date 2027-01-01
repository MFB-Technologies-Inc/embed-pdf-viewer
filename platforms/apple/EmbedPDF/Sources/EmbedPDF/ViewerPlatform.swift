public import EmbedPDFBindings
import Foundation

/// What your app does for the viewer outside it. Set it with
/// ``PDFViewer/setPlatform(_:)``.
///
/// Don't conform to this protocol alone: conform to the ones below it for the
/// parts your app does, one or several, in one type. The viewer does the others
/// as it did without a platform.
///
/// | Protocol | What your app does |
/// |---|---|
/// | ``ViewerURIOpener`` | opens the addresses of links, bookmarks and actions |
/// | ``ViewerFileSaver`` | stores the files the viewer saves |
/// | ``ViewerFilePicker`` | asks the user for a file |
/// | ``ViewerAlertPresenter`` | shows a document's messages |
///
/// No member runs on the viewer's thread, so each may take its time and may
/// call the viewer and wait for it. For anything on screen, mark the type or
/// the member `@MainActor`. What a member throws never ends the viewer.
///
/// A handler set for one part goes first: a ``StandardCommandsPlatform`` that
/// saves files for the commands that save, an ``ActionUiHandler`` for a
/// document's actions, and the annotation tools' own file picker.
///
/// > Important: The viewer keeps your object until you set another one or
/// > `nil`, or destroy the viewer. An object that holds the viewer, or a model
/// > with the viewer in it, keeps both alive until then. Hold the viewer
/// > weakly there, or call `setPlatform(nil)` when you're done.
public protocol ViewerPlatform: Sendable {}

/// A ``ViewerPlatform`` that opens addresses.
public protocol ViewerURIOpener: ViewerPlatform {
  /// Opens an address the user followed, in a link, a bookmark or an action.
  ///
  /// Calls come one at a time, in order. An address that still waits its turn
  /// when the platform is replaced or the viewer goes away never comes, and
  /// ``PDFViewer/observeReportedErrors()`` says so. When you throw, that
  /// reports `openUri failed` without your error's text. Tell the user what
  /// went wrong. Keep the address and error text out of logs.
  ///
  /// > Important: The document supplied the address. Treat it as untrusted.
  /// > Show the destination and ask the user before opening it.
  ///
  /// - Parameters:
  ///   - address: The whole address, `https://www.example.com` where the PDF
  ///     says `www.example.com`. Its scheme is `http`, `https`, `mailto` or
  ///     `tel`: the viewer passes no other on.
  ///   - documentID: The document it comes from, when there is one.
  func openURI(_ address: String, documentID: String?) async throws
}

/// A ``ViewerPlatform`` that stores files.
public protocol ViewerFileSaver: ViewerPlatform {
  /// Stores a file, and says whether it did.
  ///
  /// Return `.saved` once it's stored, or `.cancelled` when the user cancels:
  /// nothing is reported then, and the document keeps its unsaved changes. What
  /// you throw fails the save, and the changes stay unsaved too. That holds for
  /// a `CancellationError` as well: only the returned `.cancelled` is the
  /// user's. ``PDFViewer/saveDocument(_:mode:)`` throws your error's message
  /// with its code when you throw a ``PDFError`` whose code names one of the
  /// viewer's own failures, such as ``PDFError/Code/permissionDenied``, and with
  /// ``PDFError/Code/operationFailed`` otherwise.
  ///
  /// > Warning: Write the file over the document only when `context.kind` is
  /// > `.document`. Snapshots come here too.
  ///
  /// Saves of one document take turns, and the next one waits until this
  /// returns or throws. Closing the document or replacing the platform doesn't
  /// end that wait, and there's no time limit. So always return, and never
  /// wait here for another ``PDFViewer/saveDocument(_:mode:)`` of the same
  /// document: neither would end. ``PDFViewer/save(_:mode:)`` works here.
  func saveFile(_ file: ViewerFile, context: SaveFileContext) async throws -> SaveOutcome
}

/// A ``ViewerPlatform`` that asks the user for files.
public protocol ViewerFilePicker: ViewerPlatform {
  /// Asks the user for a file.
  ///
  /// - Parameter request: What the file is for, and which types make sense.
  /// - Returns: The file, or `nil` when the user picks none. Throwing
  ///   `CancellationError()` says the same.
  func pickFile(_ request: PickFileRequest) async throws -> ViewerFile?
}

/// A ``ViewerPlatform`` that shows messages.
public protocol ViewerAlertPresenter: ViewerPlatform {
  /// Shows a message of a document's: what a script says, or why a form
  /// refuses a value.
  ///
  /// Calls come one at a time. Return once the user has closed the message,
  /// and the next one waits for that. The document doesn't wait. A message that
  /// still waits when the platform is replaced or the viewer goes away never
  /// comes, and ``PDFViewer/observeReportedErrors()`` says so. When you throw,
  /// that reports `alert failed` without your error's text. Tell the user what
  /// went wrong. Keep the message, title and error text out of logs.
  ///
  /// - Parameters:
  ///   - message: The document's words. Show them as plain text, and say that
  ///     the document is speaking.
  ///   - title: The title the document gives, if any.
  ///   - documentID: The document it comes from, when there is one.
  func alert(_ message: String, title: String?, documentID: String?) async throws
}

/// A file with its `name`, its `contentType`, such as `application/pdf`, and
/// its `bytes`. `contentType` is empty when nobody knows it.
public typealias ViewerFile = EmbedPDFBindings.ViewerFile
/// What a file is that a ``ViewerFileSaver`` stores (`kind`), and the document
/// it comes from. `documentId` is `nil` for a file of no document, such as a
/// stamp library.
public typealias SaveFileContext = EmbedPDFBindings.SaveFileContext
/// What a file is that the viewer saves. Only `.document` is the document
/// itself, with every change. `.other(name:)` is a kind this version has no
/// case for.
public typealias SaveFileKind = EmbedPDFBindings.SaveFileKind
/// What a ``ViewerFilePicker`` is asked for: what the file is for (`kind`), the
/// document it goes into, and the tool that asks.
///
/// `accept` names the types that make sense, as MIME types and extensions
/// (`.pdf,application/pdf`), or is `nil` for any. It's a hint for your dialog:
/// the viewer looks at the file itself.
public typealias PickFileRequest = EmbedPDFBindings.PickFileRequest
/// What a file the user picks is for. `.other(name:)` is a kind this version
/// has no case for.
public typealias PickFileKind = EmbedPDFBindings.PickFileKind
/// The tool that asks for a file: its `id`, and the page and the point the user
/// clicked, where the file goes.
public typealias PickFileTool = EmbedPDFBindings.PickFileTool
/// How ``PDFViewer/saveDocument(_:mode:)`` ended: `.saved` when your app stored
/// the file, or `.cancelled` when the user cancelled and the document still has
/// its unsaved changes.
public typealias SaveOutcome = EmbedPDFBindings.SaveOutcome

extension PDFViewer {
  /// Sets what your app does for the viewer outside it: open addresses, store
  /// files, ask the user for one, and show a document's messages. `nil` takes
  /// it away.
  ///
  /// Set it once per viewer. Calls in progress finish on the previous
  /// platform. Replacing it drops queued addresses and messages, even
  /// when you set the same object again. Avoid calling this on every view update.
  ///
  /// With a commands platform that saves files set too, ``saveDocument(_:mode:)``
  /// saves through your ``ViewerFileSaver``, and `document:download` and
  /// `snapshot:save` through the commands platform. Pass `savesFiles: false` to
  /// ``setCommandsPlatform(_:savesFiles:)`` to have them all come here.
  ///
  /// The viewer keeps `platform` until then: see ``ViewerPlatform`` for an
  /// object that holds the viewer.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for an object that conforms to
  ///   ``ViewerPlatform`` alone, which does nothing. The platform before stays.
  public func setPlatform(_ platform: (any ViewerPlatform)?) throws(PDFError) {
    let adapter = platform.map(PlatformAdapter.init)
    if let adapter, adapter.support() == ViewerPlatformSupport() {
      throw PDFError(
        .invalidInput,
        detail: "the platform does nothing: conform to ViewerURIOpener, ViewerFileSaver, ViewerFilePicker or ViewerAlertPresenter")
    }
    do { try host.setPlatform(platform: adapter) } catch { throw PDFError(error) }
  }

  /// Saves the document through your app: the PDF goes to your
  /// ``ViewerFileSaver``, or to the commands platform when only that one saves
  /// files, and this returns once it's stored.
  ///
  /// After `.saved` the document has no unsaved changes, unless one came in
  /// meanwhile. After `.cancelled` or an error it keeps them. ``save(_:mode:)``
  /// gives you the bytes instead, and needs no platform.
  ///
  /// Saves of one document take turns. Until your app has answered one, the
  /// next waits, the `document:download` command too. Closing the document
  /// cancels a save that waits. One your app already has goes on, and still
  /// ends as your app answers.
  ///
  /// Cancelling the task cancels the save until your app has the file. After
  /// that it does nothing: only your app can end the save.
  ///
  /// - Parameters:
  ///   - document: The document to save. It needs `doc.download`.
  ///   - mode: How to write the file, as for ``save(_:mode:)``.
  /// - Throws: ``PDFError/Code/unsupported`` when nobody saves files, an
  ///   error with your app's message when it couldn't store the file, with the
  ///   code ``ViewerFileSaver/saveFile(_:context:)`` describes,
  ///   ``PDFError/Code/permissionDenied`` as ``save(_:mode:)`` does, or
  ///   ``PDFError/Code/operationCancelled`` when the task was cancelled.
  public func saveDocument(_ document: DocumentInfo, mode: SaveMode = .incremental) async throws(PDFError)
    -> SaveOutcome
  {
    try await measured("saveDocument") { () async throws(PDFError) in
      try await bridgedCancellable { token in
        try await host.saveDocument(documentId: document.id, mode: mode, cancel: token)
      }
    }
  }
}

/// The app's platform as the bindings call it. It answers every completion on
/// every path, so the app never sees one.
final class PlatformAdapter: EmbedPDFBindings.ViewerPlatform, Sendable {
  private let platform: any ViewerPlatform

  init(_ platform: any ViewerPlatform) {
    self.platform = platform
  }

  func support() -> ViewerPlatformSupport {
    ViewerPlatformSupport(
      openUri: platform is any ViewerURIOpener,
      saveFile: platform is any ViewerFileSaver,
      pickFile: platform is any ViewerFilePicker,
      alert: platform is any ViewerAlertPresenter)
  }

  func openUri(address: String, documentId: String?) throws {
    guard let opener = platform as? any ViewerURIOpener else { return }
    try finished { try await opener.openURI(address, documentID: documentId) }
  }

  func alert(message: String, title: String?, documentId: String?) throws {
    guard let presenter = platform as? any ViewerAlertPresenter else { return }
    try finished { try await presenter.alert(message, title: title, documentID: documentId) }
  }

  func saveFile(file: ViewerFile, context: SaveFileContext, completion: SaveFileCompletion) {
    guard let saver = platform as? any ViewerFileSaver else { return }
    Task {
      do {
        switch try await saver.saveFile(file, context: context) {
        case .saved: completion.saved()
        case .cancelled: completion.cancelled()
        }
      } catch {
        completion.failWith(failure: Self.saveFailure(error))
      }
    }
  }

  func pickFile(request: PickFileRequest, completion: PickFileCompletion) {
    guard let picker = platform as? any ViewerFilePicker else { return }
    Task {
      do {
        if let file = try await picker.pickFile(request) {
          completion.picked(file: file)
        } else {
          completion.cancelled()
        }
      } catch {
        completion.failWith(failure: Self.failure(error))
      }
    }
  }

  /// The codes a failed save can carry: `code::ALL` in
  /// `crates/epdf-kernel/src/error.rs`, without the one for a cancel.
  private static let saveCodes: Set<PDFError.Code> = [
    .permissionDenied, .unsupported, .notFound, .notReady, .invalidInput, .conflict, .instanceClosed, .operationFailed,
  ]

  /// Why a save failed. The user's cancel is returned, so nothing thrown is
  /// one. Rust reads a cancel out of `operation-cancelled`, out of the engine's
  /// `Aborted`, and out of the name `AbortError` when it doesn't know the code.
  /// So only a code from `saveCodes` passes, and any other is `operation-failed`.
  private static func saveFailure(_ error: any Error) -> HostFailure {
    var failure = failure(error)
    if !saveCodes.contains(PDFError.Code(failure.code ?? "")) {
      failure.code = PDFError.Code.operationFailed.rawValue
    }
    return failure
  }

  private static func failure(_ error: any Error) -> HostFailure {
    if case let HostError.Failed(detail) = error {
      return HostFailure(name: "HostError", code: nil, detail: detail)
    }
    return HostFailure(error)
  }

  /// Holds the calling thread until `body` is done. The bindings give each of
  /// `openUri` and `alert` a thread of its own and call one at a time, so this
  /// is what keeps the app's calls in order, and it blocks nothing else.
  private func finished(_ body: @escaping @Sendable () async throws -> Void) throws {
    let done = DispatchSemaphore(value: 0)
    let outcome = Outcome()
    Task(priority: .userInitiated) {
      do { try await body() } catch { outcome.error = error }
      done.signal()
    }
    done.wait()
    if let error = outcome.error { throw HostError.Failed(detail: Self.failure(error).detail) }
  }

  /// Written before the semaphore's signal and read after its wait.
  private final class Outcome: @unchecked Sendable {
    var error: (any Error)?
  }
}
