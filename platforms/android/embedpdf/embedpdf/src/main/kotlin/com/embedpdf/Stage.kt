package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_stage.StageEventListener
import uniffi.epdf_plugin_stage.StageHandle

/**
 * A destination in page space: the `page` it goes to and where on it, in
 * PDF points from the page's top-left, y down: one of the
 * `StagePageDestination*` variants below.
 *
 * A `null` coordinate or zoom keeps the view's current value, and a
 * [StagePageDestinationXyz] zoom of 0 does too.
 */
public typealias StagePageDestination = uniffi.epdf_plugin_stage.StagePageDestination
/** Puts `x`, `y` at the view's top-left at `zoom`. */
public typealias StagePageDestinationXyz = uniffi.epdf_plugin_stage.StagePageDestination.Xyz
/** Shows the whole page. */
public typealias StagePageDestinationFit = uniffi.epdf_plugin_stage.StagePageDestination.Fit
/** Shows the page's full width, with `y` at the top. */
public typealias StagePageDestinationFitH = uniffi.epdf_plugin_stage.StagePageDestination.FitH
/** Shows the page's full height, with `x` at the left. */
public typealias StagePageDestinationFitV = uniffi.epdf_plugin_stage.StagePageDestination.FitV
/** Fills the view with the box at `x`, `y`, `width` by `height`. */
public typealias StagePageDestinationFitR = uniffi.epdf_plugin_stage.StagePageDestination.FitR
/** The same as [StagePageDestinationFit]. */
public typealias StagePageDestinationFitB = uniffi.epdf_plugin_stage.StagePageDestination.FitB
/** The same as [StagePageDestinationFitH]. */
public typealias StagePageDestinationFitBh = uniffi.epdf_plugin_stage.StagePageDestination.FitBh
/** The same as [StagePageDestinationFitV]. */
public typealias StagePageDestinationFitBv = uniffi.epdf_plugin_stage.StagePageDestination.FitBv
/**
 * Where the view is: `x` and `y` are the world point at the viewport's
 * top-left corner, and `zoom` is viewport points per world unit, the zoom
 * level (1 is 100%).
 */
public typealias Camera = uniffi.epdf_ffi.Camera
/**
 * A fit mode: `AUTOMATIC` fits the page width but never zooms past 100%,
 * `FIT_PAGE` fits the whole page, `FIT_WIDTH` fills the width, and
 * `FIT_ALL` zooms out until every page shows, or in `PAGED` flow fits the page
 * or spread that shows. A fit mode keeps applying when the viewport resizes.
 */
public typealias ZoomMode = uniffi.epdf_ffi.ZoomMode
/**
 * The zoom the view keeps: a fixed [ZoomSpecLevel], a page width
 * ([ZoomSpecPageWidth]) or height ([ZoomSpecPageHeight]) in viewport points,
 * or a fit [ZoomSpecMode].
 */
public typealias ZoomSpec = uniffi.epdf_ffi.ZoomSpec
/** A fixed zoom `level`: 1 is 100%. */
public typealias ZoomSpecLevel = uniffi.epdf_ffi.ZoomSpec.Level
/**
 * Zooms so a page shows `pageWidth` viewport points wide, whatever the
 * viewport's size. A spread counts as one page.
 */
public typealias ZoomSpecPageWidth = uniffi.epdf_ffi.ZoomSpec.PageWidth
/**
 * Zooms so a page shows `pageHeight` viewport points tall, whatever the
 * viewport's size. A spread counts as one page.
 */
public typealias ZoomSpecPageHeight = uniffi.epdf_ffi.ZoomSpec.PageHeight
/** A fit `mode`, a [ZoomMode], which keeps applying when the viewport resizes. */
public typealias ZoomSpecMode = uniffi.epdf_ffi.ZoomSpec.Mode
/**
 * What the view is looking at: a page by `pageIndex`, and the fractions
 * `fx` across and `fy` down it. It survives re-layout and zoom, so it
 * restores correctly in a viewport of another size.
 */
public typealias ViewAnchor = uniffi.epdf_ffi.ViewAnchor
/**
 * Space reserved around each page for your own labels and buttons, in
 * viewport points, one thickness per side (`top`, `right`, `bottom`,
 * `left`).
 */
public typealias PageFrameInsets = uniffi.epdf_ffi.PageFrameInsets
/**
 * A named stop on one axis: `START`, `CENTER` or `END`. On x, `START` is
 * the reading edge, so it flips with [StageDirection] `RTL`; on y it's the
 * top.
 */
public typealias StageAlign = uniffi.epdf_ffi.StageAlign
/**
 * One axis of an alignment: a named [StageAlign] stop
 * ([StageAlignValueNamed]), or a fraction of the viewport for the subject's
 * center ([StageAlignValueFraction]).
 */
