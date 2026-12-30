package com.embedpdf

import android.net.Uri
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import uniffi.epdf_viewer_host.DocumentEventListener
import uniffi.epdf_viewer_host.OpenDocumentOptions
import uniffi.epdf_viewer_host.SyncStorageConfig
import uniffi.epdf_viewer_host.ViewerHost
import java.net.URL
import java.util.concurrent.atomic.AtomicBoolean

/**
 * A viewer: the kernel, its plugins and the documents open in it.
 *
 * Call [start] before opening documents and [destroy] when you're done.
 * Suspending operations report failures as [PdfException] and propagate the
 * calling coroutine's `CancellationException`. Observation methods return flows.
 * [close] is the blocking, best-effort release for `use {}`.
 *
 * @param documentFetcher the transport for [open] with a URL or a `Uri`;
 *   [HttpDocumentFetcher] by default, [ContentResolverDocumentFetcher] for
 *   `content:` sources. A fetcher that
 *   throws fails that open and is reported on [observeReportedErrors]; it
 *   never reaches the kernel's thread.
 * @throws PdfException when the config is refused.
 * @sample com.embedpdf.samples.searchADocument
 */
public class PdfViewer(
    config: ViewerConfig,
    documentFetcher: DocumentFetcher = HttpDocumentFetcher(),
) : AutoCloseable {
    private val revisionHub = stateRevisionHub()
    private val errorHub = reportedErrorHub()
    internal val registry: StreamRegistry = StreamRegistry()
    private val released = AtomicBoolean(false)

    /** Whether [close] released the native handle. */
    internal val isReleased: Boolean get() = released.get()

    /**
     * Where the calls of each [SyncStorage] and each [SyncConnect] run, cancelled when the viewer
     * is destroyed or closed: a call the kernel still waits for then fails, and the kernel
     * releases what it held.
     */
    internal val storageScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /**
     * The script engine's reports, held until the first document opens or
     * [actions] is first asked for (see [reportUnavailableJavaScript]).
     */
    private val scriptReports = HeldReports(errorHub)

    /** The config's script engine, when it says whether it works here. */
    @OptIn(EmbedPdfEngineIntegration::class)
    private val scriptEngine: ScriptEngineAvailability? = config.actions?.javascript
        ?.takeIf { it.enabled }
        ?.engine as? ScriptEngineAvailability

    /**
     * Why PDF JavaScript is off although the config enables it: its engine
     * doesn't work on this device. Reported once, through [scriptReports].
     */
    @OptIn(EmbedPdfEngineIntegration::class)
    private val javaScriptUnavailable: String? = scriptEngine?.unavailableReason

    init {
        javaScriptUnavailable?.let {
            scriptReports.report(PdfException(PdfException.Code.UNSUPPORTED, it, "NotSupportedError"))
        }
        @OptIn(EmbedPdfEngineIntegration::class)
        scriptEngine?.attach(scriptReports)
    }

    /** The config's [SyncConnect], as a connector of this viewer's own, bound below. */
    private val connector: SyncConnectorBridge? = (config.sync?.connector as? SyncConnectorBridge)?.unbound()

    internal val host: ViewerHost = try {
        ViewerHost.newWithFetcher(
            withoutUnavailableJavaScript(connector?.let { config.copy(sync = config.sync?.copy(connector = it)) } ?: config),
            StateRelay(revisionHub, errorHub),
            GuardedFetcher(documentFetcher, errorHub),
        )
    } catch (e: Exception) {
        throw PdfException.from(e)
    }

    init {
        connector?.bind(this)
    }

    /** `PdfViewer(config, documentFetcher)` for a config described by a builder. */
    public constructor(builder: ViewerConfigBuilder, documentFetcher: DocumentFetcher = HttpDocumentFetcher()) :
        this(builder.build(), documentFetcher)

    // ── streams ──

    /**
     * Revisions of the viewer's state. Each collection is its own subscription,
     * installed when collection starts: read an initial snapshot after it
     * starts, and each revision invalidates that snapshot. Revisions coalesce,
     * cancellation affects this collector only, and the flow completes when the
     * viewer is destroyed.
     */
    public fun observeStateRevisions(): Flow<Long> = revisionHub.flow()

    /**
     * The errors the kernel reports rather than throws: a listener that failed,
     * a foreign handler that threw (`HostError`), a [DocumentFetcher] that
     * threw. Each collection is its own subscription, installed when collection
     * starts, and sees only errors reported after that, so start collecting
     * before the call that might report one. Each collector keeps the newest
     * 16, cancellation affects this collector only, and the flow completes when
     * the viewer is destroyed.
     * @sample com.embedpdf.samples.followReportedErrors
     */
    public fun observeReportedErrors(): Flow<PdfException> = errorHub.flow()

    /**
     * Opens, closes, locks and failures of documents, in order. Each collection
     * subscribes when it starts and completes when the viewer is destroyed.
     * @sample com.embedpdf.samples.followDocumentEvents
     */
    public fun observeDocumentEvents(): Flow<DocumentEvent> = registry.stream { channel ->
        host.subscribeDocuments(
            object : DocumentEventListener {
                override fun onEvent(event: DocumentEvent) {
                    channel.trySend(event)
                }
            },
        )
    }

    // ── lifecycle ──

    /**
     * Runs every workspace plugin's setup, in dependency order.
     *
     * Call it once, before you open documents. A second call waits on the
     * first and returns its result, except after a failed start: then every
     * later call throws.
     *
     * @throws PdfException when a plugin's setup fails, which leaves the
     *   viewer unusable, or with [PdfException.Code.INSTANCE_CLOSED] after
     *   [destroy] or [close].
     */
    public suspend fun start() {
        call { host.start() }
    }

    /**
     * Destroys the kernel and its plugins and completes every flow. A second
     * call throws `instance-closed`, as does every call after it. Cancelling
     * the caller still tears the viewer down.
     */
    public suspend fun destroy() {
        var alreadyClosed = false
        try {
            call { host.destroyViewer() }
        } catch (e: PdfException) {
            // Already destroyed or closed: the teardown already ran.
            alreadyClosed = e.code == PdfException.Code.INSTANCE_CLOSED
            throw e
        } finally {
            // Also when the caller is cancelled: the viewer is torn down
            // either way, and its flows complete.
            if (!alreadyClosed) tearDown()
        }
    }

    private fun tearDown() {
        host.shutdown()
        finishStreams()
        storageScope.cancel()
    }

    /**
     * Stops the kernel thread without waiting for plugins to tear down, completes
     * every flow and releases the native handle. You can call this more than once
     * or after [destroy]. Operations that need the native handle then fail with
     * `instance-closed`. Observations collected after close complete immediately.
     */
    override fun close() {
        if (!released.compareAndSet(false, true)) return
        host.shutdown()
        finishStreams()
        storageScope.cancel()
        host.close()
    }

    // ── opening ──

    /**
     * Bytes that are not a PDF fail the open (`operation-failed`, "failed to
     * open base document") and leave a `FAILED` tab. A wrong [password] does
     * not fail it: the document opens `LOCKED`, and its `Locked` event says a
     * password was given.
     *
     * With [sync] the document keeps annotation sync in that order, read
     * through [PdfViewer.sync]: `CLIENT` exchanges records with other copies of
     * the file, `SERVER` keeps each edit waiting for a server's answer, and `OFF`
     * keeps none even when the viewer has a sync of its own
     * ([ViewerConfigBuilder.sync]); `null` follows the viewer's. The annotations
     * a session makes get names that start with [annotationNamePrefix] when it
     * is given, else the viewer's; the prefix applies without [sync] too.
     *
     * [syncStorage] keeps a server-ordered document's unconfirmed edits, so they
     * survive a restart (see [SyncStorage]), used as [syncStorageOptions] say. It
     * needs `sync = OpenSync.SERVER` and a viewer [identity][ViewerConfigBuilder.identity]
     * whose `userId` isn't blank, else the open throws `invalid-input`; a storage
     * that fails or answers [PdfException.Code.STORAGE_BUSY] fails the open. Without
     * `doc.annotate.read`, `doc.download`, `doc.annotate.modify` and `doc.annotate.import`,
     * or when a signature forbids changing annotations, the open throws
     * [PdfException.Code.PERMISSION_DENIED].
     *
     * Where a copy can receive an edit before the annotation it edits, give
     * each author a prefix of their own, such as `alice:`, that doesn't start
     * with another author's. The receiving copy has to pass the same value as
     * the [SyncAuthor]'s `namePrefix`. With another value the annotation waits
     * for an owner that may never arrive.
     * @sample com.embedpdf.samples.openBytes
     */
    public suspend fun open(
        bytes: ByteArray,
        name: String? = null,
        password: String? = null,
        activate: Boolean = true,
        sync: OpenSync? = null,
        annotationNamePrefix: String? = null,
        syncStorage: SyncStorage? = null,
        syncStorageOptions: SyncStorageOptions = SyncStorageOptions(),
    ): DocumentInfo = measured("open") {
        call { host.openDocument(bytes, openOptions(name, password, activate, sync, annotationNamePrefix, syncStorage, syncStorageOptions)) }
    }.also { reportUnavailableJavaScript() }

    /**
     * Opens a URL through the kernel's loading tab using the viewer's
     * [DocumentFetcher]. Cancelling the calling coroutine closes the tab and
     * cancels its transport before the cancellation propagates, also when the
     * document finished opening as the cancel arrived. One narrow window
     * remains: a cancel that arrives after the open returned its answer and
     * the discard check passed, but before the caller resumed, leaves the
     * document open while the caller sees its cancellation. HTTP failures
     * and non-PDF responses leave a failed tab that [retry] can reopen.
     * [sync], [annotationNamePrefix] and the storage are as for bytes.
     * @sample com.embedpdf.samples.openFromUrl
     */
    public suspend fun open(
        url: URL,
        name: String? = null,
        password: String? = null,
        activate: Boolean = true,
        sync: OpenSync? = null,
        annotationNamePrefix: String? = null,
        syncStorage: SyncStorage? = null,
        syncStorageOptions: SyncStorageOptions = SyncStorageOptions(),
    ): DocumentInfo = openUrl(url.toString(), openOptions(name, password, activate, sync, annotationNamePrefix, syncStorage, syncStorageOptions))

    /**
     * [open] with a URL, for an Android [Uri]. A `content:` Uri needs a
     * [ContentResolverDocumentFetcher] as the viewer's fetcher; the default
     * fetcher fails it.
     * @sample com.embedpdf.samples.openContentUri
     */
    public suspend fun open(
        uri: Uri,
        name: String? = null,
        password: String? = null,
        activate: Boolean = true,
        sync: OpenSync? = null,
        annotationNamePrefix: String? = null,
        syncStorage: SyncStorage? = null,
        syncStorageOptions: SyncStorageOptions = SyncStorageOptions(),
    ): DocumentInfo = openUrl(uri.toString(), openOptions(name, password, activate, sync, annotationNamePrefix, syncStorage, syncStorageOptions))

    private suspend fun openUrl(url: String, options: OpenDocumentOptions): DocumentInfo =
        measured("open") {
            callCancellable(closeDiscarded) { token ->
                host.openUrl(url, options, token)
            }
        }.also { reportUnavailableJavaScript() }

    /**
     * Restores a `saveLayer` artifact over its original PDF base. Cancelling the
     * calling coroutine closes its loading tab, apart from the narrow window
     * the URL [open] describes. The engine validates the
     * artifact and base.
     * @sample com.embedpdf.samples.saveAndRestoreLayer
     */
    public suspend fun open(
        base: ByteArray,
        layer: ByteArray,
        name: String? = null,
        password: String? = null,
        activate: Boolean = true,
        sync: OpenSync? = null,
        annotationNamePrefix: String? = null,
        syncStorage: SyncStorage? = null,
        syncStorageOptions: SyncStorageOptions = SyncStorageOptions(),
    ): DocumentInfo = measured("open") {
        callCancellable(closeDiscarded) { token ->
            val options = openOptions(name, password, activate, sync, annotationNamePrefix, syncStorage, syncStorageOptions)
            host.openLayerDocument(base, layer, options, token)
        }
    }.also { reportUnavailableJavaScript() }

    /**
     * Retries a failed source in its tab position without activating it. Use
     * the returned ready identity: the engine may replace the pending tab id.
     * Close its loading tab to cancel; coroutine cancellation does not cancel a
     * retry.
     * @sample com.embedpdf.samples.retryFailedOpens
     */
    public suspend fun retry(document: DocumentInfo): DocumentInfo = call { host.retryDocument(document.id) }

    /**
     * Unlocks a document that opened `LOCKED` (password-protected and opened
     * without one or with a wrong one). Throws `permission-denied` for a wrong
     * password, with the engine's own message ("incorrect document password");
     * the tab stays locked.
     * @sample com.embedpdf.samples.openProtected
     */
    public suspend fun unlock(document: DocumentInfo, password: String) {
        call { host.unlockDocument(document.id, password) }
    }

    // ── tabs ──

    /**
     * Changes the tab's display name, the `name` of its [DocumentInfo]. It
     * doesn't touch the PDF's own title.
     *
     * A loading tab takes the name too. A document the viewer doesn't have is
     * ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun rename(document: DocumentInfo, name: String) {
        call { host.renameDocument(document.id, name) }
    }

    /**
     * Closes the document's tab, whatever state it's in.
     *
     * Closing a loading tab cancels its load. Unsaved edits are gone: call
     * [save] or [saveDocument] first to keep them. The tab's capabilities throw
     * [PdfException.Code.INSTANCE_CLOSED] afterwards, and
     * [observeDocumentEvents] delivers `Closed`. A document the viewer
     * doesn't have returns without an error.
     *
     * A [save] or [saveLayer] that runs meanwhile finishes and returns its
     * bytes, and a [saveDocument] your app already has ends as your app
     * answers.
     *
     * @throws PdfException when the close fails, or with
     *   [PdfException.Code.INSTANCE_CLOSED] after [destroy] or [close].
     */
    public suspend fun close(document: DocumentInfo) {
        call { host.closeDocument(document.id) }
    }

    /**
     * Closes every tab, one at a time in tab order, and returns when the last
     * has closed.
     *
     * @throws PdfException when a close fails, which stops the ones after it,
     *   or with [PdfException.Code.INSTANCE_CLOSED] after [destroy] or [close].
     */
    public suspend fun closeAll() {
        call { host.closeAllDocuments() }
    }

    /** Includes loading, failed and locked tabs. */
    public suspend fun documents(): List<DocumentInfo> = call { host.documents() }

    /** Includes loading, failed and locked tabs; `null` selects the active tab. */
    public suspend fun document(id: String? = null): DocumentInfo? = call { host.document(id) }

    /**
     * Whether the viewer has a tab with this document id.
     *
     * @param id a [DocumentInfo] `id`.
     * @return `true` for a tab in any state: loading, locked, ready or failed.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun hasDocument(id: String): Boolean = call { host.hasDocument(id) }

    /**
     * The number of tabs, in any state.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close], or with [PdfException.Code.INVALID_STATE] for a count past
     *   `Int`.
     */
    public suspend fun documentCount(): Int = call { host.documentCount() }.toIntResult("document count")

    /**
     * The tab the viewer treats as current, or `null` when there is none.
     *
     * Calls that take an optional document, such as [page] and [allows], act
     * on this one when you pass `null`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun activeDocument(): DocumentInfo? = call { host.activeDocument() }

    /**
     * The id of [activeDocument], without reading the rest of its record.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun activeDocumentId(): String? = call { host.activeDocumentId() }

    /**
     * Makes [document] the active tab. A loading tab can be active.
     *
     * A document the viewer doesn't have is ignored, and the active tab stays
     * as it was.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun setActive(document: DocumentInfo) {
        call { host.setActiveDocument(document.id) }
    }

    /**
     * Every tab's document id, in tab order.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun documentOrder(): List<String> = call { host.documentOrder() }

    /** Must be a permutation of the current order, or throws `invalid-input`. */
    public suspend fun setDocumentOrder(ids: List<String>) {
        call { host.setDocumentOrder(ids) }
    }

    /** Clamped into the order. */
    public suspend fun move(document: DocumentInfo, toIndex: Int) {
        call { host.moveDocument(document.id, toIndex.toLong()) }
    }

    /**
     * Exchanges the tab positions of two documents.
     *
     * When either document isn't in the order, nothing moves.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun swap(first: DocumentInfo, second: DocumentInfo) {
        call { host.swapDocuments(first.id, second.id) }
    }

    // ── pages ──

    /**
     * The document's pages, in order. The list is empty while the document is loading, locked or
     * failed. Throws `not-found` for a document the viewer doesn't have.
     *
     * @sample com.embedpdf.samples.listPages
     */
    public suspend fun pages(document: DocumentInfo): List<PageInfo> = measured("pages") {
        call { host.pages(document.id) }
    }

    /**
     * Uses the active document when [document] is `null`. A missing or closed
     * ref returns `null`, rather than the `not-found` of [pages].
     */
    public suspend fun page(ref: PageRef, document: DocumentInfo? = null): PageInfo? =
        call { host.page(ref, document?.id) }

    /** `null` for an index past the last page, or below zero. */
    public suspend fun page(index: Int, document: DocumentInfo? = null): PageInfo? =
        call { host.pageAt(index.toLong(), document?.id) }

    /**
     * -1 for a missing page or document.
     *
     * @sample com.embedpdf.samples.pageIdentity
     */
    public suspend fun index(page: PageRef, document: DocumentInfo? = null): Int =
        call { host.pageIndex(page, document?.id) }.toIntResult("page index")

    /** The page-list revision, or -1 when the document is absent. */
    public suspend fun pageRevision(document: DocumentInfo? = null): Long = call { host.pageRevision(document?.id) }

    // ── permissions and saving ──

    /**
     * Whether the document grants [permission].
     *
     * The answer is the document's security as the engine enforces it: the
     * viewer's `scope`, and the PDF's own permission flags where the scope
     * grants through `pdf.permissions`. Use it to enable or hide controls.
     * Most calls the user may not make are refused as well, those that apply
     * redactions included.
     * Signing a field that asks for a certification certifies the document
     * even when `doc.sign.certify` isn't allowed.
     *
     * @param document the document to ask about, or `null` for the active one.
     * @return `false` when the document isn't open, is locked, or failed.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun allows(permission: DocumentPermission, document: DocumentInfo? = null): Boolean =
        call { host.allows(permission.value, document?.id) }

    /**
     * Whether [save] and [saveLayer] may hand out the document's bytes: [allows]
     * for [DocumentPermission.DOWNLOAD].
     *
     * @param document the document to ask about, or `null` for the active one.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun canDownload(document: DocumentInfo? = null): Boolean = call { host.canDownload(document?.id) }

    /**
     * The complete document as PDF bytes, for the app to write wherever it
     * keeps files. [uniffi.epdf_viewer_host.SaveMode.INCREMENTAL] (the default) appends the edits after
     * the original bytes and keeps every signature valid; [uniffi.epdf_viewer_host.SaveMode.REWRITE]
     * writes a fresh file without the revision history, and a signed
     * document refuses it with `permission-denied`. Needs `doc.download` in
     * `ViewerConfig.scope`.
     *
     * A save that started runs to its end even when the caller is cancelled, and the caller then
     * sees its cancellation rather than the bytes (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     * @sample com.embedpdf.samples.saveToFile
     */
    public suspend fun save(document: DocumentInfo, mode: SaveMode = SaveMode.INCREMENTAL): ByteArray =
        measured("save") {
            callCancellable { token -> host.save(document.id, mode, token) }
        }

    /**
     * An editing-layer artifact, which needs its original base to restore with
     * `open(base, layer)`. Use [save] for a standalone PDF. Needs `doc.download`.
     *
     * Completing a signature makes the signed bytes the base: a layer saved afterwards holds only
     * what came after the signature, and is refused over the PDF you opened.
     *
     * A save that started runs to its end even when the caller is cancelled, and the caller then
     * sees its cancellation rather than the bytes (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     * @sample com.embedpdf.samples.saveAndRestoreLayer
     */
    public suspend fun saveLayer(document: DocumentInfo): ByteArray =
        callCancellable { token -> host.saveLayer(document.id, token) }

    // ── the app outside the viewer ──

    /**
     * Sets what your app does for the viewer outside it: open addresses, store files, ask the user
     * for one, and show a document's messages. `null` takes it away. See [ViewerPlatform].
     *
     * Set it once, before you open documents. Calls the platform before already has go on with that
     * one, but addresses and messages that still wait their turn are dropped, also when you set the
     * same object again. So don't call this from a composable's body. Ignored after [close].
     *
     * With a [StandardCommandsPlatform] that saves files set too, [saveDocument] saves through your
     * [ViewerFileSaver], and `document:download` and `snapshot:save` through the commands platform. Pass
     * `savesFiles = false` to [setCommandsPlatform] to have them all come here.
     *
     * @throws PdfException when the viewer can't take it. The platform before stays.
     * @sample com.embedpdf.samples.setAPlatform
     */
    public fun setPlatform(platform: ViewerPlatform?) {
        if (isReleased) return
        try {
            host.setPlatform(platform?.let(::ViewerPlatformAdapter))
        } catch (e: Exception) {
            throw PdfException.from(e)
        }
    }

    /**
     * Saves the document through your app: the PDF goes to your [ViewerFileSaver], or to the
     * [StandardCommandsPlatform] when only that one saves files, and this returns once it's stored.
     *
     * After [uniffi.epdf_viewer_host.SaveOutcome.SAVED] the document has no unsaved changes, unless
     * one came in meanwhile. After [uniffi.epdf_viewer_host.SaveOutcome.CANCELLED] or an error it
     * keeps them. [save] gives you the bytes instead and needs no platform. The document counts as saved
     * as soon as those hold every change, whether you store them or not. Only while your app stores a
     * file for this function does a [save] leave that as it is.
     *
     * Saves of one document take turns. Until your app has answered one, the next waits, the
     * `document:download` command too, and neither closing the document nor setting another platform
     * ends that wait. A save that waits is cancelled when its document closes. A document you open
     * again has a new id and doesn't wait.
     *
     * Cancelling the caller cancels the save until your app has the file. After that only your app
     * ends it: the caller waits for the answer, then sees its cancellation.
     *
     * @param document the document to save. It needs `doc.download`.
     * @param mode how to write the file, as for [save].
     * @throws PdfException with [PdfException.Code.UNSUPPORTED] when nobody saves files, an error with
     *   your app's message when it couldn't store the file, with the code [ViewerFileSaver.saveFile]
     *   describes, or [PdfException.Code.PERMISSION_DENIED] as [save] does.
     * @sample com.embedpdf.samples.saveThroughTheApp
     */
    public suspend fun saveDocument(document: DocumentInfo, mode: SaveMode = SaveMode.INCREMENTAL): SaveOutcome =
        measured("saveDocument") {
            callCancellable { token -> host.saveDocument(document.id, mode, token) }
        }

    // ── settings ──

    /**
     * Presentation hints for native chrome. CSS strings are returned for the
     * app to interpret; they do not paint UI or change engine authorization.
     */
    public suspend fun settings(): ViewerSettings = call { host.viewerSettings() }

    /**
     * Omitted fields stay unchanged; `clear` writes `null`. Observe changes
     * through [observeStateRevisions]. Engine scope is fixed when the viewer is
     * created.
     */
    public suspend fun updateSettings(patch: ViewerSettingsPatch) {
        call { host.updateViewerSettings(patch) }
    }

    /**
     * Puts every viewer setting back to the value it had when the viewer was
     * built, undoing every [updateSettings].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after [destroy]
     *   or [close].
     */
    public suspend fun resetSettings() {
        call { host.resetViewerSettings() }
    }

    // ── internals ──

    /** [bridged], refusing with `instance-closed` once [close] released the handle. */
    internal suspend fun <T> call(block: suspend () -> T): T = bridged {
        if (released.get()) throw closedException()
        block()
    }

    /** [bridgedCancellable], refusing with `instance-closed` once [close] released the handle. */
    internal suspend fun <T> callCancellable(
        onDiscard: (suspend (T) -> Unit)? = null,
        keepResolved: Boolean = false,
        block: suspend (uniffi.epdf_ffi.CancelToken) -> T,
    ): T {
        if (released.get()) throw closedException()
        return bridgedCancellable(onDiscard, keepResolved, block)
    }

    /** The options of one open; [syncStorage] runs in [storageScope]. */
    private fun openOptions(
        name: String?,
        password: String?,
        activate: Boolean,
        sync: OpenSync?,
        annotationNamePrefix: String?,
        syncStorage: SyncStorage?,
        syncStorageOptions: SyncStorageOptions,
    ): OpenDocumentOptions = OpenDocumentOptions(
        name = name,
        password = password,
        activate = activate,
        sync = sync,
        annotationNamePrefix = annotationNamePrefix,
        syncStorage = syncStorage?.let { SyncStorageConfig(SyncStorageAdapter(it, storageScope), syncStorageOptions) },
    )

    /** Closes a document an open made after its caller was cancelled. */
    private val closeDiscarded: suspend (DocumentInfo) -> Unit = { document -> host.closeDocument(document.id) }

    /**
     * Sends the script engine's held reports (the one that PDF JavaScript is
     * off among them) the first time a document opens or [actions] is asked
     * for, and every later one at once. The error hub doesn't replay, so a
     * report reaches the collectors subscribed when it is sent: holding them
     * lets a collector that subscribed after the viewer was built, but before
     * the first open, receive them.
     */
    internal fun reportUnavailableJavaScript() {
        scriptReports.release()
    }

    /** [config] with JavaScript disabled when its engine doesn't work here. */
    private fun withoutUnavailableJavaScript(config: ViewerConfig): ViewerConfig {
        if (javaScriptUnavailable == null) return config
        val actions = config.actions ?: return config
        val javascript = actions.javascript ?: return config
        return config.copy(actions = actions.copy(javascript = javascript.copy(enabled = false, engine = null)))
    }

    private fun closedException() =
        PdfException(PdfException.Code.INSTANCE_CLOSED, "The viewer has shut down.", "Closed")

    private fun finishStreams() {
        registry.finishAll()
        revisionHub.finish()
        errorHub.finish()
    }
}

/**
 * Keeps a [DocumentFetcher] that throws away from the kernel's thread: the
 * open it was serving fails with the exception's message, and the exception is
 * reported.
 */
private class GuardedFetcher(
    private val fetcher: DocumentFetcher,
    private val errors: BroadcastHub<PdfException>,
) : DocumentFetcher {
    override fun fetch(url: String, completion: DocumentFetchCompletion): DocumentFetchCancellation {
        val cancellation = try {
            fetcher.fetch(url, completion)
        } catch (e: Exception) {
            errors.send(PdfException.from(e))
            completion.failWith(HostFailure(e))
            return EmptyCancellation
        }
        return GuardedCancellation(cancellation, errors)
    }
}

private class GuardedCancellation(
    private val cancellation: DocumentFetchCancellation,
    private val errors: BroadcastHub<PdfException>,
) : DocumentFetchCancellation {
    override fun cancel() {
        try {
            cancellation.cancel()
        } catch (e: Exception) {
            errors.send(PdfException.from(e))
        }
    }
}
