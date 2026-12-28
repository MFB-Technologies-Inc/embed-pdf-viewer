package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_redaction.RedactionEventListener
import uniffi.epdf_plugin_redaction.RedactionHandle

/**
 * The redaction plugin's settings as they stand, every field filled in: the `fill` colour painted
 * over a region on apply and the label's `overlayText` style. They are shared by every document the
 * viewer opens.
 */
public typealias RedactionSettings = uniffi.epdf_plugin_redaction.RedactionSettings
/**
 * The label style in [RedactionSettings]: its CSS hex `color`, its `fontFamily`, and its `fontSize`
 * in points, where 0 fits the label to the region.
 */
public typealias RedactionTextSettings = uniffi.epdf_plugin_redaction.RedactionTextSettings

/**
 * The redaction plugin's registration in `ViewerConfig`, and the patch
 * [RedactionCapability.updateSettings] takes. `fill` is a CSS hex colour, black when `null`;
 * `overlayText` styles the label, white Helvetica fitted to the region when `null`. New marks take
 * their look from these settings.
 */
public typealias RedactionConfig = uniffi.epdf_plugin_redaction.RedactionConfig
/**
 * The label style in a [RedactionConfig]. `color` is a CSS hex colour (white when `null`), and
 * `fontSize` is in points, where 0 fits the label to the region.
 */
public typealias RedactionOverlayText = uniffi.epdf_plugin_redaction.RedactionOverlayText
/**
 * A pending redaction: a `redact` annotation not yet applied.
 *
 * A mark is a view of its annotation, so deleting the annotation removes the mark. `bounds` is in
 * page space (points from the top-left, y down), and `pageIndex` is `null` when the viewer's page
 * list doesn't hold the page. `overlayText` is the label the region shows once applied, and
 * `repeat` tiles it across the region.
 */
public typealias RedactionMark = uniffi.epdf_plugin_redaction.RedactionMark
/**
 * How a mark covers its region: `AREA`, a rectangle (from [RedactionCapability.markArea] or
 * [RedactionCapability.markPage]), or `TEXT`, per-line quads over text (from a selection or a
 * search hit).
 */
public typealias RedactionMarkKind = uniffi.epdf_plugin_redaction.RedactionMarkKind
/**
 * The other annotations an apply is expected to remove: those whose rectangle overlaps a mark's
 * region. `count` is the length of `refs`.
 *
 * It's an estimate made from the annotations the viewer has loaded. The [RedactionApplyResult] says
 * what the apply actually removed.
 */
public typealias RedactionCollateral = uniffi.epdf_plugin_redaction.RedactionCollateral
/**
 * A change to a mark's label. `overlayText` sets the label, `clearOverlayText` removes it, and
 * `repeat` controls whether it tiles across the region. Leave it `null` to keep its current
 * value or pass `false` to stop repeating. Setting `overlayText` and `clearOverlayText` together
 * fails with [PdfException.Code.INVALID_INPUT].
 */
public typealias RedactionLabelPatch = uniffi.epdf_plugin_redaction.RedactionLabelPatch
/**
 * What [RedactionCapability.unmark] and [RedactionCapability.clearPending] did: the marks removed
 * (`applied`), the refs that weren't pending marks (`skipped`), and the marks that couldn't be
 * removed (`failed`).
 */
public typealias RedactionUnmarkResult = uniffi.epdf_plugin_redaction.RedactionUnmarkResult
/** A ref an unmark passed over, with the `reason`, such as `not a pending redaction mark`. */
public typealias RedactionSkipped = uniffi.epdf_plugin_redaction.RedactionSkipped
/**
 * A mark an unmark couldn't remove, with the plugin error: its kernel `code` (such as
 * `permission-denied`), `message`, the `capability` that refused, and the `permission` it needed,
 * when one is named.
 */
public typealias RedactionUnmarkFailure = uniffi.epdf_plugin_redaction.RedactionUnmarkFailure
/**
 * What an apply did.
 *
 * `scope` is what was applied, `results` holds one entry per page, and `removedAnnotationCount`
 * counts the annotations removed alongside the marks (every other annotation under them, popups and
 * detached widgets), not the marks themselves. `opId` is the operation id of the document change.
 */