public typealias StageAlignValue = uniffi.epdf_ffi.StageAlignValue
/** A named stop, `align`. */
public typealias StageAlignValueNamed = uniffi.epdf_ffi.StageAlignValue.Named
/** A fraction of the viewport, `value`, for the subject's center. */
public typealias StageAlignValueFraction = uniffi.epdf_ffi.StageAlignValue.Fraction
/** Where content rests on each axis (`x`, `y`), by named stop: the `fitAlign` setting. */
public typealias StageAlignment = uniffi.epdf_ffi.StageAlignment
/**
 * Where something sits on each axis (`x`, `y`), by named stop or viewport
 * fraction: the `zoomAlign` and `anchorAlign` settings.
 */
public typealias StageAlignmentValue = uniffi.epdf_ffi.StageAlignmentValue
/**
 * The reading direction: `LTR`, or `RTL`, which flips the page order and
 * spreads.
 */
public typealias StageDirection = uniffi.epdf_ffi.StageDirection
/** Facing pages side by side, like a book: `NONE`, `ODD` or `EVEN`. */
public typealias StageSpreadMode = uniffi.epdf_ffi.StageSpreadMode
/**
 * How pages are sized against each other: `INTRINSIC` (each at its true
 * size) or `UNIFORM` (pages, or whole spreads, equally wide, and equally
 * tall in a `HORIZONTAL` layout). `UNIFORM` does nothing in `PAGED` flow.
 */
public typealias StageSizingMode = uniffi.epdf_ffi.StageSizingMode
/**
 * The view as a native scroll view would see it, in viewport points: the
 * offset (`scrollLeft`, `scrollTop`), the content size (`scrollWidth`,
 * `scrollHeight`), the visible size (`clientWidth`, `clientHeight`), and
 * whether each axis can scroll (`scrollableX`, `scrollableY`).
 */
public typealias StageScrollMetrics = uniffi.epdf_ffi.StageScrollMetrics
/**
 * Installs the stage plugin: `ViewerConfig(stage = StageConfig())`.
 *
 * `settings` overrides the defaults, and `responsive` replaces the
 * responsive rules: `null` keeps the stage's own rules and an empty list
 * turns them off. Glides and flings run on the engine's frame clock, so a
 * host that never paints frames sees every navigation jump.
 */
public typealias StageConfig = uniffi.epdf_plugin_stage.StageConfig
/**
 * How the pages scroll: `CONTINUOUS` (every page) or `PAGED` (one page or
 * spread at a time).
 */
public typealias StageFlow = uniffi.epdf_plugin_stage.StageFlow
/** How pages are arranged: `VERTICAL`, `HORIZONTAL` or `GRID`. */
public typealias StageLayout = uniffi.epdf_plugin_stage.StageLayout
/** Whether a move glides (`SMOOTH`) or jumps (`INSTANT`). */
public typealias StageScrollBehavior = uniffi.epdf_plugin_stage.StageScrollBehavior
/**
 * Grid columns: [StageGridColumnsSquare], [StageGridColumnsAuto], or a
 * fixed [StageGridColumnsCount].
 */
public typealias StageGridColumns = uniffi.epdf_plugin_stage.StageGridColumns
/** About the square root of the page count. */
public typealias StageGridColumnsSquare = uniffi.epdf_plugin_stage.StageGridColumns.Square
/** As many columns as fit across the view. */
public typealias StageGridColumnsAuto = uniffi.epdf_plugin_stage.StageGridColumns.Auto
/** A fixed `count` of columns. */
public typealias StageGridColumnsCount = uniffi.epdf_plugin_stage.StageGridColumns.Count
/**
 * Space between pages: [StageGapWorld] units, which grow with zoom, or
 * [StageGapPx], fixed viewport points.
 */
public typealias StageGap = uniffi.epdf_plugin_stage.StageGap
/** A gap of `units` world units, which grows with zoom. */
public typealias StageGapWorld = uniffi.epdf_plugin_stage.StageGap.World
/** A gap of `px` viewport points, the same at every zoom. */
public typealias StageGapPx = uniffi.epdf_plugin_stage.StageGap.Px
/**
 * One axis of where a page lands: an alignment
 * ([StageArrivalAlignValueAlign]), or [StageArrivalAlignValueKeep] to leave
 * this axis where it is.
 */
public typealias StageArrivalAlignValue = uniffi.epdf_plugin_stage.StageArrivalAlignValue
/** Leaves this axis where it is. */
public typealias StageArrivalAlignValueKeep = uniffi.epdf_plugin_stage.StageArrivalAlignValue.Keep
/** Lands the page at `value`, a [StageAlignValue], on this axis. */
public typealias StageArrivalAlignValueAlign = uniffi.epdf_plugin_stage.StageArrivalAlignValue.Align
/** Where a page lands on each axis (`x`, `y`) when you go to it: the `arrivalAlign` setting. */
public typealias StageArrivalAlignment = uniffi.epdf_plugin_stage.StageArrivalAlignment
/**
 * A per-call override of `arrivalAlign` for some axes. A `null` axis uses
 * the setting.
 */
