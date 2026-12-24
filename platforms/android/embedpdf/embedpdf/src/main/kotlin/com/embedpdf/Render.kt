package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_render.RenderEventListener
import uniffi.epdf_plugin_render.RenderHandle
import uniffi.epdf_plugin_render.RenderPixelFormat
import uniffi.epdf_plugin_render.RenderSnapshotImageHandle
import uniffi.epdf_plugin_render.RenderSnapshotListener
import uniffi.epdf_plugin_render.RenderViewDemandHandle
import uniffi.epdf_plugin_render.RenderedImage

/**
 * The render plugin's live settings, shared by every document: the
 * whole-page budget (`fullPage`), the tile plane (`tiles`), the stored
 * encoding preferences (`format`, `quality`), how long a page waits for its
 * first picture before it counts as slow (`slowAfterMs`, milliseconds),
 * `debug` logging, and the snapshot tool's settings (`snapshot`).
 *
 * `format`, `quality` and `slowAfterMs` are stored but change nothing here:
 * an Android raster is raw pixels, never encoded, and nothing reports a page
 * as slow.
 */
public typealias RenderSettings = uniffi.epdf_plugin_render.RenderSettings
/**
 * A partial [RenderSettings] for [RenderCapability.updateSettings].
 *
 * A `null` field leaves that setting as it is. `clearFormat` and
 * `clearQuality` set those back to the engine's default.
 */
public typealias RenderSettingsPatch = uniffi.epdf_plugin_render.RenderSettingsPatch
/**
 * An image encoding: `PNG`, `WEBP` or `BMP`. Stored in the settings, but
 * Android rasters are raw pixels and never encoded.
 */
public typealias RenderEncodingFormat = uniffi.epdf_plugin_render.RenderEncodingFormat
/**
 * The tile plane's strategy, as the settings hold it.
 *
 * `size` is a tile's edge in device pixels (default 512). `maxScale` is the
 * sharpest tiles get, in device pixels a point (default 128): zooming past
 * it stretches them. `prefetch` sets how far around the view tiles load,
 * and `settleMs` how long a zoom rests before tiles redraw (default 150
 * ms).
 *
 * `quantize` sets the tile scale levels. [RenderQuantizeExact] tiles at the
 * exact scale at rest. [RenderQuantizeLadder]'s `widths` are scale levels in
 * device pixels a point, not widths. Under a lattice the lattice's
 * advertised tile scales win; a lattice with no tiles block uses this
 * ladder, else the pyramid 1, 2, 4, 8, 16, 32.
 *
 * `bleedPx` is how many device pixels each tile overlaps its neighbors, to
 * hide seams: default 1, and 0 turns it off. It's applied as
 * `bleedPx / scale` points a side, clipped to the page.
 *
 * `engageRatio`: tiles engage when the desired device width divided by the
 * width the whole-page picture supplies exceeds it. `null` is 1.0 for exact
 * whole-page sizes, and 1.25 under a whole-page ladder or a lattice.
 */
public typealias RenderTilesSettings = uniffi.epdf_plugin_render.RenderTilesSettings
/**
 * A change to the tile plane: [RenderTilesPatchOff] turns it off, and
 * [RenderTilesPatchOn] merges the [RenderTilesOptions] fields you set.
 */
public typealias RenderTilesPatch = uniffi.epdf_plugin_render.RenderTilesPatch
/** Turns the tile plane off. */
public typealias RenderTilesPatchOff = uniffi.epdf_plugin_render.RenderTilesPatch.Off
/** Turns the tile plane on, merging the fields set in `options`, a [RenderTilesOptions]. */
public typealias RenderTilesPatchOn = uniffi.epdf_plugin_render.RenderTilesPatch.On
/**
 * The tile plane in the settings: [RenderTilesSettingOff], or
 * [RenderTilesSettingOn] with its [RenderTilesSettings].
 */
public typealias RenderTilesSetting = uniffi.epdf_plugin_render.RenderTilesSetting
/** The tile plane is off. */
public typealias RenderTilesSettingOff = uniffi.epdf_plugin_render.RenderTilesSetting.Off
/** The tile plane is on, with `options`, its [RenderTilesSettings]. */
public typealias RenderTilesSettingOn = uniffi.epdf_plugin_render.RenderTilesSetting.On
/**
 * The tile fields a [RenderTilesPatch] changes. A `null` field leaves that
 * setting as it is, and `clearEngageRatio` sets `engageRatio` back to the
 * default.
 */
