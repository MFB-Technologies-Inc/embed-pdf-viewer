public import EmbedPDFBindings

/// The plugins a ``PDFViewer`` installs and the capability scope its
/// documents open with, one field per plugin.
///
/// Build one with ``ViewerConfigBuilder``, or with the memberwise
/// initializer, whose every argument has a default. An unset plugin field
/// leaves the plugin out, and a `nil` `scope` follows each file's permission
/// flags and allows what they don't govern (`["*"]` grants everything).
/// The viewer reads the config once, when you create it.
public typealias ViewerConfig = EmbedPDFBindings.ViewerConfig
/// One tab in a ``PDFViewer``: its `id`, display `name`, `pageCount` and
/// `status`.
///
/// `id` is the handle every document call takes. It stays the same while
/// the tab is open, except that `PDFViewer.retry(_:)` can hand back a new
/// one. `pageCount` is meaningful only once `status` is `.ready`.
/// `error` is set only for a `.failed` tab, and says why the open failed.
/// The record is a snapshot: read it again, through
/// `PDFViewer.document(id:)` or `PDFViewer.documents()`, after a
/// `DocumentEvent` to see the current state.
public typealias DocumentInfo = EmbedPDFBindings.DocumentInfo
/// `id` is the viewer's document id, so `ForEach(documents)` needs no `id:`.
/// The module is spelled out because a bare `Identifiable` warns about a
/// retroactive conformance when `EmbedPDFBindings` is the prebuilt binary,
/// and `@retroactive` is an error when it is built from source in this
/// package. `Swift.Identifiable` is accepted in both.
extension DocumentInfo: Swift.Identifiable {}
/// Where a tab is in its life: `.loading`, `.locked` (it needs a password,
/// see `PDFViewer.unlock(_:password:)`), `.ready`, or `.failed` (the open
/// failed, and `DocumentInfo.error` says why).
public typealias DocumentStatus = EmbedPDFBindings.DocumentStatus
/// One page of a document, as `PDFViewer.pages(of:)` lists it.
///
/// `page` is the page's ``PageRef``, which stays the same when pages move;
/// `index` is its zero-based position now. `width` and `height` are in
/// points (1/72 inch), of the page as the file stores it, before its
/// `rotation`. `rotation` is degrees clockwise: 0, 90, 180 or 270.
/// `geometry` converts between that unrotated space and the page as shown.
public typealias PageInfo = EmbedPDFBindings.PageInfo
/// A page's identity: its object number inside the PDF file, not its
/// position.
///
/// A page ref stays valid when pages move, and a deleted page's number is
/// never given to another page, so it's safe to store. You don't build one;
/// pass back the `page` of a ``PageInfo`` the viewer gave you.
public typealias PageRef = EmbedPDFBindings.PageRef
/// A position in page space: `x` and `y` in points (1/72 inch) from the
/// page's top-left corner, with y going down.
///
/// Page space is the page as the file stores it, before its rotation.
/// `init(_:)` converts from and to `CGPoint`.
public typealias Point = EmbedPDFBindings.Point
/// A `width` and `height` in points (1/72 inch). `init(_:)` converts from
/// and to `CGSize`.
public typealias Size = EmbedPDFBindings.Size
/// A box in page space: `x` and `y` are its top-left corner, in points
/// (1/72 inch) from the page's top-left corner with y going down, and
/// `width` and `height` its size.
///
/// The shape is flat, not `origin` and `size`. `init(_:)` converts from and
/// to `CGRect`.
public typealias Rect = EmbedPDFBindings.Rect
/// Four corners in page space, named as the text stands: `upperLeft`,
/// `upperRight`, `lowerLeft` and `lowerRight`.
///
/// `upper` is the top edge of the letters, and `left` to `right` runs along
/// the reading direction, so on text turned 180° `upperLeft` sits at the
/// page's bottom right. Text selections, search hits and markup annotations
/// use quads.
public typealias Quad = EmbedPDFBindings.Quad
/// A plugin error kept as a value rather than thrown: a failed open's
/// reason, or the last error a plugin holds in its state.
///
/// `code` is a kernel error code, the same strings as ``PDFError/Code``.
/// `message` is the human-readable text, `capability` the plugin that
/// raised it, and `permission` the permission the document lacked, for a
/// `permission-denied` error.
public typealias PluginErrorInfo = EmbedPDFBindings.PluginErrorInfo
/// What your implementation of a callback protocol throws when the callback
/// returns a result, such as a stamp library store.
///
/// Throw `HostError.Failed(detail:)`. The viewer turns it into an
/// `operation-failed` error named `HostError`, with `detail` as its
/// message.
public typealias HostError = EmbedPDFBindings.HostError
/// Why your implementation of a callback failed, as you hand it to a
/// completion's `failWith(failure:)`.
///
/// `name` is for logging, `code` is a kernel error code such as
/// `permission-denied` or `operation-cancelled`, and `detail` is the
/// message. A `nil` code is `operation-failed`. `HostFailure(_:)` builds one
/// from any Swift error.
public typealias HostFailure = EmbedPDFBindings.HostFailure
/// A change in a tab's life, from ``PDFViewer/documentEvents``.
///
/// - `.opened(document:)`: a document finished opening.
/// - `.openFailed(documentId:error:)`: the open failed; `error` says why,
///   the same record the failed tab's `DocumentInfo.error` holds.
/// - `.locked(documentId:passwordProvided:)`: the document needs a password.
///   `passwordProvided` is `false` when none was given, and `true` when the
///   one given didn't unlock it.
/// - `.closed(documentId:)`: the tab closed.
/// - `.activeChanged(documentId:)`: another tab became active, or none
///   (`nil`).
/// - `.pagesChanged(documentId:)`: the page list changed. Read
///   `PDFViewer.pages(of:)` again.
/// - `.idChanged(documentId:previousDocumentId:)`: the tab has another id from
///   now on. It comes before `.opened` when an open or a
///   `PDFViewer.retry(_:)` gives the loading tab its final id. Move what you
///   keep under the previous id.
public typealias DocumentEvent = EmbedPDFBindings.DocumentEvent
/// The transport for URL document sources, passed to
/// `PDFViewer.init(_:documentFetcher:)`. `fetch(url:completion:)` reports
/// once on its `DocumentFetchCompletion` and returns the
/// `DocumentFetchCancellation` that stops the request.
/// `URLSessionDocumentFetcher` is the default.
public typealias DocumentFetcher = EmbedPDFBindings.DocumentFetcher
/// Where a ``DocumentFetcher`` answers one request.
///
/// Call `finish(status:bytes:)` with the HTTP status and the whole body, or
/// `failWith(failure:)` with a ``HostFailure``. Answer once, from any
/// thread; the first answer wins, even after cancellation. Dropping the
/// completion without an answer fails the open.
public typealias DocumentFetchCompletion = EmbedPDFBindings.DocumentFetchCompletion
/// The handle a ``DocumentFetcher`` returns to stop its request.
///
/// The viewer calls `cancel()` when the loading tab closes. It must return
/// without blocking. Right after `cancel()` returns, the viewer fails the
/// request, so an answer that comes later is ignored. You can still answer
/// the completion after a cancel, as ``URLSessionDocumentFetcher`` does,
/// but the first answer wins.
public typealias DocumentFetchCancellation = EmbedPDFBindings.DocumentFetchCancellation
/// How `PDFViewer.save(_:mode:)` writes the file.
///
/// `.incremental` appends the edits as a new revision after the original
/// bytes, which stay untouched, and keeps every signature valid.
/// `.rewrite` writes a fresh, smaller file without the revision history; a
/// signed document refuses it with `permission-denied`.
public typealias SaveMode = EmbedPDFBindings.SaveMode