public typealias StagePartialArrivalAlignment = uniffi.epdf_plugin_stage.StagePartialArrivalAlignment
/**
 * Every stage setting.
 *
 * `zoom` is the zoom intent, kept within `minZoom` and `maxZoom` (1 is
 * 100%). `padding` is viewport points around the pages, and `viewRotation`
 * degrees clockwise. `viewUnitsPerPoint` is viewport points per PDF point at
 * 100%. The four alignment settings decide where a page lands
 * (`arrivalAlign`), what stays put on a button zoom (`zoomAlign`) and on a
 * resize (`anchorAlign`), and where content rests when it all fits
 * (`fitAlign`).
 */
public typealias StageSettings = uniffi.epdf_plugin_stage.StageSettings
/**
 * Some stage settings, for [StageCapability.updateSettings], a
 * [StageConfig], or a responsive rule. A `null` field leaves that setting
 * alone; a value replaces it whole.
 */
public typealias StageSettingsPatch = uniffi.epdf_plugin_stage.StageSettingsPatch
/**
 * A stage setting's name, as [StageSettingsChangedEvent] lists the ones
 * that changed.
 */
public typealias StageSettingKey = uniffi.epdf_plugin_stage.StageSettingKey
/**
 * The colors of the zoom tool's box, as CSS colors: `fill` inside and
 * `stroke` for its outline. A `null` color follows the viewer's accent.
 */
public typealias StageZoomBoxLook = uniffi.epdf_plugin_stage.StageZoomBoxLook
/** The viewport's orientation in a [StageBoxQuery]: `PORTRAIT` or `LANDSCAPE`. */
public typealias StageOrientation = uniffi.epdf_plugin_stage.StageOrientation
/**
 * A query on the viewport's size, in viewport points. Bounds are
 * inclusive, every field is optional, and all the fields you set must
 * match.
 */
public typealias StageBoxQuery = uniffi.epdf_plugin_stage.StageBoxQuery
/**
 * When the viewport matches `when`, apply `settings` on top of the base
 * settings. Later rules win per setting. A rule without settings is a named
 * query for [StageCapability.matchesRule].
 */
public typealias StageResponsiveRule = uniffi.epdf_plugin_stage.StageResponsiveRule
/**
 * A page's sizes and scales as one view shows it.
 *
 * `rotation` is degrees clockwise. The view, content and device sizes are
 * the page on screen, in viewport points and device pixels. `renderScale`
 * is device pixels per PDF point, the scale to render the page at; `zoom` is
 * the zoom level.
 */
public typealias StagePageTransform = uniffi.epdf_plugin_stage.StagePageTransform
/**
 * A laid-out page: its `page` and `pageIndex`, its box in world space
 * (`x`, `y`, `width`, `height`), its `rotation`, its device-snapped origin
 * on screen in viewport points (`screenX`, `screenY`), its
 * [StagePageTransform], and the part on screen as `visibleRect`, in
 * unrotated page points.
 */
public typealias StageVisiblePage = uniffi.epdf_plugin_stage.StageVisiblePage
/**
 * What the view is looking at on a page (`anchor`), with the zoom intent
 * (`zoom`). Pass it back as [StageGoToOptions]'s `viewpoint` to return to
 * the same spot.
 */
public typealias StageViewpoint = uniffi.epdf_plugin_stage.StageViewpoint
/**
 * Every setting and the position, as one value you can store.
 *
 * `cursor` is the current page's index, and `null` restores page 0. Restore
 * it with [StageCapability.applyViewState], or from a
 * [StageInitialViewProvider] when the document opens.
 */
public typealias StageViewState = uniffi.epdf_plugin_stage.StageViewState
/**
 * Scroll offsets, `left` and `top`, in viewport points: absolute for
 * [StageCapability.scrollTo] and relative for [StageCapability.scrollBy]. A
 * `null` axis stays where it is.
 */
public typealias StageScrollToOptions = uniffi.epdf_plugin_stage.StageScrollToOptions
/**
 * How a page navigation moves: glide or jump (`behavior`), a
 * [StageViewpoint] to restore instead of a fresh placement (`viewpoint`),
 * and a per-call `arrivalAlign`.
 */
public typealias StageGoToOptions = uniffi.epdf_plugin_stage.StageGoToOptions
/**
 * A named place on one axis for a reveal: `KEEP` leaves the axis, and
 * `START`, `CENTER` and `END` place the spot there.
 */
public typealias StageRevealWord = uniffi.epdf_plugin_stage.StageRevealWord
/**
 * One axis of a reveal's placement: a [StageRevealWord]
 * ([StageRevealAnchorValueWord]), or a fraction of the viewport
 * ([StageRevealAnchorValueFraction]).
 */
public typealias StageRevealAnchorValue = uniffi.epdf_plugin_stage.StageRevealAnchorValue
/** A named place, `word`. */
public typealias StageRevealAnchorValueWord = uniffi.epdf_plugin_stage.StageRevealAnchorValue.Word
/** A fraction of the viewport, `value`. */
public typealias StageRevealAnchorValueFraction = uniffi.epdf_plugin_stage.StageRevealAnchorValue.Fraction
/**
 * Where a reveal places its spot on each axis (`x`, `y`). A `null` axis
 * uses the default.
 */