public typealias RenderTilesOptions = uniffi.epdf_plugin_render.RenderTilesOptions
/**
 * How far ahead tiles load: `margin` around the view, as a share of the
 * view (default 0.5), and `velocityBias`, which loads further in the
 * direction of the scroll (default `true`).
 */
public typealias RenderPrefetchOptions = uniffi.epdf_plugin_render.RenderPrefetchOptions
/**
 * The snapshot tool's settings: `scale`, a snapshot's pixels per point (2
 * is 144 DPI), and the look of the box you drag (`boxLook`).
 */
public typealias RenderSnapshotSettings = uniffi.epdf_plugin_render.RenderSnapshotSettings
/**
 * A change to the snapshot tool's settings. A `null` field leaves it as it
 * is. A `boxLook` you pass replaces the box whole, so a color left `null`
 * in it goes back to the viewer's accent.
 */
public typealias RenderSnapshotPatch = uniffi.epdf_plugin_render.RenderSnapshotPatch
/**
 * The colors of the snapshot tool's box, as `#rrggbb`: `fill` inside and
 * `stroke` for its edge. A `null` color follows the viewer's accent, the
 * fill at 8%.
 */
public typealias RenderSnapshotBox = uniffi.epdf_plugin_render.RenderSnapshotBox

/**
 * Installs the render plugin: `ViewerConfig(render = RenderConfig())`.
 *
 * `fullPage` sets the whole-page budget for the renders a view drives, and
 * `debug` logs tile scheduling. [RenderCapability.renderPage] ignores the
 * budget and renders at exactly the size you ask for.
 */
public typealias RenderConfig = uniffi.epdf_plugin_render.RenderConfig
/**
 * The whole-page picture's budget: `maxWidth`, the widest it may be in
 * device pixels (`null` is 640), and `quantize`, how its sizes snap (`null`
 * is [RenderQuantizeExact]).
 */
public typealias RenderFullPageOptions = uniffi.epdf_plugin_render.RenderFullPageOptions
/**
 * How render sizes snap: [RenderQuantizeExact] renders the size asked for,
 * and [RenderQuantizeLadder] snaps to a few reusable widths. For tiles, the
 * ladder's values are scales in device pixels a point, not widths.
 */
public typealias RenderQuantize = uniffi.epdf_plugin_render.RenderQuantize
/** Renders the size asked for. */
public typealias RenderQuantizeExact = uniffi.epdf_plugin_render.RenderQuantize.Exact
/**
 * Snaps up to one of `widths`, in device pixels, so renders share sizes.
 * For tiles the values are scales in device pixels a point.
 */
public typealias RenderQuantizeLadder = uniffi.epdf_plugin_render.RenderQuantize.Ladder
/**
 * What [RenderCapability.renderPage] draws, and how big.
 *
 * `width` is the exact output width in device pixels, and the height keeps
 * the aspect. Without it, `scale` is device pixels a point (`null` is 1).
 * `rect` draws only that part of the page, in page space (PDF points from
 * the top-left, y down), cut at the page's edge. `rotation` turns the
 * picture clockwise from the page as stored. `includeAnnotations` and
 * `includeFormFields` are `true` for always, `false` for never, and follow
 * [RenderCapability]'s layer rule when `null`.
 */
public typealias RenderPageOptions = uniffi.epdf_plugin_render.RenderPageOptions
/**
 * A clockwise turn for a render: `NONE`, `CLOCKWISE90`, `CLOCKWISE180` or
 * `CLOCKWISE270`.
 */
public typealias RenderRotation = uniffi.epdf_plugin_render.RenderRotation
/**
 * What changed on a page: `CONTENT` (the page itself, so every picture of
 * it is stale), `ANNOTATIONS` (only pictures that draw annotations) or
 * `FIELDS` (only pictures that draw form fields).
 */
public typealias RenderInvalidateScope = uniffi.epdf_plugin_render.RenderInvalidateScope
/** A page a batch couldn't render, `page`, with its `error`. */
public typealias RenderBatchFailure = uniffi.epdf_plugin_render.RenderBatchFailure
/**
 * What [RenderCapability.observeEvents] delivers: one of the
 * `RenderEvent*` variants below.
 */
