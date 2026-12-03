package com.embedpdf

// Entry points named after what a caller wants to do, over capabilities
// named after the engine part that does it. Each one holds only the
// capability it forwards to, which it hands back for everything else, and
// every member is a one-line forward with the capability member's own name,
// signature and errors. `TaskEntryPointTest` keeps the two sides in step.

/**
 * Moves through a document's pages: the current page, the page count, and
 * going to a page. Get one with [PdfViewer.pageNavigator], which needs what
 * [PdfViewer.stage] needs and throws what it throws. For everything else
 * (camera, scrolling, layout, coordinates, gestures) use [stage].
 */
public class PageNavigator internal constructor(
    /** The capability every member forwards to. */
    public val stage: StageCapability,
) {
    /**
     * The number of pages the stage lays out.
     *
     * @throws PdfException with [PdfException.Code.INVALID_STATE] if the page count exceeds
     *   `Int.MAX_VALUE`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun pageCount(): Int = stage.pageCount()
    /**
     * The stage cursor's zero-based display index. Going directly to the second page of a spread
     * can put the cursor on that page.
     *
     * @throws PdfException with [PdfException.Code.INVALID_STATE] if the page index exceeds
     *   `Int.MAX_VALUE`, or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the
     *   viewer is destroyed.
     */
    public suspend fun currentPageIndex(): Int = stage.currentPageIndex()
    /**
     * The page at [currentPageIndex], or `null` before the document has pages.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun currentPage(): PageRef? = stage.currentPage()
    /**
     * Whether there's a page after the pages reported by [StageCapability.currentPages].
     * This checks the whole layout item when it fits across the viewport or fit-all is active.
     * Otherwise it checks from the cursor page alone.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canGoNext(): Boolean = stage.canGoNext()
    /**
     * Whether there's a page before the pages reported by [StageCapability.currentPages].
     * This checks the whole layout item when it fits across the viewport or fit-all is active.
     * Otherwise it checks from the cursor page alone.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canGoPrevious(): Boolean = stage.canGoPrevious()

    /**
     * Goes to a zero-based display index. An index past the end lands on the last page.
     *
     * @throws PdfException with [PdfException.Code.INVALID_INPUT] for a negative page index, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun goToPageIndex(index: Int, options: StageGoToOptions? = null): Unit = stage.goToPageIndex(index, options)
    /**
     * Goes to a page by reference. A page outside the document leaves the view where it is.
     *
     * @param options overrides for this arrival. `null` uses the stage settings.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun goToPage(page: PageRef, options: StageGoToOptions? = null): Unit = stage.goToPage(page, options)
    /**
     * Goes to the first page, if the document has one.
     *
     * @param options overrides for this arrival. `null` uses the stage settings.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun goToFirstPage(options: StageGoToOptions? = null): Unit = stage.goToFirstPage(options)
    /**
     * Goes to the last page, if the document has one.
     *
     * @param options overrides for this arrival. `null` uses the stage settings.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun goToLastPage(options: StageGoToOptions? = null): Unit = stage.goToLastPage(options)
    /**
     * Moves to the page after the current layout item if it fits across the viewport or fit-all
     * is active. Otherwise, moves one page past the cursor. At the end the view stays put.
     *
     * @param options overrides for this arrival. `null` uses the stage settings.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun nextPage(options: StageGoToOptions? = null): Unit = stage.nextPage(options)
    /**
     * Goes to the preceding navigation unit. This steps back past the whole layout item when it
     * fits across the viewport or fit-all is active. Otherwise it steps back from the cursor
     * page alone. At the start the view stays put.
     *
     * @param options overrides for this arrival. `null` uses the stage settings.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun previousPage(options: StageGoToOptions? = null): Unit = stage.previousPage(options)
}

/**
 * Zooms a document's view in and out and fits its pages to the viewport.
 * Get one with [PdfViewer.pageZoom], which needs what [PdfViewer.stage] needs
 * and throws what it throws. For everything else (zoom by a factor, around a
 * point, the zoom tool's box, rotation) use [stage].
 */
public class PageZoom internal constructor(
    /** The capability every member forwards to. */
    public val stage: StageCapability,
) {
    /**
     * The current zoom factor. `1` is 100%.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun zoomLevel(): Double = stage.zoomLevel()
    /**
     * The active fit mode, or [StageZoomModeCustom] for a fixed level, a pinch, or a
     * page-width or page-height spec.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun zoomMode(): StageZoomMode = stage.zoomMode()
    /**
     * Whether the zoom is below the stage's `maxZoom`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canZoomIn(): Boolean = stage.canZoomIn()
    /**
     * Whether the zoom is above the stage's `minZoom`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canZoomOut(): Boolean = stage.canZoomOut()
    /**
     * Zooms in to the next round level around the `zoomAlign` point, within the stage's limits.
     *
     * @throws PdfException with [PdfException.Code.OPERATION_FAILED] if paged flow has no page, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun zoomIn(): Unit = stage.zoomIn()
    /**
     * Zooms out to the next round level around the `zoomAlign` point, within the stage's limits.
     *
     * @throws PdfException with [PdfException.Code.OPERATION_FAILED] if paged flow has no page, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun zoomOut(): Unit = stage.zoomOut()
    /**
     * Sets a zoom level or a fit mode.
     *
     * @param around the point to keep fixed for a [StageZoomTargetLevel], in viewport coordinates
     *   measured from the top left. With `null`, the level sets the zoom intent.
     *   [StageZoomTargetSpec] sets the zoom intent regardless of this point, even for a level spec.
     * @throws PdfException with [PdfException.Code.OPERATION_FAILED] for an anchored zoom level in
     *   paged flow when the document has no page, or [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun zoomTo(target: StageZoomTarget, around: Point? = null): Unit = stage.zoomTo(target, around)
    /**
     * Uses the fit-width mode, which keeps adapting to viewport size.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun fitWidth(): Unit = stage.fitWidth()
    /**
     * Uses the fit-page mode, which keeps the whole page in view as the viewport resizes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun fitPage(): Unit = stage.fitPage()
}

/**
 * Picks the tool pointer input goes to: lists the tools, reads the active
 * one, and switches. Get one with [PdfViewer.toolSwitcher], which needs what
 * [PdfViewer.interaction] needs and throws what it throws. For everything
 * else (registering tools and handlers, cursors, pointer samples, settings)
 * use [interaction].
 * @sample com.embedpdf.samples.switchToInk
 */
public class ToolSwitcher internal constructor(
    /** The capability every member forwards to. */
    public val interaction: InteractionCapability,
) {
    /**
     * Every tool registered with the interaction capability.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun tools(): List<InteractionTool> = interaction.tools()
    /**
     * The ID of the tool receiving pointer input.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun activeToolId(): ToolId = interaction.activeToolId()
    /**
     * The fallback tool's ID, `pointer` unless the settings specify another.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun defaultToolId(): ToolId = interaction.defaultToolId()
    /**
     * Whether a tool with this ID is registered.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun hasTool(id: ToolId): Boolean = interaction.hasTool(id)

    /**
     * Throws `not-found` for an id nobody registered.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] if the tool isn't registered, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun activateTool(id: ToolId): Unit = interaction.activateTool(id)
    /**
     * Makes the default tool active.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] if the default tool isn't registered,
     *   or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is
     *   destroyed.
     */
    public suspend fun activateDefaultTool(): Unit = interaction.activateDefaultTool()
    /**
     * Temporarily activates a tool and remembers the previously active one for [popTool].
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] if the tool isn't registered, or
     *   [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is destroyed.
     */
    public suspend fun pushTool(id: ToolId): Unit = interaction.pushTool(id)
    /**
     * Restores the active tool from before the last [pushTool]. With nothing pushed, the current
     * tool stays active.
     *
     * @throws PdfException with [PdfException.Code.NOT_FOUND] if the saved tool has been removed,
     *   or [PdfException.Code.INSTANCE_CLOSED] after the document closes or the viewer is
     *   destroyed.
     */
    public suspend fun popTool(): Unit = interaction.popTool()
}

/**
 * Page navigation for an open document, through its [StageCapability]. The returned navigator keeps
 * this viewer alive.
 *
 * @param document an open document from this viewer.
 * @throws PdfException with [PdfException.Code.UNSUPPORTED] without the stage plugin,
 *   [PdfException.Code.NOT_FOUND] if the viewer doesn't hold the document,
 *   [PdfException.Code.NOT_READY] if the document isn't ready, or
 *   [PdfException.Code.INSTANCE_CLOSED] if the viewer is destroyed.
 */
public suspend fun PdfViewer.pageNavigator(document: DocumentInfo): PageNavigator = PageNavigator(stage(document))

/**
 * Page zoom for an open document, through its [StageCapability]. The returned zoom entry point
 * keeps this viewer alive.
 *
 * @param document an open document from this viewer.
 * @throws PdfException with [PdfException.Code.UNSUPPORTED] without the stage plugin,
 *   [PdfException.Code.NOT_FOUND] if the viewer doesn't hold the document,
 *   [PdfException.Code.NOT_READY] if the document isn't ready, or
 *   [PdfException.Code.INSTANCE_CLOSED] if the viewer is destroyed.
 */
public suspend fun PdfViewer.pageZoom(document: DocumentInfo): PageZoom = PageZoom(stage(document))

/**
 * Tool switching for an open document, through its [InteractionCapability]. The returned switcher
 * keeps this viewer alive.
 *
 * @param document an open document from this viewer.
 * @throws PdfException with [PdfException.Code.UNSUPPORTED] without the interaction plugin,
 *   [PdfException.Code.NOT_FOUND] if the viewer doesn't hold the document,
 *   [PdfException.Code.NOT_READY] if the document isn't ready, or
 *   [PdfException.Code.INSTANCE_CLOSED] if the viewer is destroyed.
 */
public suspend fun PdfViewer.toolSwitcher(document: DocumentInfo): ToolSwitcher = ToolSwitcher(interaction(document))