public typealias StageRevealAnchor = uniffi.epdf_plugin_stage.StageRevealAnchor
/**
 * The zoom a reveal lands at: [StageRevealZoomKeep], [StageRevealZoomFit],
 * [StageRevealZoomFitWidth], [StageRevealZoomFitHeight], or a fixed
 * [StageRevealZoomLevel].
 */
public typealias StageRevealZoom = uniffi.epdf_plugin_stage.StageRevealZoom
/** Keeps the current zoom. */
public typealias StageRevealZoomKeep = uniffi.epdf_plugin_stage.StageRevealZoom.Keep
/** Zooms so the target, the `rect` or the page, fits the view. */
public typealias StageRevealZoomFit = uniffi.epdf_plugin_stage.StageRevealZoom.Fit
/** Zooms so the target's width fits the view. */
public typealias StageRevealZoomFitWidth = uniffi.epdf_plugin_stage.StageRevealZoom.FitWidth
/** Zooms so the target's height fits the view. */
public typealias StageRevealZoomFitHeight = uniffi.epdf_plugin_stage.StageRevealZoom.FitHeight
/** Lands at a fixed zoom `level`: 1 is 100%. */
public typealias StageRevealZoomLevel = uniffi.epdf_plugin_stage.StageRevealZoom.Level
/**
 * What [StageCapability.reveal] brings into view.
 *
 * `rect` is a spot on the page, in page space (`null` is the whole page).
 * With none of `rect`, `zoom` and `anchor` set, the reveal is the smallest
 * move that brings the page into view. `behavior` glides or jumps.
 */
public typealias StageRevealOptions = uniffi.epdf_plugin_stage.StageRevealOptions
/**
 * The page under a viewport point: its `page`, the `point` on it in page
 * space, the view's `scale` there, the page's display `rotation` in
 * degrees, and the `zoom` level.
 */
public typealias StagePageHit = uniffi.epdf_plugin_stage.StagePageHit
/**
 * The zoom intent's mode: a fit [StageZoomModeMode], or
 * [StageZoomModeCustom] for a fixed level, page width or page height, as
 * after a pinch.
 */
public typealias StageZoomMode = uniffi.epdf_plugin_stage.StageZoomMode
/** A fit `mode`, a [ZoomMode]. */
public typealias StageZoomModeMode = uniffi.epdf_plugin_stage.StageZoomMode.Mode
/** A fixed level, page width or page height, as after a pinch. */
public typealias StageZoomModeCustom = uniffi.epdf_plugin_stage.StageZoomMode.Custom
/**
 * What [StageCapability.zoomTo] zooms to: a [StageZoomTargetLevel] or a
 * [StageZoomTargetSpec].
 */
public typealias StageZoomTarget = uniffi.epdf_plugin_stage.StageZoomTarget
/** A zoom `level`: 1 is 100%. */
public typealias StageZoomTargetLevel = uniffi.epdf_plugin_stage.StageZoomTarget.Level
/** A zoom `spec`, a [ZoomSpec], such as fit width. */
public typealias StageZoomTargetSpec = uniffi.epdf_plugin_stage.StageZoomTarget.Spec

/**
 * Supplies the view a document opens at. `initialView` is asked on the
 * viewer's kernel thread when the stage first places the document: answer
 * from state you already hold, without calling into the viewer.
 */
public typealias StageInitialViewProvider = uniffi.epdf_plugin_stage.StageInitialViewProvider
/**
 * What [StageCapability.observeEvents] delivers: one of the
 * `StageEvent*` variants below, each carrying its event record as `event`.
 */
public typealias StageEvent = uniffi.epdf_plugin_stage.StageEvent
/** Another page became the current one. Its `event` is a [StagePageChangedEvent]. */
public typealias StageEventPageChanged = uniffi.epdf_plugin_stage.StageEvent.PageChanged
/** The zoom level changed. Its `event` is a [StageZoomChangedEvent]. */
public typealias StageEventZoomChanged = uniffi.epdf_plugin_stage.StageEvent.ZoomChanged
/** The view moved. Its `event` is a [StageCameraChangedEvent]. */
public typealias StageEventCameraChanged = uniffi.epdf_plugin_stage.StageEvent.CameraChanged
/** A glide or a fling came to rest. Its `event` is a [StageMotionEndedEvent]. */
public typealias StageEventMotionEnded = uniffi.epdf_plugin_stage.StageEvent.MotionEnded
/** A setting changed. Its `event` is a [StageSettingsChangedEvent]. */
public typealias StageEventSettingsChanged = uniffi.epdf_plugin_stage.StageEvent.SettingsChanged
/** The viewport changed size. Its `event` is a [StageViewportChangedEvent]. */
public typealias StageEventViewportChanged = uniffi.epdf_plugin_stage.StageEvent.ViewportChanged
/**
 * Another page became the current one: the page nearest the middle of the
 * view, or the one last navigated to. In a spread it can be either page. `page` is `null` when the document has
 * no pages; `pageIndex` and `previousPageIndex` are the new and old
 * indexes.
 */