public typealias RenderEvent = uniffi.epdf_plugin_render.RenderEvent
/**
 * The `pages` whose pixels changed, from an edit or an
 * [RenderCapability.invalidate] call, and the `scope` of the change.
 */
public typealias RenderEventInvalidated = uniffi.epdf_plugin_render.RenderEvent.Invalidated
/**
 * A raster of `page` resolved, by its cache `key`. An abort or a close
 * sends neither this nor [RenderEventFailed].
 */
public typealias RenderEventCompleted = uniffi.epdf_plugin_render.RenderEvent.Completed
/** A raster of `page` failed, by its cache `key`, with its `error`. */
public typealias RenderEventFailed = uniffi.epdf_plugin_render.RenderEvent.Failed
/**
 * The deployment's render policy: [RenderPolicyContinuous] renders any
 * size, and [RenderPolicyLattice] snaps to the render points a server
 * shares.
 */
public typealias RenderPolicy = uniffi.epdf_plugin_render.RenderPolicy
/** Renders at any size. */
public typealias RenderPolicyContinuous = uniffi.epdf_plugin_render.RenderPolicy.Continuous
/** Renders only at the render points in `lattice`, a [RenderLatticePolicy]. */
public typealias RenderPolicyLattice = uniffi.epdf_plugin_render.RenderPolicy.Lattice
/**
 * The render points a lattice deployment serves: whole-page widths
 * (`fullPageWidths`), tile sizes and scales (`tileSizes`, `tileScales`),
 * annotation appearance scales (`appearanceScales`), and an optional pixel
 * cap (`maxRenderPixels`). Requests snap up to the nearest point and cap at
 * the largest. `background` is the background renders are drawn on, and
 * `enforced` whether the server refuses renders off these sizes; each is
 * `null` when the deployment doesn't say.
 */
public typealias RenderLatticePolicy = uniffi.epdf_plugin_render.RenderLatticePolicy
/**
 * The size a render conforms to: [RenderViewportScale],
 * [RenderViewportWidth] or [RenderViewportThumbnail].
 */
public typealias RenderViewport = uniffi.epdf_plugin_render.RenderViewport
/** A render at `scale`, device pixels a point (`null` is 1). */
public typealias RenderViewportScale = uniffi.epdf_plugin_render.RenderViewport.Scale
/** A render exactly `width` device pixels wide. */
public typealias RenderViewportWidth = uniffi.epdf_plugin_render.RenderViewport.Width
/** The page's thumbnail: the whole page, 512 pixels on its long side. */
public typealias RenderViewportThumbnail = uniffi.epdf_plugin_render.RenderViewport.Thumbnail
/** What a view needs to paint: `tiles`, whether the tile plane is on. */
public typealias RenderPaintSettings = uniffi.epdf_plugin_render.RenderPaintSettings
/**
 * What a view wants of a page.
 *
 * `desiredDeviceWidth` is the device pixels across the page's unrotated
 * width. `visibleRect` is the part on screen, in page points (`null` is the
 * whole page). `velocityX` and `velocityY` are the scroll velocity, which
 * steers prefetch.
 */
public typealias RenderPageViewDemand = uniffi.epdf_plugin_render.RenderPageViewDemand
/**
 * One tile a view keeps on screen.
 *
 * `key` is stable across plans: fetch its pixels with
 * [RenderViewDemand.tileImage]. `rect` places it, in page points from the
 * top-left, y down. `scale` is its device pixels a point, and `z` stacks it:
 * coarse under fine.
 */
public typealias RenderTileSource = uniffi.epdf_plugin_render.RenderTileSource
/**
 * A view's tile plan for a page.
 *
 * `engaged` says whether tiles are needed: the whole-page picture is too
 * coarse for the zoom. `paint` lists the tiles to show and `fetching` the
 * keys still loading. `stamp` changes whenever the plan does.
 */
public typealias RenderTilePlan = uniffi.epdf_plugin_render.RenderTilePlan

/**
 * A rendered page. [image] owns its pixels: it outlives the document and the
 * viewer.
 *
 * @property width The width in pixels.
 * @property height The height in pixels.
 * @property scale device pixels per PDF point across the rendered region's
 *   rotated width.
 * @property image The pixels, which this object owns.
 */
