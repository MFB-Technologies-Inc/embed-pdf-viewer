package com.embedpdf

import uniffi.epdf_plugin_page_edit.PageEditHandle

/**
 * Where pages go. Choose a document boundary or a position relative to a page's [PageRef], which
 * keeps identifying the same page across reorders.
 */
public typealias PageEditPlacement = uniffi.epdf_plugin_page_edit.PageEditPlacement
/** Immediately after the named page. */
public typealias PageEditPlacementAfter = uniffi.epdf_plugin_page_edit.PageEditPlacement.After
/** Immediately before the named page. */
public typealias PageEditPlacementBefore = uniffi.epdf_plugin_page_edit.PageEditPlacement.Before
/** Before the first page of the document. */
public typealias PageEditPlacementStart = uniffi.epdf_plugin_page_edit.PageEditPlacement.Start
/** After the last page of the document. */
public typealias PageEditPlacementEnd = uniffi.epdf_plugin_page_edit.PageEditPlacement.End
/**
 * A rotation relative to each page's current rotation, by a quarter turn in either direction or a
 * half turn.
 */
public typealias PageEditTurn = uniffi.epdf_plugin_page_edit.PageEditTurn
/** The page's absolute PDF `/Rotate`, in clockwise quarter turns from 0° through 270°. */
public typealias PageEditRotation = uniffi.epdf_plugin_page_edit.PageEditRotation
/**
 * Defaults to one blank page at the end. `size` is in points and defaults to the adjacent page's
 * size, or 612 × 792 points (Letter) if there are no pages.
 */
public typealias PageEditBlankOptions = uniffi.epdf_plugin_page_edit.PageEditBlankOptions
/**
 * The source PDF's zero-based `pageIndexes`, in the order to insert them. A `null` list copies
 * every page. An empty list or repeated index fails with [PdfException.Code.INVALID_INPUT].
 * A `null` `placement` appends.
 */
public typealias PageEditBytesOptions = uniffi.epdf_plugin_page_edit.PageEditBytesOptions
/** Every page in display order once the edit has applied. */
public typealias PageEditLayout = uniffi.epdf_plugin_page_edit.PageEditLayout
/**
 * `inserted` holds the new pages in insertion order. `pages` holds the updated document in display
 * order.
 */
public typealias PageEditInsertion = uniffi.epdf_plugin_page_edit.PageEditInsertion

/**
 * Structural page edits, addressed by [PageRef]: rotate, move, delete, insert
 * and extract. Get one with [PdfViewer.pageEdit]; the viewer needs
 * `ViewerConfig(pageEdit = true)`. Page-list changes arrive on
 * [PdfViewer.observeDocumentEvents] as `PagesChanged`; this capability has no
 * flow of its own. Cancelling the calling coroutine skips an edit that hasn't
 * started. One that has started lands, and the cancelled caller sees its
 * cancellation rather than the layout, so it reads the pages again to learn
 * where they ended up. After its document closes, every call throws
 * `instance-closed`.
 * @sample com.embedpdf.samples.editPages
 */
