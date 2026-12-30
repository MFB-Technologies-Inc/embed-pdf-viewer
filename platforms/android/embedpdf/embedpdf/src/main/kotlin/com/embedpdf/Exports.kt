package com.embedpdf

// The generated records the viewer's signatures pass through, under the
// `com.embedpdf` names an app imports. The `uniffi.*` declarations behind them
// are the bindings' and carry no compatibility promise of their own.

/**
 * The plugins a [PdfViewer] installs and the capability scope its documents
 * open with, one field per plugin.
 *
 * Build one with [ViewerConfigBuilder], or with the constructor, whose every
 * argument has a default. An unset plugin field leaves the plugin out, and a
 * `null` `scope` follows each file's permission flags and allows what they
 * don't govern (`["*"]` grants everything). The viewer reads the config once,
 * when you create it.
 */
public typealias ViewerConfig = uniffi.epdf_viewer_host.ViewerConfig
/**
 * One tab in a [PdfViewer]: its `id`, display `name`, `pageCount` and
 * `status`.
 *
 * `id` is the handle every document call takes. It stays the same once the
 * tab is ready. A loading tab has a temporary one ([DocumentEventIdChanged]
 * says when it changes), and [PdfViewer.retry] can hand back a new one.
 * `pageCount` is meaningful only once `status` is `READY`. `error` is set only
 * for a `FAILED` tab, and says why the open failed. The record is a snapshot:
 * read it again, through [PdfViewer.document] or [PdfViewer.documents], after
 * a [DocumentEvent] to see the current state.
 */
public typealias DocumentInfo = uniffi.epdf_viewer_host.DocumentInfo
/**
 * Where a tab is in its life: `LOADING`, `LOCKED` (it needs a password, see
 * [PdfViewer.unlock]), `READY`, or `FAILED` (the open failed, and
 * [DocumentInfo]'s `error` says why).
 */
public typealias DocumentStatus = uniffi.epdf_viewer_host.DocumentStatus
/**
 * One page of a document, as [PdfViewer.pages] lists it.
 *
 * `page` is the page's [PageRef], which stays the same when pages move;
 * `index` is its zero-based position now. `width` and `height` are in points
 * (1/72 inch), of the page as the file stores it, before its `rotation`.
 * `rotation` is degrees clockwise: 0, 90, 180 or 270. Its `geometry`
 * extension, a [PageGeometry], converts between that unrotated space and the
 * page as shown.
 */
public typealias PageInfo = uniffi.epdf_ffi.PageInfo
/**
 * A page's identity: its object number inside the PDF file, not its position.
 *
 * A page ref stays valid when pages move, and a deleted page's number is never
 * given to another page. Usually you pass back the `page` of a [PageInfo] the
 * viewer gave you. To keep one, store its `pageObjectNumber`, and build the ref
 * from that number after you open the file again. After a save with
 * [uniffi.epdf_viewer_host.SaveMode.REWRITE], read the pages again instead.
 */
public typealias PageRef = uniffi.epdf_ffi.PageRef
/**
 * A position in page space: `x` and `y` in points (1/72 inch) from the page's
 * top-left corner, with y going down.
 *
 * Page space is the page as the file stores it, before its rotation.
 * [toPointF] and [toPoint] convert to and from `android.graphics.PointF`.
 */
public typealias Point = uniffi.epdf_ffi.Point
/**
 * A `width` and `height` in points (1/72 inch). [toSizeF] and [toSize]
 * convert to and from `android.util.SizeF`.
 */
public typealias Size = uniffi.epdf_ffi.Size
/**
 * A box in page space: `x` and `y` are its top-left corner, in points
 * (1/72 inch) from the page's top-left corner with y going down, and `width`
 * and `height` its size.
 *
 * The shape is flat, not origin and size. [toRectF] and [toRect] convert to
 * and from `android.graphics.RectF`.
 */
public typealias Rect = uniffi.epdf_ffi.Rect
/**
 * Four corners in page space, named as the text stands: `upperLeft`,
 * `upperRight`, `lowerLeft` and `lowerRight`.
 *
 * `upper` is the top edge of the letters, and `left` to `right` runs along the
 * reading direction, so on text turned 180 degrees `upperLeft` sits at the
 * page's bottom right. Text selections, search hits and markup annotations
 * use quads.
 */