public typealias RedactionApplyResult = uniffi.epdf_plugin_redaction.RedactionApplyResult
/**
 * What an apply covered: [RedactionApplyScopePages], every mark on each page, or
 * [RedactionApplyScopeAnnotations], exactly these marks.
 */
public typealias RedactionApplyScope = uniffi.epdf_plugin_redaction.RedactionApplyScope
/** An apply that covered every mark on each of its `pages`. */
public typealias RedactionApplyScopePages = uniffi.epdf_plugin_redaction.RedactionApplyScope.Pages
/** An apply that covered exactly the marks in its `refs`. */
public typealias RedactionApplyScopeAnnotations = uniffi.epdf_plugin_redaction.RedactionApplyScope.Annotations
/**
 * What an apply did to one page: its `status`, and `removedAnnotationCount`, the annotations
 * removed alongside the page's marks.
 */
public typealias RedactionPageResult = uniffi.epdf_plugin_redaction.RedactionPageResult
/**
 * `APPLIED`, or `UNCHANGED` for a page with no marks, which isn't a failure. An apply is all or
 * nothing, so there's no failed status: a page that fails makes the whole apply throw.
 */
public typealias RedactionPageStatus = uniffi.epdf_plugin_redaction.RedactionPageStatus
/**
 * What [RedactionCapability.observeEvents] delivers: [RedactionEventApplied] for a confirmed apply,
 * from this session or another, and [RedactionEventPendingChanged] when marks were created, changed
 * or removed on some pages.
 */
public typealias RedactionEvent = uniffi.epdf_plugin_redaction.RedactionEvent
/** A confirmed apply, from this session or another, with its `result`. */
public typealias RedactionEventApplied = uniffi.epdf_plugin_redaction.RedactionEvent.Applied
/** Marks were created, changed or removed on these `pages`. */
public typealias RedactionEventPendingChanged = uniffi.epdf_plugin_redaction.RedactionEvent.PendingChanged

/**
 * A document's redactions: mark regions, review them, apply them. Get one
 * with [PdfViewer.redaction]; the viewer needs
 * `ViewerConfig(interaction = true, annotation = "", redaction = RedactionConfig())`.
 * It keeps the viewer alive. Operations that need the document fail with
 * `instance-closed` after it closes. [observeEvents] completes.
 *
 * [markSelection] also needs the selection plugin and [markMatches] the
 * search plugin; without it each throws `unsupported`. The redact tool
 * ([ToolId.REDACT]) needs the selection plugin too, and isn't registered
 * without it.
 *
 * A mark, unmark, label change or apply that started lands even when the
 * caller is cancelled, and the caller then sees its cancellation rather than
 * the result (see the
 * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)). Read [pending] again
 * after a cancelled one.
 *
 * An apply can leave the original of a redacted picture in the file, where no
 * page shows it. The
 * [redaction guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/redaction.html#pictures-that-stay-in-the-file)
 * says when, and what else can stay. A mark made from a scan's hidden text
 * can leave that text in the file too, which the guide also covers.
 * @sample com.embedpdf.samples.redactAName
 */