public typealias StagePageChangedEvent = uniffi.epdf_plugin_stage.StagePageChangedEvent
/**
 * The zoom level changed, from `previousLevel` to `level`, with the zoom
 * intent's `mode`.
 */
public typealias StageZoomChangedEvent = uniffi.epdf_plugin_stage.StageZoomChangedEvent
/** The view moved, to `camera`. It fires once per camera write, not once per frame. */
public typealias StageCameraChangedEvent = uniffi.epdf_plugin_stage.StageCameraChangedEvent
/**
 * A glide or a fling came to rest at `camera`, or [StageCapability.stopMotion]
 * ended it: the time for anything expensive. One that another call cuts off
 * sends nothing.
 */
public typealias StageMotionEndedEvent = uniffi.epdf_plugin_stage.StageMotionEndedEvent
/**
 * A setting changed, by you or by a responsive rule: the `settings` now,
 * and the keys that `changed`.
 */
public typealias StageSettingsChangedEvent = uniffi.epdf_plugin_stage.StageSettingsChangedEvent
/** The viewport changed `size`, in viewport points. */
public typealias StageViewportChangedEvent = uniffi.epdf_plugin_stage.StageViewportChangedEvent

/**
 * A document's viewport lens: camera, zoom, scroll, layout and navigation.
 * Get one with [PdfViewer.stage]; the viewer needs
 * `ViewerConfig(stage = StageConfig())`. It keeps the viewer alive. Suspending operations
 * that need the document fail with `instance-closed` after it closes. [observeEvents] completes.
 *
 * [setCamera], [panBy], [scrollBy] and [zoomAround] return at once and run in
 * order; their errors arrive on [PdfViewer.observeReportedErrors].
 */