public typealias Quad = uniffi.epdf_ffi.Quad
/**
 * A plugin error kept as a value rather than thrown: a failed open's reason,
 * or the last error a plugin holds in its state.
 *
 * `code` is a kernel error code, the same strings as [PdfException.Code].
 * `message` is the human-readable text, `capability` the plugin that raised
 * it, and `permission` the permission the document lacked, for a
 * `permission-denied` error.
 */
public typealias PluginErrorInfo = uniffi.epdf_ffi.PluginErrorInfo
/**
 * What your implementation of a callback interface throws when the callback
 * returns a result, such as a stamp library store.
 *
 * Throw [HostExceptionFailed]. The viewer turns it into an `operation-failed`
 * error named `HostError`, with `detail` as its message.
 */
public typealias HostException = uniffi.epdf_ffi.HostException
/**
 * Why your implementation of a callback failed, as you hand it to a
 * completion's `failWith`.
 *
 * `name` is for logging, `code` is a kernel error code such as
 * `permission-denied` or `operation-cancelled`, and `detail` is the message.
 * A `null` code is `operation-failed`. The `HostFailure(error)` function
 * builds one from any `Throwable`.
 */
public typealias HostFailure = uniffi.epdf_ffi.HostFailure
/**
 * A change in a tab's life, from [PdfViewer.observeDocumentEvents]. Match on
 * the flat variant names: [DocumentEventOpened], [DocumentEventOpenFailed],
 * [DocumentEventLocked], [DocumentEventClosed], [DocumentEventActiveChanged],
 * [DocumentEventPagesChanged] and [DocumentEventIdChanged].
 */
public typealias DocumentEvent = uniffi.epdf_viewer_host.DocumentEvent

// A nested class isn't reachable through a typealias, so each variant of a
// sealed type a caller matches on has a flat name, `<Parent><Variant>`.
/** A document finished opening. `document` is its [DocumentInfo]. */
public typealias DocumentEventOpened = uniffi.epdf_viewer_host.DocumentEvent.Opened
/**
 * The open failed. `error` says why, the same [PluginErrorInfo] the failed
 * tab's [DocumentInfo] holds.
 */
public typealias DocumentEventOpenFailed = uniffi.epdf_viewer_host.DocumentEvent.OpenFailed
/**
 * The document needs a password. `passwordProvided` is `false` when none was
 * given, and `true` when the one given didn't unlock it. Call
 * [PdfViewer.unlock] with the right one.
 */
public typealias DocumentEventLocked = uniffi.epdf_viewer_host.DocumentEvent.Locked
/** The tab closed. Its `documentId` no longer works. */
public typealias DocumentEventClosed = uniffi.epdf_viewer_host.DocumentEvent.Closed
/** Another tab became active, or none (`documentId` is `null`). */
public typealias DocumentEventActiveChanged = uniffi.epdf_viewer_host.DocumentEvent.ActiveChanged
/** The page list changed. Call [PdfViewer.pages] again. */
public typealias DocumentEventPagesChanged = uniffi.epdf_viewer_host.DocumentEvent.PagesChanged
/**
 * A tab got its document's own id, `documentId`, in place of the temporary one it started with,
 * `previousDocumentId`. Every call takes the new id already.
 *
 * Opening bytes sends this each time, before [DocumentEventOpened]. If you keep something by a
 * loading tab's id, move it to the new one here.
 */
public typealias DocumentEventIdChanged = uniffi.epdf_viewer_host.DocumentEvent.IdChanged
/**
 * The [HostException] your callback throws: `HostExceptionFailed(detail)`,
 * where `detail` is the message the viewer reports.
 */
public typealias HostExceptionFailed = uniffi.epdf_ffi.HostException.Failed

/**
 * The transport for URL document sources, passed to [PdfViewer]'s constructor.
 * `fetch(url, completion)` reports once on its [DocumentFetchCompletion] and
 * returns the [DocumentFetchCancellation] that stops the request.
 * [HttpDocumentFetcher] is the default.
 */
