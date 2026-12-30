package com.embedpdf

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import uniffi.epdf_viewer_host.PickFileCompletion
import uniffi.epdf_viewer_host.SaveFileCompletion
import uniffi.epdf_viewer_host.ViewerPlatformSupport

/**
 * What your app does for the viewer outside it. Set it with [PdfViewer.setPlatform].
 *
 * One object implements the parts your app does, one or several:
 *
 * - [ViewerUriOpener] opens the addresses of links, bookmarks and actions
 * - [ViewerFileSaver] stores the files the viewer saves
 * - [ViewerFilePicker] asks the user for a file
 * - [ViewerAlertPresenter] shows a document's messages
 *
 * The viewer does the others as it does without a platform.
 *
 * The members suspend, on [kotlinx.coroutines.Dispatchers.Default], never on the viewer's thread, so
 * each may take its time and may call the viewer. Go to the main thread for anything on screen. What
 * a member throws never ends the viewer. A call that runs when you set another platform or close the
 * viewer goes on to its end.
 *
 * A handler set for one part goes first: a [StandardCommandsPlatform] that saves files for the
 * commands that save, an [ActionUiHandler] for a document's actions, and the annotation tools' own
 * [AnnotationFilePicker].
 *
 * The viewer keeps your object until you set another one or `null`, or destroy or close the viewer.
 * So an object that holds an `Activity` or a `View` keeps it alive too: hold it weakly there, or call
 * `setPlatform(null)` when it goes.
 */
public sealed interface ViewerPlatform

/** A [ViewerPlatform] that opens addresses. */
public interface ViewerUriOpener : ViewerPlatform {
    /**
     * Opens an address the user followed, in a link, a bookmark or an action.
     *
     * Calls come one at a time, in order. An address that still waits its turn when the platform is
     * replaced or the viewer goes away never comes, and [PdfViewer.observeReportedErrors] says so. What
     * you throw is reported there as "openUri failed", without your own message: log that here.
     *
     * The document supplied the address: treat it as untrusted.
     *
     * @param address the whole address, `https://www.example.com` where the PDF says
     *   `www.example.com`. Its scheme is `http`, `https`, `mailto` or `tel`: the viewer passes no
     *   other on.
     * @param documentId the document it comes from, when there is one.
     */
    public suspend fun openUri(address: String, documentId: String?)
}

/** A [ViewerPlatform] that stores files. */
public interface ViewerFileSaver : ViewerPlatform {
    /**
     * Stores [file], and says whether it's stored.
     *
     * Return [uniffi.epdf_viewer_host.SaveOutcome.CANCELLED] when the user cancels: nothing is
     * reported, and the document keeps its unsaved changes. Everything you throw fails the save with
     * that error's message, a `CancellationException` included, and the changes stay unsaved too. The
     * code of a [PdfException] you throw arrives when it names one of the viewer's own failures, such as
     * [PdfException.Code.PERMISSION_DENIED]. Anything else arrives as
     * [PdfException.Code.OPERATION_FAILED].
     *
     * Write the file over the document only when `context.kind` is [SaveFileKindDocument]. A snapshot
     * and an attachment come here as well.
     *
     * Saves of one document take turns, and the next one waits until this returns or throws. Closing
     * the document or replacing the platform doesn't end that wait, and there's no time limit. So
     * always answer, and never wait here for another [PdfViewer.saveDocument] of the same document:
     * neither would end. [PdfViewer.save] works here.
     *
     * @return [uniffi.epdf_viewer_host.SaveOutcome.SAVED] once the file is stored, or
     *   [uniffi.epdf_viewer_host.SaveOutcome.CANCELLED].
     */
    public suspend fun saveFile(file: ViewerFile, context: SaveFileContext): SaveOutcome
}

/** A [ViewerPlatform] that asks the user for files. */
public interface ViewerFilePicker : ViewerPlatform {
    /**
     * Asks the user for a file.
     *
     * @param request what the file is for, and which types make sense.
     * @return the file, or `null` when the user picks none. Throwing a `CancellationException` says
     *   the same. Anything else you throw fails the pick.
     */
    public suspend fun pickFile(request: PickFileRequest): ViewerFile?
}

/** A [ViewerPlatform] that shows messages. */
public interface ViewerAlertPresenter : ViewerPlatform {
    /**
     * Shows a message of a document's: what a script says, or why a form refuses a value.
     *
     * Calls come one at a time. Return once the user has closed the message, and the next one waits
     * for that. The document doesn't wait. A message that still waits when the platform is replaced
     * or the viewer goes away never comes, and [PdfViewer.observeReportedErrors] says so. What you
     * throw is reported there as "alert failed", without your own message: log that here.
     *
     * @param message the document's words. Show them as plain text, and say that the document is
     *   speaking.
     * @param title the title the document gives, if any.
     * @param documentId the document it comes from, when there is one.
     */
    public suspend fun alert(message: String, title: String?, documentId: String?)
}