public class StageCapability internal constructor(
    private val handle: StageHandle,
    internal val viewer: PdfViewer,
) {
    // ── read ──

    /**
     * The number of pages the stage lays out.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun pageCount(): Int = viewer.call { handle.pageCount() }.toIntResult("page count")

    /**
     * Where the view is now, as a destination that keeps the zoom, or `null`
     * before a page is on screen.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun currentDestination(): StagePageDestination? = viewer.call { handle.currentDestination() }

    /**
     * Goes where a destination says, as a link or a bookmark does. It can
     * change the zoom when the destination asks.
     *
     * @param destination Where to go: a page and, if it has one, a spot and a
     *   zoom on it.
     * @param behavior Glide or jump. `null` uses the `scrollBehavior` setting.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun goToDestination(destination: StagePageDestination, behavior: StageScrollBehavior? = null) {
        viewer.call { handle.goToDestination(destination, behavior) }
    }

    /**
     * Whether the zoom is below `maxZoom`, so [zoomIn] moves.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun canZoomIn(): Boolean = viewer.call { handle.canZoomIn() }

    /**
     * Whether the zoom is above `minZoom`, so [zoomOut] moves.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun canZoomOut(): Boolean = viewer.call { handle.canZoomOut() }

    /**
     * The camera: the world point at the viewport's top-left corner, and the
     * zoom.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun camera(): Camera = viewer.call { handle.camera() }

    /**
     * The viewport's size in viewport points, as last reported with
     * [setViewportSize].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun viewportSize(): Size = viewer.call { handle.viewportSize() }

    /**
     * The view as a native scroll view would see it, in viewport points.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun scrollMetrics(): StageScrollMetrics = viewer.call { handle.scrollMetrics() }

    /**
     * The pages on screen, each with where it sits and the part of it that
     * shows. In the vertical and horizontal continuous layouts the list also
     * holds up to two pages or spreads past each edge, ready to scroll in.
     * Nothing of those shows: their `visibleRect` has no width or no height.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun visiblePages(): List<StageVisiblePage> = viewer.call { handle.visiblePages() }

    /**
     * Whether [visiblePages] lists the page, so also `true` for one just past
     * the edge. For a page the user can see, check that its `visibleRect` has a
     * width and a height. `false` for a page the
     * document doesn't have.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun isPageVisible(page: PageRef): Boolean = viewer.call { handle.isPageVisible(page) }

    /**
     * The current page's zero-based index: the page nearest the middle of the
     * view, or the one last navigated to. In a spread it can be either page;
     * [currentItemPages] gives both.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun currentPageIndex(): Int = viewer.call { handle.currentPageIndex() }.toIntResult("current page index")

    /**
     * The current page, or `null` before the document has pages.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun currentPage(): PageRef? = viewer.call { handle.currentPage() }

    /**
     * The pages of the spread the current page is in, or the current page
     * alone, at any zoom.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun currentItemPages(): List<PageInfo> = viewer.call { handle.currentItemPages() }

    /**
     * Pages navigation steps past: the current item when it fits across the
     * viewport, otherwise the current page alone.
     */
    public suspend fun currentPages(): List<PageInfo> = viewer.call { handle.currentPages() }

    /** Starts the zoom tool's box at [point], in viewport points. */
    public suspend fun beginZoomDrag(point: Point) {
        viewer.call { handle.beginZoomDrag(point) }
    }

    /**
     * Moves the zoom tool's box to [point], in viewport points.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun moveZoomDrag(point: Point) {
        viewer.call { handle.moveZoomDrag(point) }
    }

    /**
     * Zooms into the box, or one step for a click (out with [zoomOut]).
     * Leaving [zoomOut] out is `false`, as in the engine
     * (`StageCapability::end_zoom_drag` in
     * `crates/plugins/stage/src/navigation/zoom_drag.rs`).
     */
    public suspend fun endZoomDrag(zoomOut: Boolean = false) {
        viewer.call { handle.endZoomDrag(zoomOut) }
    }

    /**
     * Drops the zoom tool's box without zooming.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun cancelZoomDrag() {
        viewer.call { handle.cancelZoomDrag() }
    }

    /**
     * The zoom tool's box in viewport points, or `null` before the drag passes
     * its threshold.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun zoomBox(): Rect? = viewer.call { handle.zoomBox() }

    /**
     * Where a page is laid out, on screen or not, or `null` before placement or
     * for a page the document doesn't have.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun pageFrame(page: PageRef): StageVisiblePage? = viewer.call { handle.pageFrame(page) }

    /** The page under a viewport point, or `null` over a gap. */
    public suspend fun pageAt(point: Point): StagePageHit? = viewer.call { handle.pageAt(point) }

    /**
     * Converts a viewport point to a point on the page, in page space. The
     * result isn't clamped to the page.
     *
     * Returns `null` when [visiblePages] doesn't list the page.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun viewportToPage(page: PageRef, point: Point): Point? = viewer.call { handle.viewportToPage(page, point) }

    /**
     * Converts a page-space point to world space, or `null` when the page isn't
     * laid out.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun pageToWorld(page: PageRef, point: Point): Point? = viewer.call { handle.pageToWorld(page, point) }

    /**
     * Converts a page-space box to its bounding box in viewport points, or
     * `null` when the page isn't laid out.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun pageRectToViewport(page: PageRef, rect: Rect): Rect? =
        viewer.call { handle.pageRectToViewport(page, rect) }

    /**
     * Converts a world point to viewport points through the camera.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun worldToViewport(point: Point): Point = viewer.call { handle.worldToViewport(point) }

    /**
     * Converts a viewport point to world space through the camera.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun viewportToWorld(point: Point): Point = viewer.call { handle.viewportToWorld(point) }

    /**
     * Converts a page-space point to viewport points, or `null` when the page
     * isn't laid out.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun pageToViewport(page: PageRef, point: Point): Point? = viewer.call { handle.pageToViewport(page, point) }

    /**
     * How the view is turned, in degrees clockwise: 0, 90, 180 or 270.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun viewRotation(): Double = viewer.call { handle.viewRotation() }

    /**
     * The zoom as a number: 1 is 100%.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun zoomLevel(): Double = viewer.call { handle.zoomLevel() }

    /**
     * The zoom intent's mode: a fit mode, or [StageZoomModeCustom] after a
     * pinch or an exact level.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun zoomMode(): StageZoomMode = viewer.call { handle.zoomMode() }

    /**
     * What the view is looking at on the current page, with the zoom, to pass
     * back through [StageGoToOptions]'s `viewpoint`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun viewpoint(): StageViewpoint = viewer.call { handle.viewpoint() }

    // ── motion ──

    /**
     * Starts momentum from a release velocity.
     *
     * @param velocityX Viewport points per second across.
     * @param velocityY Viewport points per second down.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun fling(velocityX: Double, velocityY: Double) {
        viewer.call { handle.fling(velocityX, velocityY) }
    }

    /**
     * Whether a glide or a fling is running.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun isMoving(): Boolean = viewer.call { handle.isMoving() }

    /**
     * Pans by a wheel delta in viewport pixels, signed like [panBy]. Pass [timeMs]
     * from a monotonic clock. Returns `false` when `scrollChaining` hands the
     * wheel to the surrounding view.
     */
    public suspend fun wheelBy(dx: Double, dy: Double, timeMs: Double): Boolean = viewer.call { handle.wheelBy(dx, dy, timeMs) }

    /**
     * Stops a running glide or fling where it is.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun stopMotion() {
        viewer.call { handle.stopMotion() }
    }

    /** Returns at once, from any thread. Dropped after the viewer shut down. */
    public fun setCamera(camera: Camera) {
        if (viewer.isReleased) return
        handle.setCamera(camera)
    }

    /** Returns at once, from any thread. Dropped after the viewer shut down. */
    public fun panBy(dx: Double, dy: Double) {
        if (viewer.isReleased) return
        handle.panBy(dx, dy)
    }

    /**
     * Scrolls to absolute offsets in the scroll range, in viewport points. It
     * jumps unless `options.behavior` is `SMOOTH`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun scrollTo(options: StageScrollToOptions) {
        viewer.call { handle.scrollTo(options) }
    }

    /** Returns at once, from any thread. Dropped after the viewer shut down. */
    public fun scrollBy(options: StageScrollToOptions) {
        if (viewer.isReleased) return
        handle.scrollBy(options)
    }

    /** Returns at once, from any thread. Dropped after the viewer shut down. */
    public fun zoomAround(point: Point, factor: Double) {
        if (viewer.isReleased) return
        handle.zoomAround(point, factor)
    }

    /**
     * Opens a direct-manipulation bracket. [elastic] turns on rubber-band
     * overscroll for it; leaving it out is `false`, as in the engine
     * (`StageCapability::begin_gesture` in
     * `crates/plugins/stage/src/camera/gestures.rs`).
     */
    public suspend fun beginGesture(elastic: Boolean = false) {
        viewer.call { handle.beginGesture(elastic) }
    }

    /**
     * Closes the bracket [beginGesture] opened. Without an open bracket it
     * does nothing.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun endGesture() {
        viewer.call { handle.endGesture() }
    }

    // ── navigation ──

    /**
     * Goes to a zero-based display index. An index past the end lands on the last page.
     * A negative index throws `invalid-input`.
     */
    public suspend fun goToPageIndex(index: Int, options: StageGoToOptions? = null) {
        val wire = index.toWireUInt("page index")
        viewer.call { handle.goToPageIndex(wire, options) }
    }

    /**
     * Goes to a page. The page lands where `arrivalAlign` says, or where
     * [options] says for this call.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun goToPage(page: PageRef, options: StageGoToOptions? = null) {
        viewer.call { handle.goToPage(page, options) }
    }

    /**
     * Goes to the first page.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun goToFirstPage(options: StageGoToOptions? = null) {
        viewer.call { handle.goToFirstPage(options) }
    }

    /**
     * Goes to the last page.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun goToLastPage(options: StageGoToOptions? = null) {
        viewer.call { handle.goToLastPage(options) }
    }

    /**
     * Whether there's a page after the pages you're on.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun canGoNext(): Boolean = viewer.call { handle.canGoNext() }

    /**
     * Whether there's a page before the pages you're on.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun canGoPrevious(): Boolean = viewer.call { handle.canGoPrevious() }

    /**
     * Goes past the pages you're on to the next one: the next page, or the
     * next spread while a spread fits across the view.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun nextPage(options: StageGoToOptions? = null) {
        viewer.call { handle.nextPage(options) }
    }

    /**
     * Goes back past the pages you're on: the previous page, or the previous
     * spread while a spread fits across the view.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun previousPage(options: StageGoToOptions? = null) {
        viewer.call { handle.previousPage(options) }
    }

    /**
     * Goes back to the first page, keeping the zoom intent.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun resetView() {
        viewer.call { handle.resetView() }
    }

    /**
     * Brings a page, or a spot on it, into view.
     *
     * Without `rect`, `zoom` or `anchor` in [options], it scrolls only as
     * far as it takes to show the whole page, and to the top left of a page
     * larger than the view. That leaves the current page alone, except in
     * paged flow, where it turns to the page. With any of them, it lands on
     * that spot and the current page follows.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun reveal(page: PageRef, options: StageRevealOptions? = null) {
        viewer.call { handle.reveal(page, options) }
    }

    /**
     * Reveals a page by zero-based display index. An index past the end reveals the last page.
     * A negative index throws `invalid-input`.
     */
    public suspend fun revealIndex(index: Int, options: StageRevealOptions? = null) {
        val wire = index.toWireUInt("page index")
        viewer.call { handle.revealIndex(wire, options) }
    }

    // ── settings ──

    /** This document's current settings. Each document has its own. */
    public suspend fun settings(): StageSettings = viewer.call { handle.settings() }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /** Merges the supplied fields. A `null` field leaves that setting as it is. */
    public suspend fun updateSettings(patch: StageSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /**
     * Replaces the responsive rules and applies them again.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun setResponsiveRules(rules: List<StageResponsiveRule>) {
        viewer.call { handle.setResponsiveRules(rules) }
    }

    /**
     * Whether the named responsive rule matches the viewport now.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun matchesRule(name: String): Boolean = viewer.call { handle.matchesRule(name) }

    /**
     * The names of the responsive rules that match now, in order.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun activeRules(): List<String> = viewer.call { handle.activeRules() }

    /**
     * Restores a saved [StageViewState]: its settings, with the responsive
     * rules applied on top, then its position.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun applyViewState(view: StageViewState) {
        viewer.call { handle.applyViewState(view) }
    }

    // ── zoom ──

    /**
     * Steps the double-tap zoom ladder around a viewport point: automatic, fit
     * width, then 2.5 times automatic, and around again.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun doubleTapZoom(point: Point) {
        viewer.call { handle.doubleTapZoom(point) }
    }

    /**
     * Zooms in to the next round level, around the `zoomAlign` point.
     *
     * @throws PdfException in paged flow when the document has no page, or
     *   with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun zoomIn() {
        viewer.call { handle.zoomIn() }
    }

    /**
     * Zooms out to the next round level, around the `zoomAlign` point.
     *
     * @throws PdfException in paged flow when the document has no page, or
     *   with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun zoomOut() {
        viewer.call { handle.zoomOut() }
    }

    /**
     * Zooms to a level or a zoom spec.
     *
     * @param target a [StageZoomTargetLevel] or a [StageZoomTargetSpec].
     * @param around the point to hold in place for a [StageZoomTargetLevel], in viewport
     *   points from the top left. With `null`, a [StageZoomTargetLevel] updates the zoom
     *   intent. A [StageZoomTargetSpec] always updates the intent and ignores [around].
     * @throws PdfException for a [StageZoomTargetLevel] with [around] set when the document
     *   has no page in paged flow, or with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun zoomTo(target: StageZoomTarget, around: Point? = null) {
        viewer.call { handle.zoomTo(target, around) }
    }

    /**
     * Multiplies the zoom: 1.25 is 25% closer.
     *
     * @param factor What to multiply the zoom by.
     * @param around A viewport point that stays put. `null` is the
     *   `zoomAlign` point.
     * @throws PdfException in paged flow when the document has no page, or
     *   with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun zoomBy(factor: Double, around: Point? = null) {
        viewer.call { handle.zoomBy(factor, around) }
    }

    /**
     * Switches to the fit-width mode, which keeps applying when the viewport
     * resizes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun fitWidth() {
        viewer.call { handle.fitWidth() }
    }

    /**
     * Switches to the fit-page mode, which keeps the whole page in view when
     * the viewport resizes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun fitPage() {
        viewer.call { handle.fitPage() }
    }

    /**
     * Switches to the fit-all mode, which keeps every page in view, or in `PAGED` flow the
     * page or spread that shows.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun fitAll() {
        viewer.call { handle.fitAll() }
    }

    /**
     * Switches to the automatic mode: fit the width, but never past 100%.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun fitAutomatic() {
        viewer.call { handle.fitAutomatic() }
    }

    /**
     * Turns how the pages are shown, without changing the file.
     *
     * @param degrees Clockwise: 0, 90, 180 or 270.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun setViewRotation(degrees: Double) {
        viewer.call { handle.setViewRotation(degrees) }
    }

    /**
     * Turns the view a quarter turn: clockwise for 90, counterclockwise for any
     * other value.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun rotateViewBy(delta: Double) {
        viewer.call { handle.rotateViewBy(delta) }
    }

    // ── lifecycle ──

    /**
     * Reports the viewport's size, in viewport points.
     *
     * The first size with both sides positive places the document, once it
     * has pages. After
     * that, a size with no area, or the same size, keeps the view, and a real
     * resize keeps the anchored spot and applies fit modes again.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun setViewportSize(size: Size) {
        viewer.call { handle.setViewportSize(size) }
    }

    /**
     * Reports the device pixels per viewport point, such as the screen's
     * density. A ratio that isn't positive, or doesn't change, is ignored.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun setDevicePixelRatio(ratio: Double) {
        viewer.call { handle.setDevicePixelRatio(ratio) }
    }

    /**
     * Applies the zoom intent to the current layout again, keeping the
     * anchored spot. Before the first placement it does nothing.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun refit() {
        viewer.call { handle.refit() }
    }

    /**
     * Every setting and the position, as one value you can store and pass to
     * [applyViewState].
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun viewState(): StageViewState = viewer.call { handle.viewState() }

    /**
     * This view's id: the stage plugin id it registered under. Pointer
     * samples carry it as `source`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun lensId(): String = viewer.call { handle.lensId() }

    /**
     * [provider] is asked on the viewer's kernel thread when the stage first
     * places this document. Higher [priority] wins.
     */
    public suspend fun provideInitialView(provider: StageInitialViewProvider, priority: Double = 0.0): Registration =
        Registration(viewer.call { handle.provideInitialView(priority, provider) })

    /**
     * Places the document now: asks the initial-view providers, highest
     * priority first, then lands any navigation asked for before placement.
     *
     * The first [setViewportSize] with a real size places the document for
     * you.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun placeInitial() {
        viewer.call { handle.placeInitial() }
    }

    /**
     * Lets a pan tool drag this lens: registers the stage's pan-scroll
     * handler with the document's pointer hub, scoped to [lensId].
     * [panFallback] lets any other tool pan over the gaps between pages;
     * leaving it out is `true`, as in the engine (`create_scroll_handler` in
     * `crates/plugins/stage/src/scroll_handler.rs`). Throws `unsupported`
     * without `ViewerConfig(interaction = true)`.
     */
    public suspend fun registerScrollHandler(panFallback: Boolean = true): Registration =
        Registration(viewer.call { handle.registerScrollHandler(panFallback) })

    /**
     * Page, zoom, camera, motion, settings and viewport events. Completes when
     * the document closes (at once if it already has) or the viewer is
     * destroyed. Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<StageEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : StageEventListener {
                override fun onEvent(event: StageEvent) {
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
 * The stage capability for [document]. Throws `unsupported` when the viewer
 * was built without the stage plugin, whatever the document's state.
 */
public suspend fun PdfViewer.stage(document: DocumentInfo): StageCapability =
    StageCapability(call { host.stage(document.id) }, this)