public class PageEditCapability internal constructor(
    private val handle: PageEditHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Pages in selection order. Pages no longer in the document drop out.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun selectedPages(): List<PageRef> = viewer.call { handle.getSelected() }

    /**
     * Replaces the page selection. An empty list clears it, and pages outside this document are
     * ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun select(pages: List<PageRef>) {
        viewer.call { handle.select(pages) }
    }

    /**
     * Whether the session has `doc.download` to copy pages out. [extract] needs it here, and
     * cross-document [insert] needs it on the source. [duplicate] keeps copies in the same document
     * and only needs `doc.pages.assemble`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canExtract(): Boolean = viewer.call { handle.canExtract() }

    /** Whether this caller may edit pages (`doc.pages.assemble`). */
    public suspend fun canEdit(): Boolean = viewer.call { handle.canEdit() }

    /**
     * Turns each page from its own rotation.
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document, [PdfException.Code.INVALID_INPUT] if the list of pages is empty or repeats
     *   a page, [PdfException.Code.NOT_FOUND] if a named page is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun rotate(pages: List<PageRef>, turn: PageEditTurn): PageEditLayout =
        viewer.callCancellable { token -> handle.rotateBy(pages, turn, token) }

    /**
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document, [PdfException.Code.INVALID_INPUT] if the list of pages is empty or repeats
     *   a page, [PdfException.Code.NOT_FOUND] if a named page is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun setRotation(pages: List<PageRef>, rotation: PageEditRotation): PageEditLayout =
        viewer.callCancellable { token -> handle.setRotation(pages, rotation, token) }

    /**
     * Reorders pages as a contiguous block at [placement]. [PageEditPlacementEnd] puts the
     * block last. [PageEditPlacementBefore] and [PageEditPlacementAfter] take a neighbouring
     * page outside the block.
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document, [PdfException.Code.INVALID_INPUT] if the page list is empty, a page is
     *   repeated, or the placement anchor is among the moved pages, [PdfException.Code.NOT_FOUND]
     *   if a named page is absent, or [PdfException.Code.INSTANCE_CLOSED] after the document closes
     *   or the viewer is destroyed.
     */
    public suspend fun movePages(pages: List<PageRef>, placement: PageEditPlacement): PageEditLayout =
        viewer.callCancellable { token -> handle.movePages(pages, placement, token) }

    /**
     * The engine refuses deleting every page.
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document, [PdfException.Code.INVALID_INPUT] if the list is empty, a page is
     *   repeated, or the edit would delete every page, [PdfException.Code.NOT_FOUND] if a named
     *   page is absent, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun deletePages(pages: List<PageRef>): PageEditLayout =
        viewer.callCancellable { token -> handle.deletePages(pages, token) }

    /**
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document, [PdfException.Code.INVALID_INPUT] if the count is outside 1 through 100
     *   or the dimensions aren't positive and finite, [PdfException.Code.NOT_FOUND] if the
     *   placement page is absent, or [PdfException.Code.INSTANCE_CLOSED] after the document closes
     *   or the viewer is destroyed.
     */
    public suspend fun insertBlank(options: PageEditBlankOptions = PageEditBlankOptions()): PageEditInsertion =
        viewer.callCancellable { token -> handle.insertBlank(options, token) }

    /**
     * Pages of another PDF, given as its bytes.
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document or if a full-PDF insert requires a source password. The code is
     *   [PdfException.Code.INVALID_INPUT] for empty or malformed bytes in a full-PDF insert or
     *   for an empty list or duplicate indices in a subset insert. It is
     *   [PdfException.Code.NOT_FOUND] if the placement page or a source index is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun insert(bytes: ByteArray, options: PageEditBytesOptions = PageEditBytesOptions()): PageEditInsertion =
        viewer.callCancellable { token -> handle.insertFromBytes(bytes, options, token) }

    /**
     * [pages] of another open document, [source].
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document or `doc.download` on the source, [PdfException.Code.INVALID_INPUT] if the
     *   list of pages is empty or repeats a page, [PdfException.Code.NOT_FOUND] if the source
     *   document, a source page, or the placement page is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun insert(
        pages: List<PageRef>,
        source: DocumentInfo,
        placement: PageEditPlacement? = null,
    ): PageEditInsertion = viewer.callCancellable { token -> handle.insertFromDocument(source.id, pages, placement, token) }

    /**
     * Copies pages in the order given, once for each occurrence. By default, the copies go
     * immediately after the page named by the last reference in [pages].
     *
     * A change that started lands even when the caller is cancelled, and the caller then sees its
     * cancellation rather than the result (see the
     * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)).
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.pages.assemble`
     *   on this document, [PdfException.Code.INVALID_INPUT] if the list of pages is empty,
     *   [PdfException.Code.NOT_FOUND] if a named page is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun duplicate(pages: List<PageRef>, placement: PageEditPlacement? = null): PageEditInsertion =
        viewer.callCancellable { token -> handle.duplicate(pages, placement, token) }

    /**
     * A new PDF from a page subset.
     *
     * @throws PdfException with [PdfException.Code.PERMISSION_DENIED] without `doc.download`,
     *   [PdfException.Code.INVALID_INPUT] if the list of pages is empty or repeats a page,
     *   [PdfException.Code.NOT_FOUND] if a named page is absent, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     * @throws kotlin.coroutines.cancellation.CancellationException if the calling coroutine is
     *   cancelled.
     */
    public suspend fun extract(pages: List<PageRef>): ByteArray =
        viewer.callCancellable { token -> handle.extract(pages, token) }
}

/**
 * The page-edit capability for [document]. Throws `unsupported` when the
 * viewer was built without the page-edit plugin, whatever the document's state.
 */
public suspend fun PdfViewer.pageEdit(document: DocumentInfo): PageEditCapability =
    PageEditCapability(call { host.pageEdit(document.id) }, this)