public class RenderedPage internal constructor(
    public val width: Int,
    public val height: Int,
    public val scale: Double,
    public val image: PageImage,
) {
    internal companion object {
        /** Takes the engine's pixels without copying them; the engine hands each image over once. */
        fun from(rendered: RenderedImage): RenderedPage {
            val image = PageImage.from(rendered)
            return RenderedPage(image.width, image.height, rendered.scale, image)
        }
    }
}

/**
 * One page of a batch.
 *
 * @property page The page this entry is for.
 * @property rendered The page's image, with its size and scale.
 */
public class RenderedPageResult internal constructor(public val page: PageRef, public val rendered: RenderedPage)

/**
 * A batch, best effort per page, each list in input order.
 *
 * @property applied The pages that rendered.
 * @property failed The pages that didn't, each with its error.
 */
public class RenderBatchResult internal constructor(
    public val applied: List<RenderedPageResult>,
    public val failed: List<RenderBatchFailure>,
)

/**
 * A capture's immediate metadata and separate image wait. Keep the viewer
 * alive until the image resolves; returned pixels outlive it.
 */
public class RenderSnapshot internal constructor(
    snapshot: uniffi.epdf_plugin_render.RenderSnapshot,
    private val viewer: PdfViewer,
) {
    /** The page the snapshot was taken on. */
    public val page: PageRef = snapshot.page
    /** The box taken, in page space: PDF points from the page's top-left, y down. */
    public val rect: Rect = snapshot.rect
    private val handle: RenderSnapshotImageHandle = snapshot.image

    /**
     * Cancelling the calling coroutine ends only its wait. Clearing the
     * snapshot or closing the document cancels a pending capture for every
     * reader.
     */
    public suspend fun image(): RenderedPage =
        RenderedPage.from(viewer.callCancellable { token -> handle.image(token) })
}

/**
 * A document's page rasters. Get one with [PdfViewer.render]; the viewer
 * needs `ViewerConfig(render = RenderConfig())`. It keeps the viewer alive.
 * Operations that need the document fail with `instance-closed` after it closes.
 * [observeEvents] and [observeSnapshotChanges] complete.
 *
 * A picture's layers, `includeAnnotations` and `includeFormFields`, default to
 * [ContentInclusion.WHEN_PERMITTED]: annotations when the session may read
 * them (`doc.annotate.read`), form fields when it may read them
 * (`doc.forms.read`) and annotations are not [ContentInclusion.NEVER]. That is
 * the engine's rule, `resolve_page_layers` in
 * `crates/plugins/render/src/model.rs`. A call that renders throws
 * `permission-denied` for [ContentInclusion.ALWAYS] on a layer the session may
 * not read; [renderEpoch], [sourceKey] and [RenderViewDemand.setDemand] leave
 * that layer out instead.
 */