/**
 * A file with its `name`, its `contentType`, such as `application/pdf`, and its `bytes`.
 * `contentType` is empty when nobody knows it.
 */
public typealias ViewerFile = uniffi.epdf_viewer_host.ViewerFile
/**
 * What a file is that a [ViewerFileSaver] stores (`kind`), and the document it comes from.
 * `documentId` is `null` for a file of no document, such as a stamp library.
 */
public typealias SaveFileContext = uniffi.epdf_viewer_host.SaveFileContext
/**
 * What a file is that the viewer saves: one of the `SaveFileKind*` variants below. Only
 * [SaveFileKindDocument] is the document itself.
 */
public typealias SaveFileKind = uniffi.epdf_viewer_host.SaveFileKind
/** The document, with every change. */
public typealias SaveFileKindDocument = uniffi.epdf_viewer_host.SaveFileKind.Document
/** A picture of a part of a page. */
public typealias SaveFileKindSnapshot = uniffi.epdf_viewer_host.SaveFileKind.Snapshot
/** A file the document carries. */
public typealias SaveFileKindAttachment = uniffi.epdf_viewer_host.SaveFileKind.Attachment
/** Some of the document's pages, as a PDF. */
public typealias SaveFileKindPages = uniffi.epdf_viewer_host.SaveFileKind.Pages
/** The document as it was when it was signed. */
public typealias SaveFileKindSignedRevision = uniffi.epdf_viewer_host.SaveFileKind.SignedRevision
/** A stamp library, as a PDF. */
public typealias SaveFileKindStampLibrary = uniffi.epdf_viewer_host.SaveFileKind.StampLibrary
/** A saved signature, as a PDF. */
public typealias SaveFileKindSignature = uniffi.epdf_viewer_host.SaveFileKind.Signature
/** A kind this version has no case for, by its `name`. */
public typealias SaveFileKindOther = uniffi.epdf_viewer_host.SaveFileKind.Other
/**
 * What a [ViewerFilePicker] is asked for: what the file is for (`kind`), the document it goes into
 * (`documentId`), and the tool that asks (`tool`).
 *
 * `accept` names the types that make sense, as MIME types and extensions (`.pdf,application/pdf`), or
 * is `null` for any. It's a hint for your dialog: the viewer looks at the file itself.
 */
public typealias PickFileRequest = uniffi.epdf_viewer_host.PickFileRequest
/** What a file the user picks is for: one of the `PickFileKind*` variants below. */
public typealias PickFileKind = uniffi.epdf_viewer_host.PickFileKind
/** A document to open. */
public typealias PickFileKindDocument = uniffi.epdf_viewer_host.PickFileKind.Document
/** A PDF whose pages go into the document. */
public typealias PickFileKindPages = uniffi.epdf_viewer_host.PickFileKind.Pages
/** A file the document will carry. */
public typealias PickFileKindAttachment = uniffi.epdf_viewer_host.PickFileKind.Attachment
/** A picture to place on a page. */
public typealias PickFileKindStamp = uniffi.epdf_viewer_host.PickFileKind.Stamp
/** A stamp library to add. */
public typealias PickFileKindStampLibrary = uniffi.epdf_viewer_host.PickFileKind.StampLibrary
/** A picture of a signature or initials to save. */
public typealias PickFileKindSignature = uniffi.epdf_viewer_host.PickFileKind.Signature
/** A kind this version has no case for, by its `name`. */
public typealias PickFileKindOther = uniffi.epdf_viewer_host.PickFileKind.Other
/**
 * The tool that asks for a file: its `id`, such as `stamp`, and the `page` and the `point` the user
 * tapped, where the file goes. The point is in points from the page's top left, y down.
 */
public typealias PickFileTool = uniffi.epdf_viewer_host.PickFileTool
/**
 * How a [ViewerFileSaver] and [PdfViewer.saveDocument] end a save: `SAVED` when your app stored the file, or `CANCELLED` when the
 * user cancelled and the document still has its unsaved changes.
 */
public typealias SaveOutcome = uniffi.epdf_viewer_host.SaveOutcome

/**
 * [platform] as the viewer's platform trait. It answers every completion on every path, so the app
 * never sees one.
 *
 * Its calls run in a scope nothing cancels: a file being written when the viewer closes is still
 * written to its end.
 */