public typealias DocumentFetcher = uniffi.epdf_viewer_host.DocumentFetcher
/**
 * Where a [DocumentFetcher] answers one request.
 *
 * Call `finish(status, bytes)` with the HTTP status and the whole body, or
 * `failWith(failure)` with a [HostFailure]. Answer once, from any thread; the
 * first answer wins, even after cancellation. Dropping the completion without
 * an answer fails the open.
 */
public typealias DocumentFetchCompletion = uniffi.epdf_viewer_host.DocumentFetchCompletion
/**
 * The handle a [DocumentFetcher] returns to stop its request.
 *
 * The viewer calls `cancel()` when the loading tab closes. It must return
 * without blocking. Right after `cancel()` returns, the viewer fails the
 * request, so an answer that comes later is ignored. You can still answer the
 * completion after a cancel, as [HttpDocumentFetcher] does, but the first
 * answer wins.
 */
public typealias DocumentFetchCancellation = uniffi.epdf_viewer_host.DocumentFetchCancellation
/**
 * How [PdfViewer.save] writes the file.
 *
 * `INCREMENTAL` appends the edits as a new revision after the original bytes,
 * which stay untouched, and keeps every signature valid. `REWRITE` writes a
 * fresh file without the revision history; a signed document refuses
 * it with `permission-denied`.
 */
public typealias SaveMode = uniffi.epdf_viewer_host.SaveMode

/**
 * Who made a confirmed change, carried by plugin change events such as the
 * outline's and the attachments'.
 *
 * `kind` is `LOCAL` for a change made through this open document and `REMOTE`
 * for one from another session. Sync carries only annotations, whose events have
 * no origin, so the outline's and the attachments' are always `LOCAL`. `sessionId` names the session that made it,
 * `subject` its authenticated user (`null` locally), and `at` when, as an
 * ISO 8601 string. `serverSequence` is the server's sequence number for the
 * change, `null` until it has one. `transaction` is set when several changes
 * were committed together, and `undoOf` on the events of an undo.
 */
public typealias DocumentEventOrigin = uniffi.epdf_ffi.DocumentEventOrigin
/**
 * Whether a change came through this open document (`LOCAL`) or from another
 * session (`REMOTE`). Check it to tell your own actions from others', for undo
 * stacks and optimistic updates.
 */
public typealias DocumentEventOriginKind = uniffi.epdf_ffi.DocumentEventOriginKind
/**
 * The group a change belongs to when several were committed together, such as
 * the items of one import: they share `id`, and `index` counts from 0 to
 * `count - 1` in the order the events arrive.
 */
public typealias DocumentEventTransaction = uniffi.epdf_ffi.DocumentEventTransaction

/**
 * Presentation hints for your viewer chrome: an `accent` color, the
 * `pageBackground` and the `pageShadow`.
 *
 * Each value is a CSS string, such as `#1a73e8`, or `null` when unset. Your
 * app decides how to paint it; the settings don't draw anything or change what
 * the engine allows.
 */
public typealias ViewerSettings = uniffi.epdf_viewer_host.ViewerSettings
/**
 * A change to [ViewerSettings] for [PdfViewer.updateSettings].
 *
 * A `null` field stays as it is. To unset a field, list it in `clear`. Setting
 * and clearing the same field throws `invalid-input`.
 */
public typealias ViewerSettingsPatch = uniffi.epdf_viewer_host.ViewerSettingsPatch
/** One field of [ViewerSettings], named in a [ViewerSettingsPatch]'s `clear` list. */
public typealias ViewerSettingsField = uniffi.epdf_viewer_host.ViewerSettingsField

/**
 * What a completion reports for [error]: a [PdfException] (or a generated
 * `ViewerException`) keeps its name, code and message, a cancellation is
 * `operation-cancelled`, and anything else is `operation-failed` under its
 * class name, with its message as the detail. Half of a surrogate pair in a
 * text becomes U+FFFD, since the viewer can't take it.
 */
public fun HostFailure(error: Throwable): HostFailure {
    val mapped = PdfException.from(error)
    return HostFailure(name = wellFormed(mapped.name), code = wellFormed(mapped.code.value), detail = wellFormed(mapped.detail))
}