public class RenderCapability internal constructor(
    private val handle: RenderHandle,
    internal val viewer: PdfViewer,
) {
    /**
     * Current settings shared by every document using this plugin
     * registration. Encoding preferences are stored; page images stay raw
     * pixels and this host provides no encoder.
     */
    public suspend fun settings(): RenderSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: RenderSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Whether the session may take a snapshot: it needs `doc.render` and
     * `doc.content.copy`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun canSnapshot(): Boolean = viewer.call { handle.canSnapshot() }

    /** Reads the existing capture without starting a render. */
    public suspend fun snapshot(): RenderSnapshot? = viewer.call { handle.snapshot() }?.let { RenderSnapshot(it, viewer) }

    /**
     * Lets the snapshot go. A capture still rendering is cancelled for every
     * reader, and [observeSnapshotChanges] delivers `null`.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun clearSnapshot() {
        viewer.call { handle.clearSnapshot() }
    }

    /** The capture tool's dragged or held box in page points. */
    public suspend fun snapshotBox(page: PageRef): Rect? = viewer.call { handle.snapshotBox(page) }

    /**
     * Captures, and clears as `null`. Completes when the document closes. Each
     * collection is a new subscription.
     */
    public fun observeSnapshotChanges(): Flow<RenderSnapshot?> = viewer.registry.stream { channel ->
        handle.subscribeSnapshots(
            object : RenderSnapshotListener {
                override fun onSnapshot(snapshot: uniffi.epdf_plugin_render.RenderSnapshot?) {
                    channel.trySend(snapshot?.let { RenderSnapshot(it, viewer) })
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }

    /** Whether page rasters would be served to this session (`doc.render`). */
    public suspend fun canRender(): Boolean = viewer.call { handle.canRender() }

    /**
     * Whether the pages' thumbnails would be served to this session
     * (`doc.render.thumbnail`, which `doc.render` includes). A session that
     * may not render pages may still have them.
     */
    public suspend fun canRenderThumbnail(): Boolean = viewer.call { handle.canRenderThumbnail() }

    /**
     * Renders one page at exactly the size asked for: `width` device pixels,
     * or `scale` device pixels a point (1 when neither is given). Throws
     * `invalid-input` for a size that is not a positive number and `not-found`
     * for a page not in this document. Cancelling the calling coroutine
     * cancels the render.
     * @sample com.embedpdf.samples.showFirstPage
     */
    public suspend fun renderPage(page: PageRef, options: RenderPageOptions = RenderPageOptions()): RenderedPage =
        measured("renderPage") {
            RenderedPage.from(viewer.callCancellable { token -> handle.renderPage(page, options, token) })
        }

    /**
     * The page's thumbnail: the whole page, 512 pixels on its long side,
     * sharing the raster cache. Needs only `doc.render.thumbnail`; throws
     * `permission-denied` without it, otherwise like [renderPage].
     */
    public suspend fun renderThumbnail(
        page: PageRef,
        includeAnnotations: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
        includeFormFields: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
    ): RenderedPage = RenderedPage.from(
        viewer.callCancellable { token ->
            handle.renderThumbnail(page, includeAnnotations.engineValue, includeFormFields.engineValue, token)
        },
    )

    /**
     * Renders several pages, [concurrency] at a time. The default, 4, is the
     * engine's (`DEFAULT_BATCH_CONCURRENCY` in
     * `crates/plugins/render/src/controller.rs`), and the engine runs 0 as 1.
     * A page that fails is in `failed`; cancelling the calling coroutine
     * cancels the whole batch. A [concurrency] below zero throws
     * `invalid-input`.
     */
    public suspend fun renderPages(
        pages: List<PageRef>,
        options: RenderPageOptions = RenderPageOptions(),
        concurrency: Int = 4,
    ): RenderBatchResult {
        val wire = concurrency.toWireUInt("concurrency")
        val batch = viewer.callCancellable { token -> handle.renderPages(pages, options, wire, token) }
        return RenderBatchResult(
            batch.applied.map { RenderedPageResult(it.page, RenderedPage.from(it.image)) },
            batch.failed,
        )
    }

    /** The version of the raster these options would produce. It goes up when the page's pixels change. */
    public suspend fun renderEpoch(
        page: PageRef,
        includeAnnotations: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
        includeFormFields: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
    ): Long = viewer.call {
        handle.renderEpoch(page, includeAnnotations.engineValue, includeFormFields.engineValue)
    }.toLongResult("render epoch")

    /** Declares that page pixels changed: every page when [pages] is `null`, `CONTENT` when [scope] is. */
    public suspend fun invalidate(pages: List<PageRef>? = null, scope: RenderInvalidateScope? = null) {
        viewer.call { handle.invalidate(pages, scope) }
    }

    /**
     * The deployment's render policy: render at any size, or only at the
     * sizes a server shares.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun renderPolicy(): RenderPolicy = viewer.call { handle.renderPolicy() }

    /**
     * Renders at the scale a view shows the page (a stage page transform's
     * `renderScale`), conformed through the policy's render points. With
     * [thumbnail], the page's thumbnail instead ([scale] is ignored), which
     * needs only `doc.render.thumbnail`. Leaving [thumbnail] out is `false`,
     * as in the engine (`RenderHandle::render_source` in
     * `crates/plugins/render/src/ffi.rs`).
     */
    public suspend fun renderSource(
        page: PageRef,
        scale: Double,
        includeAnnotations: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
        includeFormFields: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
        thumbnail: Boolean = false,
    ): RenderedPage = RenderedPage.from(
        viewer.callCancellable { token ->
            handle.renderSource(page, scale, includeAnnotations.engineValue, includeFormFields.engineValue, thumbnail, token)
        },
    )

    /**
     * The identity of the raster [renderSource] would produce, the thumbnail's
     * with [thumbnail]. Leaving [thumbnail] out is `false`, as in the engine
     * (`RenderHandle::source_key` in `crates/plugins/render/src/ffi.rs`).
     */
    public suspend fun sourceKey(
        page: PageRef,
        scale: Double,
        includeAnnotations: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
        includeFormFields: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
        thumbnail: Boolean = false,
    ): String = viewer.call {
        handle.sourceKey(page, scale, includeAnnotations.engineValue, includeFormFields.engineValue, thumbnail)
    }

    /**
     * The size a render at [scale] would actually use, after the policy's
     * render points and the whole-page budget.
     *
     * @param page The page whose width the scale converts against.
     * @param scale Device pixels a point.
     * @throws PdfException with [PdfException.Code.NOT_FOUND] for a page the
     *   document doesn't have, or [PdfException.Code.INSTANCE_CLOSED] after
     *   the document closes or the viewer is destroyed.
     */
    public suspend fun conformViewport(page: PageRef, scale: Double): RenderViewport =
        viewer.call { handle.conformViewport(page, scale) }

    /**
     * What a view needs to paint the pages, such as whether tiles are on.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun paintSettings(): RenderPaintSettings = viewer.call { handle.paintSettings() }

    /** A view's tile surface. Pair with [RenderViewDemand.dispose]. */
    public suspend fun viewDemand(viewId: String): RenderViewDemand =
        RenderViewDemand(viewer.call { handle.createViewDemand(viewId) }, viewer)

    /**
     * Invalidations, and rasters resolving or failing. Completes when the
     * document closes (at once if it already has) or the viewer is destroyed.
     * Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<RenderEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : RenderEventListener {
                override fun onEvent(event: RenderEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/** One view's tile plane over a document's pages. */
public class RenderViewDemand internal constructor(
    private val handle: RenderViewDemandHandle,
    private val viewer: PdfViewer,
) {
    /** What this view wants for a page right now. The layers follow [RenderCapability]'s rule. */
    public suspend fun setDemand(
        page: PageRef,
        demand: RenderPageViewDemand,
        includeAnnotations: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
        includeFormFields: ContentInclusion = ContentInclusion.WHEN_PERMITTED,
    ) {
        viewer.call { handle.setDemand(page, demand, includeAnnotations.engineValue, includeFormFields.engineValue) }
    }

    /**
     * The page's tile plan under this view's demand. It has no side effect.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun plan(page: PageRef): RenderTilePlan = viewer.call { handle.plan(page) }

    /** `null` for a key the current plan doesn't paint. */
    public suspend fun tileImage(page: PageRef, key: String): RenderedPage? =
        viewer.call { handle.tileImage(page, key) }?.let(RenderedPage::from)

    /**
     * Tells the plane a planned tile, by its [RenderTileSource] `key`, is on
     * screen.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun markPainted(page: PageRef, key: String) {
        viewer.call { handle.markPainted(page, key) }
    }

    /**
     * Tells the plane a tile, by its `key`, left the screen.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun markUnpainted(page: PageRef, key: String) {
        viewer.call { handle.markUnpainted(page, key) }
    }

    /**
     * Stops tiling the page for this view: cancels its tile fetches and
     * drops its bookkeeping. Rasters already rendered stay cached.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun release(page: PageRef) {
        viewer.call { handle.release(page) }
    }

    /**
     * Drops this view's reference to its surface. The last reference
     * releases every page of the view.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the
     *   document closes or the viewer is destroyed.
     */
    public suspend fun dispose() {
        viewer.call { handle.dispose() }
    }
}

/**
 * The render capability for [document]. Throws `unsupported` when the viewer
 * was built without the render plugin, whatever the document's state.
 */
public suspend fun PdfViewer.render(document: DocumentInfo): RenderCapability =
    RenderCapability(call { host.render(document.id) }, this)

/** The engine's one pixel format, checked so a format added later fails loudly rather than drawing wrong colors. */
internal fun RenderPixelFormat.checkRgba8() {
    when (this) {
        RenderPixelFormat.RGBA8 -> Unit
    }
}