internal class ViewerPlatformAdapter(private val platform: ViewerPlatform) : uniffi.epdf_viewer_host.ViewerPlatform {
    private val calls = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    override fun support(): ViewerPlatformSupport = ViewerPlatformSupport(
        openUri = platform is ViewerUriOpener,
        saveFile = platform is ViewerFileSaver,
        pickFile = platform is ViewerFilePicker,
        alert = platform is ViewerAlertPresenter,
    )

    override fun openUri(address: String, documentId: String?) {
        if (platform is ViewerUriOpener) finished { platform.openUri(address, documentId) }
    }

    override fun alert(message: String, title: String?, documentId: String?) {
        if (platform is ViewerAlertPresenter) finished { platform.alert(message, title, documentId) }
    }

    override fun saveFile(file: ViewerFile, context: SaveFileContext, completion: SaveFileCompletion) {
        calls.launch {
            // Closing it ends an unanswered call now, not when the garbage collector runs.
            completion.use {
                try {
                    if (platform !is ViewerFileSaver) return@launch
                    when (platform.saveFile(file, context)) {
                        SaveOutcome.SAVED -> completion.saved()
                        SaveOutcome.CANCELLED -> completion.cancelled()
                    }
                } catch (e: Throwable) {
                    failing({ saveFailure(e) }, completion::failWith)
                }
            }
        }
    }

    override fun pickFile(request: PickFileRequest, completion: PickFileCompletion) {
        calls.launch {
            completion.use {
                try {
                    if (platform !is ViewerFilePicker) return@launch
                    val file = platform.pickFile(request)
                    if (file == null) completion.cancelled() else completion.picked(encodable(file))
                } catch (e: Throwable) {
                    failing({ pickFailure(e) }, completion::failWith)
                }
            }
        }
    }

    /** [file] with a name and a type that the bindings can encode. */
    private fun encodable(file: ViewerFile): ViewerFile =
        file.copy(name = wellFormed(file.name), contentType = wellFormed(file.contentType))

    /**
     * Fails a call with [failure], or with a fixed text when the error can't even be read: an app's
     * exception may throw from its own `message`. Unanswered, the call would hold up every later save
     * of its document.
     */
    private inline fun failing(failure: () -> HostFailure, failWith: (HostFailure) -> Unit) {
        try {
            failWith(failure())
        } catch (e: Throwable) {
            failWith(HostFailure(name = "Error", code = PdfException.Code.OPERATION_FAILED.value, detail = "the app failed with an error that can't be read"))
        }
    }

    /**
     * [error] as the answer to a save. The app says the user's cancel by returning, so an error never is
     * one: a save whose scope was cancelled, or whose `withTimeout` ran out, failed. Rust reads a cancel
     * out of `operation-cancelled`, out of the engine's `Aborted`, and out of the name `AbortError` when
     * it doesn't know the code. So only a code from [SAVE_CODES] passes, and any other is
     * `operation-failed`.
     */
    private fun saveFailure(error: Throwable): HostFailure =
        if (error !is CancellationException && PdfException.from(error).code in SAVE_CODES) HostFailure(error) else failed(error)

    /** [error] as the answer to a pick, where a `CancellationException` is the user's cancel, but not a `withTimeout` that ran out. */
    private fun pickFailure(error: Throwable): HostFailure =
        if (error is TimeoutCancellationException) failed(error) else HostFailure(error)

    private fun failed(error: Throwable): HostFailure =
        HostFailure(name = wellFormed(error.javaClass.simpleName), code = PdfException.Code.OPERATION_FAILED.value, detail = readable(error))

    /**
     * Holds the calling thread until [body] is done. The bindings give `openUri` and `alert` a thread
     * each and call one at a time, so this keeps the app's calls in order and blocks nothing else.
     * [body] runs on another thread: a call to the viewer that its answer resumed here would nest one
     * JNA callback in another (see `bridgedCancellable`).
     */
    private fun finished(body: suspend () -> Unit) {
        try {
            runBlocking(Dispatchers.Default) { body() }
        } catch (e: Throwable) {
            throw HostExceptionFailed(readable(e))
        }
    }

    private companion object {
        /** The codes a failed save can carry: `code::ALL` in `crates/epdf-kernel/src/error.rs`, without the one for a cancel. */
        val SAVE_CODES = setOf(
            PdfException.Code.PERMISSION_DENIED,
            PdfException.Code.UNSUPPORTED,
            PdfException.Code.NOT_FOUND,
            PdfException.Code.NOT_READY,
            PdfException.Code.INVALID_INPUT,
            PdfException.Code.CONFLICT,
            PdfException.Code.INSTANCE_CLOSED,
            PdfException.Code.OPERATION_FAILED,
        )
    }
}