extension HostFailure {
  /// What a completion reports for `error`: a `PDFError` (or `ViewerError`)
  /// keeps its name, code and message, a `CancellationError` is
  /// `operation-cancelled`, and anything else is `operation-failed` under
  /// its type's name, with its `LocalizedError` description or its
  /// `description` as the message.
  public init(_ error: any Error) {
    switch error {
    case let error as PDFError:
      self.init(name: error.name, code: error.code.rawValue, detail: error.detail)
    case let error as ViewerError:
      let error = PDFError(error)
      self.init(name: error.name, code: error.code.rawValue, detail: error.detail)
    case is CancellationError:
      self.init(name: "AbortError", code: "operation-cancelled", detail: "operation cancelled")
    default:
      self.init(name: String(describing: type(of: error)), code: "operation-failed", detail: readable(error))
    }
  }
}

/// Who made a confirmed change, carried by plugin change events such as the
/// outline's and the attachments'.
///
/// `kind` is `.local` for a change made through this open document and
/// `.remote` for one from another session. `sessionId` names the session
/// that made it, `subject` its authenticated user (`nil` locally), and `at`
/// when, as an ISO 8601 string. `serverSequence` is the server's sequence
/// number for the change, `nil` until it has one. `transaction` is set when
/// several changes were committed together, and `undoOf` on the events of
/// an undo.
public typealias DocumentEventOrigin = EmbedPDFBindings.DocumentEventOrigin
/// Whether a change came through this open document (`.local`) or from
/// another session (`.remote`). Check it to tell your own actions from
/// others', for undo stacks and optimistic updates.
public typealias DocumentEventOriginKind = EmbedPDFBindings.DocumentEventOriginKind
/// The group a change belongs to when several were committed together, such
/// as the items of one import: they share `id`, and `index` counts from 0
/// to `count - 1` in the order the events arrive.
public typealias DocumentEventTransaction = EmbedPDFBindings.DocumentEventTransaction

/// Presentation hints for your viewer chrome: an `accent` color, the
/// `pageBackground` and the `pageShadow`.
///
/// Each value is a CSS string, such as `#1a73e8`, or `nil` when unset. Your
/// app decides how to paint it; the settings don't draw anything or change
/// what the engine allows.
public typealias ViewerSettings = EmbedPDFBindings.ViewerSettings
/// A change to ``ViewerSettings`` for `PDFViewer.updateSettings(_:)`.
///
/// A `nil` field stays as it is. To unset a field, list it in `clear`.
/// Setting and clearing the same field throws `invalid-input`.
public typealias ViewerSettingsPatch = EmbedPDFBindings.ViewerSettingsPatch
/// One field of ``ViewerSettings``, named in a ``ViewerSettingsPatch``'s
/// `clear` list.
public typealias ViewerSettingsField = EmbedPDFBindings.ViewerSettingsField