public class RedactionCapability internal constructor(
    private val handle: RedactionHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): RedactionSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. A `null` field leaves that setting as it is. */
    public suspend fun updateSettings(patch: RedactionConfig) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Whether [unmark] would remove this mark: it's a pending mark, and the annotation plugin would
     * delete it (it isn't locked or hidden, and the session may delete it and what goes with it).
     *
     * @param ref the mark's annotation.
     * @return `false` for a ref that isn't a pending mark.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canUnmark(ref: AnnotationRef): Boolean = viewer.call { handle.canUnmark(ref) }

    /**
     * Whether [updateLabel] would change this mark: it's a pending mark, and the annotation plugin
     * would update it (it isn't locked or hidden, and the session may update it).
     *
     * @param ref the mark's annotation.
     * @return `false` for a ref that isn't a pending mark.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canUpdateLabel(ref: AnnotationRef): Boolean = viewer.call { handle.canUpdateLabel(ref) }

    /** Pending marks, or those on one page. */
    public suspend fun pending(page: PageRef? = null): List<RedactionMark> = viewer.call { handle.pending(page) }

    /**
     * The pending mark for an annotation, or `null` when the ref isn't a pending mark.
     *
     * @param ref the mark's annotation.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun pendingItem(ref: AnnotationRef): RedactionMark? = viewer.call { handle.pendingItem(ref) }

    /**
     * How many marks wait to be applied.
     *
     * @param page one page to count, or `null` for the whole document.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun pendingCount(page: PageRef? = null): Int =
        viewer.call { handle.pendingCount(page) }.toIntResult("pending count")

    /** What applying [refs] (every pending mark when `null`) would also remove. */
    public suspend fun estimateCollateral(refs: List<AnnotationRef>? = null): RedactionCollateral =
        viewer.call { handle.estimateCollateral(refs) }

    /**
     * Marks the current text selection, one mark per page. Throws `unsupported` without the selection plugin.
     *
     * A selected page whose text isn't loaded is skipped without an error: call [SelectionCapability.ensureLoaded]
     * for every page first. Over many pages the returned list can be short, so read the marks from [pending].
     */
    public suspend fun markSelection(): List<RedactionMark> = viewer.callCancellable { token -> handle.markSelection(token) }

    /**
     * Marks a rectangle on a page.
     *
     * @param bounds the region, in page space (points from the top-left, y down).
     * @param page the page whose top-left origin defines [bounds].
     * @return the new [uniffi.epdf_plugin_redaction.RedactionMarkKind.AREA] mark.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `annotations:create`,
     *   [PdfException.Code.NOT_FOUND] for a page that isn't in the document,
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes, or the annotation plugin's
     *   error when the mark can't be created.
     */
    public suspend fun markArea(bounds: Rect, page: PageRef): RedactionMark =
        viewer.callCancellable { token -> handle.markArea(page, bounds, token) }

    /**
     * Marks the whole visible page.
     *
     * @param page the page to mark. Each call adds a new mark, so marking a page twice gives it
     *   two.
     * @return the new [uniffi.epdf_plugin_redaction.RedactionMarkKind.AREA] mark, covering the
     *   page's crop box. Content outside it isn't removed.
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `annotations:create`,
     *   [PdfException.Code.NOT_FOUND] for a page that isn't in the document,
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes, or the annotation plugin's
     *   error when the mark can't be created.
     */
    public suspend fun markPage(page: PageRef): RedactionMark = viewer.callCancellable { token -> handle.markPage(page, token) }

    /**
     * Marks every match of [query], on [pages] or on every page when `null`.
     * Throws `unsupported` without the search plugin.
     *
     * Cancelling the calling coroutine aborts the search or stops between two
     * marks, and the marks made so far stay pending. A cancel that arrives
     * after the call started but before the search finds a hit returns an
     * empty list rather than throwing, as on every other platform, and a call
     * whose marks all complete before the cancel lands returns those marks;
     * either way the caller's cancellation comes at its next suspension. A
     * caller already cancelled before the call gets its `CancellationException`.
     */
    public suspend fun markMatches(query: SearchQuery, pages: List<PageRef>? = null): List<RedactionMark> =
        viewer.callCancellable(keepResolved = true) { token -> handle.markMatches(query, pages, token) }

    /**
     * Removes marks without applying them.
     *
     * A ref that isn't a pending mark is skipped. A mark the session may not delete, or whose
     * delete fails, is reported in `failed` and the rest go on. If the caller is cancelled, the
     * marks removed by then stay removed.
     *
     * @param refs the marks' annotations.
     * @return what was removed, skipped and refused.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun unmark(refs: List<AnnotationRef>): RedactionUnmarkResult =
        viewer.callCancellable { token -> handle.unmark(refs, token) }

    /**
     * Removes every pending mark without applying it, as [unmark] removes them. If the caller is
     * cancelled, the marks removed by then stay removed.
     *
     * @return what was removed and refused.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun clearPending(): RedactionUnmarkResult = viewer.callCancellable { token -> handle.clearPending(token) }

    /**
     * Changes a mark's label. The mark keeps its other styling.
     *
     * @param ref the mark's annotation.
     * @param patch the text to set or clear and whether it repeats across the area.
     * @return the mark as it now is.
     * @throws PdfException with [PdfException.Code.NOT_FOUND] for a ref that isn't a redaction
     *   mark, [PdfException.Code.PERMISSION_DENIED] when [canUpdateLabel] is `false`,
     *   [PdfException.Code.INVALID_INPUT] for a patch that both sets and clears the text,
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes, or the annotation plugin's
     *   error when the update fails.
     */
    public suspend fun updateLabel(ref: AnnotationRef, patch: RedactionLabelPatch): RedactionMark =
        viewer.callCancellable { token -> handle.updateLabel(ref, patch, token) }

    /**
     * Applies these pending marks. Irreversible. A ref that isn't a pending mark is skipped.
     *
     * Needs `doc.pages.modify`, `doc.annotate.modify` and `doc.redact`; [canApply] tells beforehand.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the user lacks one of those or a
     *   signature forbids the change, [PdfException.Code.NOT_FOUND] when none of [refs] is a pending mark,
     *   [PdfException.Code.UNSUPPORTED] when the engine has no redaction service, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes.
     */
    public suspend fun apply(refs: List<AnnotationRef>): RedactionApplyResult =
        viewer.callCancellable { token -> handle.apply(refs, token) }

    /**
     * Applies every mark on these pages. Irreversible. Swift spells it
     * `apply(pages:)`; a second `apply` taking a `List` would clash with
     * [apply] on the JVM.
     *
     * Needs `doc.pages.modify`, `doc.annotate.modify` and `doc.redact`; [canApply] tells beforehand.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the user lacks one of those or a
     *   signature forbids the change, [PdfException.Code.INVALID_INPUT] for an empty [pages] or a page listed twice,
     *   [PdfException.Code.NOT_FOUND] for a page that isn't in the document,
     *   [PdfException.Code.UNSUPPORTED] when the engine has no redaction service, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes.
     */
    public suspend fun applyPages(pages: List<PageRef>): RedactionApplyResult =
        viewer.callCancellable { token -> handle.applyPages(pages, token) }

    /**
     * Applies every redaction in the document. Irreversible.
     *
     * Needs `doc.pages.modify`, `doc.annotate.modify` and `doc.redact`; [canApply] tells beforehand.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] when the user lacks one of those or a
     *   signature forbids the change, [PdfException.Code.NOT_READY] when the document has no pages,
     *   [PdfException.Code.UNSUPPORTED] when the engine has no redaction service, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes.
     */
    public suspend fun applyAll(): RedactionApplyResult = viewer.callCancellable { token -> handle.applyAll(token) }

    /**
     * Whether the session may create marks: it holds `annotations:create`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canMark(): Boolean = viewer.call { handle.canMark() }

    /**
     * Whether an apply can run: the engine has a redaction service, and the session holds
     * `doc.redact`, `doc.pages.modify` and `doc.annotate.modify`.
     * [apply], [applyPages] and [applyAll] refuse without these permissions.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canApply(): Boolean = viewer.call { handle.canApply() }

    /**
     * Whether an apply from this session is running at the engine. Applies run one at a time, in
     * call order. `false` as soon as the call is cancelled, although the engine still finishes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun isApplying(): Boolean = viewer.call { handle.isApplying() }

    /**
     * The last confirmed apply, from this session or another, or `null` before the first.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun lastResult(): RedactionApplyResult? = viewer.call { handle.lastResult() }

    /**
     * Applies and pending-mark changes. Completes when the document closes
     * (at once if it already has) or the viewer is destroyed. Each collection
     * is a new subscription.
     */
    public fun observeEvents(): Flow<RedactionEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : RedactionEventListener {
                override fun onEvent(event: RedactionEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The redaction capability for [document]. Throws `unsupported` when the
 * viewer was built without the redaction plugin, whatever the document's
 * state.
 */
public suspend fun PdfViewer.redaction(document: DocumentInfo): RedactionCapability =
    RedactionCapability(call { host.redaction(document.id) }, this)
