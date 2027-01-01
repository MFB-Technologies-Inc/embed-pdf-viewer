import CoreGraphics
import EmbedPDF
import Foundation
import Observation

/// What a scrolling reader shows, and the gestures it forwards. The stage
/// lays out; this model only mirrors its visible pages and camera onto the
/// main actor and turns SwiftUI gesture values into stage calls.
///
/// Given an `InteractionCapability`, it also sends touches to the document's
/// pointer hub (``pointerDown(at:)`` and its siblings, ``tapped(at:)``), so
/// the active tool draws and a tap reaches whatever handles taps. Given a
/// `LinkCapability` too, a tap on a link activates it and the outcome
/// arrives on ``linkActivations``; the model loads the links of each page
/// as it comes into view, so the app calls no `ensureLoaded`. Without an
/// `InteractionCapability` the pointer calls do nothing.
@MainActor
@Observable
public final class StageReaderModel {
  /// The pages the stage shows now, each with its layout and its part on
  /// screen. Read again after each camera change, motion end, viewport,
  /// zoom or settings change while ``task()`` runs, and after each gesture
  /// end. Empty until the first read lands.
  public private(set) var visiblePages: [StageVisiblePage] = []
  /// Where the view is: the world point at the viewport's top-left corner,
  /// and the zoom. Taken from each camera event while ``task()`` runs and
  /// read again with ``visiblePages``. `nil` until the first one lands.
  public private(set) var camera: Camera?
  /// The current page as a zero-based display position, picked by
  /// ``currentPageRule``: by default the stage's current page, the page
  /// that fills most of the view.
  public private(set) var pageIndex = 0
  /// How ``pageIndex`` picks the current page. ``CurrentPageRule/stage`` by
  /// default, which keeps the stage's own current page. Changing it picks
  /// ``pageIndex`` again at once, from the pages on screen, without waiting
  /// for a scroll.
  ///
  /// The rule is the model's only: `StageCapability.currentPageIndex()` and
  /// the stage's navigation, such as `nextPage()`, keep the stage's rule, so
  /// under another rule ``pageIndex`` can differ from the stage's page.
  public var currentPageRule = CurrentPageRule.stage {
    didSet { if oldValue != currentPageRule { applyPageRule() } }
  }
  /// What ``doubleTapped(at:)`` does: step the stage's ladder
  /// (``DoubleTapZoom/stage``, the default), toggle between two zoom levels
  /// (``DoubleTapZoom/toggle(_:_:)``), or nothing (``DoubleTapZoom/off``).
  /// `StageReaderView` starts no zoom on a double tap while it is
  /// ``DoubleTapZoom/off``; turn it off while a drawing tool is active. A
  /// change takes effect from the next double tap and leaves a zoom already
  /// under way alone.
  public var doubleTapZoom = DoubleTapZoom.stage
  /// The stage's current page as it last reported it.
  @ObservationIgnored private var stagePageIndex = 0
  /// Counts the stage's page events, so a page read that one overtook is
  /// dropped.
  @ObservationIgnored private var stagePageEvents = 0
  /// The size last passed to ``sizeChanged(_:displayScale:)``, `nil` before
  /// the first.
  @ObservationIgnored private var viewportSize: CGSize?
  /// The latest failure of one of the model's calls, `nil` when the latest
  /// call of that kind succeeded. The kinds are: a read of the stage's
  /// pages and camera, ``sizeChanged(_:displayScale:)``, a drag call,
  /// ``wheelScrolled(dx:dy:timeMs:)``,
  /// ``doubleTapped(at:)``, the tool read, the link tap registration in
  /// ``task()``, a page's link load, and a pointer sample's page lookup. A
  /// failure of any kind replaces the error. Only a later success of the
  /// kind that set it clears it, so a good read of the pages does not hide a
  /// failed link load, and the next good link load does.
  ///
  /// The cost: a caller that polls this can miss a failure a later success
  /// cleared. Observe it to see each one.
  public private(set) var error: PDFError?
  /// The kinds of call whose failure lands in ``error``.
  enum Call { case read, resize, drag, wheel, doubleTap, toolRead, linkTapRegistration, linkLoad, pageLookup }
  /// The kind of call that set ``error``, `nil` while it is `nil`.
  @ObservationIgnored private var failedCall: Call?
  /// Whether the zoom is changing: a pinch is under way, or the zoom
  /// animation a pinch's end or a double tap starts hasn't settled. Pages
  /// render at banded scales while it is, and at the stage's own scale
  /// otherwise (``renderScale(_:contentWidth:contentHeight:zooming:)``). A pan
  /// or a fling moves the camera without changing the scale, so it leaves
  /// this false and renders nothing new.
  public private(set) var isZooming = false
  /// The hub's active tool, read when ``task()`` starts and followed from
  /// the hub's `toolChanged` events while it runs. `nil` before the first
  /// read, after a failed one, and always without an
  /// `InteractionCapability`.
  public private(set) var activeToolID: ToolID?
  /// Whether a drag belongs to the active tool rather than to the pan: true
  /// when the model has an `InteractionCapability` and ``activeToolID`` is
  /// not the hub's `defaultToolID()`. Follows the hub as ``activeToolID``
  /// does, so it is false until ``task()`` has read the tool. The default
  /// tool is read again with each tool change; a settings change that names
  /// another default shows at the next one.
  ///
  /// `StageReaderView` reads it when a drag starts: true sends the drag to
  /// ``pointerDown(at:)``, ``pointerMoved(to:)`` and ``pointerUp(at:)``
  /// instead of ``dragChanged(translation:)``. It replaces only the pan.
  /// ``isPanEnabled`` does not gate it, and a page overlay's own gestures
  /// still take a touch before the reader's drag sees it. A tap is
  /// different: the view sends it to ``tapped(at:)`` even when an overlay
  /// also handled it, unless the view's `overlayTakesTap` reports it.
  public private(set) var forwardsDrags = false
  /// Whether a drag pans the stage. Turn it off while a page overlay needs
  /// every touch. Turning it off mid-drag ends the open stage gesture without
  /// a fling, since SwiftUI cancels a disabled gesture without calling its
  /// end. It gates the pan only: while ``forwardsDrags`` is true a drag
  /// still goes to the active tool, and a tap still reaches ``tapped(at:)``
  /// with the pan off, unless the view's `overlayTakesTap` reports it.
  public var isPanEnabled = true {
    didSet {
      // Joins the drag chain before returning, so a drag call made after
      // this setter runs after the end.
      if oldValue, !isPanEnabled { dragCalls.enqueue { await self.applyDragEnd(.zero) } }
    }
  }
  /// Whether a pan begins only once the finger has moved more than 10
  /// points from where it landed, the system's default minimum distance
  /// for a drag. Until a drag's translation is longer than that, its
  /// changes open no stage gesture, and a drag that ends before then flings
  /// nothing. False by default, so a touch opens the gesture where it lands
  /// and stops a fling under it.
  ///
  /// Turn it on when something above the reader delays its drag until the
  /// touch moves or lifts, as a page overlay's long-press gesture does. A
  /// tap's drag then reports only at the lift, carrying whatever small
  /// translation the finger made, after the tap's own effect has started.
  /// The stage gesture it would open and close cancels that effect: a
  /// double tap's zoom, or the scroll to a link's destination.
  /// `PDFReaderView` turns it on while it shows its long-press text
  /// selection.
  ///
  /// The pan begins from the point where the drag crosses the 10 points,
  /// so the page does not jump when it starts.
  ///
  /// The cost: with it on, the first 10 points of a drag do not scroll,
  /// and a still touch or a tap does not stop a fling. The finger must
  /// move more than 10 points.
  @ObservationIgnored public var panBeginsOnMovement = false
  /// How far, in points, a drag moves before it pans while
  /// ``panBeginsOnMovement`` is on.
  static let panMovementThreshold: CGFloat = 10
  /// Per-page render revisions. The counter observes by itself, whether or
  /// not ``task()`` runs.
  public let revisions: RenderRevisions
  /// The render revision each page's image shows, as the view records it.
  // Performance: one observed dictionary holds every page's presented
  // revision, so one page's new render evaluates again every view that read
  // any page's. It bites with many pages on screen while one re-renders; an
  // observable box per page confines it to that page's views.
  private var presented: [PageRef: UInt64] = [:]
  /// The stage the model drives. Use it for calls the model doesn't wrap,
  /// such as going to a page.
  @ObservationIgnored public let stage: StageCapability
  /// The capability that renders the pages, which a page view uses to draw
  /// each one in ``visiblePages``.
  @ObservationIgnored public let render: RenderCapability
  @ObservationIgnored private var lastTranslation = CGSize.zero
  @ObservationIgnored private var lastMagnification: CGFloat = 1
  @ObservationIgnored private(set) var gestureOpen = false
  /// Where a zoom stands. A pinch's end or a double tap may start a zoom
  /// animation; `settling` holds until a refresh finds the stage still. An
  /// open pinch outranks that animation: a double tap during a pinch leaves
  /// `pinching`, and the pinch's end starts the settling.
  private enum ZoomPhase { case idle, pinching, settling }
  @ObservationIgnored private var zoomPhase = ZoomPhase.idle
  /// Bumped when a zoom start begins and when its stage call returns. A
  /// refresh judges `settling` only if no start was in flight when it
  /// began and this is unchanged when its read lands. Each stage call hops
  /// off the main actor before it reaches the stage, so a refresh that began
  /// near a double tap can read `isMoving()` before `doubleTapZoom` runs and
  /// find the stage still.
  @ObservationIgnored private var zoomEpoch = 0
  /// Zoom starts whose stage call has not returned.
  @ObservationIgnored private var zoomStartsInFlight = 0
  /// Runs in a double tap after the start is marked and before the stage
  /// call. Tests hold it so a refresh can land first.
  @ObservationIgnored var zoomStartReached: (@MainActor () async -> Void)?
  /// Runs in a ``DoubleTapZoom/toggle(_:_:)`` double tap after its zoom
  /// read returns and before its zoom write. Tests hold it so another tap
  /// can arrive in between.
  @_spi(Testing) @ObservationIgnored public var toggleZoomRead: (@MainActor () async -> Void)?
  /// Runs in a ``DoubleTapZoom/toggle(_:_:)`` double tap once its zoom
  /// read and write have joined the queue behind every earlier tap's.
  /// Tests wait on it instead of sleeping.
  @_spi(Testing) @ObservationIgnored public var toggleQueued: (@MainActor () -> Void)?
  /// Runs in a refresh after its `isMoving()` read returns and before the
  /// read is applied. Tests hold it so a double tap can run first.
  @ObservationIgnored var zoomReadReturned: (@MainActor () async -> Void)?
  /// Waits out the delay before a settling zoom's motion is checked again
  /// without an event. Tests replace it to run the check when they choose.
  @_spi(Testing) @ObservationIgnored
  public var settleCheckSleep: @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) }
  /// Whether a check of a settling zoom's motion waits out its delay.
  @ObservationIgnored private var settleCheckPending = false
  /// How long a settling zoom that a refresh found moving waits before its
  /// motion is checked again without an event.
  static let settleCheckDelay = Duration.milliseconds(250)
  /// The drag calls, each run after every earlier one. SwiftUI hands a
  /// gesture's change and end to separate tasks, and each call leaves the
  /// main actor while it reaches the stage, so without this an end could
  /// reach the stage before the begin it closes.
  @ObservationIgnored private let dragCalls = SerialCalls()
  /// The ``DoubleTapZoom/toggle(_:_:)`` taps' zoom read and write, each
  /// pair run after every earlier one. Each call leaves the main actor, so
  /// without this two quick taps could both read the zoom before either
  /// writes, and both go to the same level.
  @ObservationIgnored private let toggleCalls = SerialCalls()
  @ObservationIgnored private let interaction: InteractionCapability?
  @ObservationIgnored private let link: LinkCapability?
  /// Sends the pointer calls to the hub. `nil` without an
  /// `InteractionCapability`.
  @ObservationIgnored private let pointer: StagePointerForwarder?
  @ObservationIgnored private let linkFeed = LinkActivationFeed()
  /// The link loads, one set of newly visible pages after another, off the
  /// stage event loop so a slow load never holds back the pages.
  @ObservationIgnored private let linkLoads = SerialCalls()
  /// The pages whose links have loaded or are loading. A page whose load
  /// failed leaves it, and loads again the next time it comes into view.
  @ObservationIgnored private var linkPages: Set<PageRef> = []
  /// Runs as each pointer sample is handed to the hub. Tests record them.
  @ObservationIgnored package var pointerSampleDispatched: (@MainActor (PointerSample) -> Void)? {
    didSet { pointer?.dispatched = pointerSampleDispatched }
  }

  /// The most pixels one page renders at: 4096 by 4096, 64 MB of RGBA.
  public nonisolated static let maxPagePixels: Double = 4096 * 4096

  /// The most pixels one page renders at while none of it is on screen: 2560
  /// by 2560, 25 MB of RGBA per page. The stage lays out two items past
  /// each end of the viewport ahead of a scroll, and `StageReaderView`
  /// renders their pages within this budget rather than ``maxPagePixels``.
  ///
  /// In a single-page layout, at a deep zoom each of those four pages would
  /// otherwise hold a capped 64 MB raster, 256 MB for pages nobody sees;
  /// within this budget they hold at most 100 MB once their renders land,
  /// twice that for the eight pages of four two-page spreads. A page that
  /// leaves the
  /// view keeps its larger image until the smaller one replaces it, and
  /// keeps it if that render fails. At the default zoom it caps nothing: a
  /// page at the fit width renders as it will show once it scrolls into
  /// view. A
  /// 612 by 792 point letter page at the 1179 pixel fit width of a 1179 by
  /// 2556 phone screen is 1179 by 1526 pixels, 1.8 million against this
  /// budget's 6.5 million. On a 2064 by 2752 tablet screen in portrait, the
  /// largest current one, a letter page at the fit width is 2064 by 2671
  /// pixels, 5.5 million, and an A4 page 2064 by 2921, 6.0 million: both
  /// still fit. A letter page at the fit width of that tablet in
  /// landscape, 2752 by 3561 pixels, 9.8 million, does not: it renders
  /// softer until it comes into view, then renders again with the softer
  /// image shown meanwhile.
  package nonisolated static let maxOffScreenPagePixels: Double = 2560 * 2560

  /// The scale to render a page at: the stage's `renderScale`, capped so the
  /// whole page stays within `maxPagePixels`. Past the cap the whole-page
  /// image would be soft, so `StageReaderView` lays detail tiles over the
  /// visible part of the page (``drawsDetailTiles``) rather than rendering
  /// hundreds of megabytes a page. Sizes in page points, not the view
  /// points of `StagePageTransform.contentWidth`.
  ///
  /// While zooming the scale is first rounded up to a width band
  /// (`PageRenderResolution.bandedScale(_:pageWidth:)`), so a pinch
  /// restarts a page's render only when it crosses a band. Otherwise it is
  /// the stage's scale itself, so the page that stays on screen is drawn at
  /// the size it is shown, not resampled from a wider band.
  public nonisolated static func renderScale(
    _ scale: Double, contentWidth: Double, contentHeight: Double, zooming: Bool = false
  ) -> Double {
    renderScale(
      scale, contentWidth: contentWidth, contentHeight: contentHeight, zooming: zooming, maxPixels: maxPagePixels)
  }

  /// ``renderScale(_:contentWidth:contentHeight:zooming:)`` capped to
  /// `maxPixels` in place of ``maxPagePixels``.
  package nonisolated static func renderScale(
    _ scale: Double, contentWidth: Double, contentHeight: Double, zooming: Bool, maxPixels: Double
  ) -> Double {
    let wanted = zooming ? PageRenderResolution.bandedScale(scale, pageWidth: contentWidth) : scale
    guard contentWidth * contentHeight > 0 else { return wanted }
    return min(wanted, cappedScale(width: contentWidth, height: contentHeight, maxPixels: maxPixels))
  }

  /// The largest scale at which a page of `width` by `height` points renders
  /// within `maxPixels`, ``maxPagePixels`` by default. The engine rounds the raster's width to whole
  /// pixels and derives its height from that width and the page's shape,
  /// rounded too, so the exact scale can land over the cap: 612 by 792
  /// points at it is 3601 by 4660 pixels, 3444 too many. This picks the
  /// widest whole-pixel width whose derived height still fits, and the
  /// scale that lands on that width's middle, so a small difference between
  /// these points and the engine's own still rounds to it.
  ///
  /// The reader works these points out of the stage's layout box, so they
  /// can be a float step off the page's own: 860 points at a content scale
  /// of 96/72 come back 859.9999999999999. A derived height that lands on a
  /// half pixel, 5267.5 for a 520 by 860 point page 3185 pixels wide, then
  /// rounds down here and up in the engine. So a height within a billionth
  /// of rounding up counts as rounded up.
  nonisolated static func cappedScale(width: Double, height: Double, maxPixels: Double = maxPagePixels) -> Double {
    let exact = (maxPixels / (width * height)).squareRoot()
    var columns = max((width * exact).rounded(.down), 1)
    func rows(_ columns: Double) -> Double {
      let derived = columns * height / width
      return max((derived * (1 + 1e-9)).rounded(), 1)
    }
    while columns > 1, columns * rows(columns) > maxPixels {
      columns -= 1
    }
    return min(exact, columns / width)
  }

  /// Whether `StageReaderView` lays detail tiles over a page the stage wants
  /// sharper than ``maxPagePixels`` lets its whole-page image render. True
  /// by default. Turn it off to keep only the whole-page image, soft past
  /// the cap; turning it off drops the tiles shown and their memory.
  ///
  /// The tiles also need the render plugin's tile plane: while its
  /// `RenderSettings.tiles` is `.off` the reader draws none. It follows that
  /// setting while ``task()`` runs, so an app that turns tiles on gets them,
  /// and one that turns them off drops the tiles shown, as turning this off
  /// does.
  ///
  /// The engine sends tiles only for a page it judges its own whole-page
  /// picture too soft for, and it judges against the render plugin's
  /// whole-page budget, not against this reader's cap. Tiles come when the
  /// page's wanted width in device pixels is more than
  /// `RenderConfig.fullPage.maxWidth` times the tile plane's `engageRatio`
  /// (1.0 by default for exact sizes), or, under a `.ladder` budget, more
  /// than its top rung times `engageRatio` (1.25 by default). The default
  /// budget of 640 pixels is under the cap, so it changes nothing. A budget
  /// raised past the cap's width, the square root of ``maxPagePixels``
  /// times the page's width over its height, about 3600 pixels for a 612 by
  /// 792 point page, leaves a band of zoom without tiles: from the cap's
  /// width up to that threshold the page shows only its capped whole-page
  /// image. With `maxWidth` at 8192, a 612 by 792 point page gets no tiles
  /// from 3600 to 8192 pixels wide, so it shows up to 2.3 times softer than
  /// the screen.
  ///
  /// The tiles render once a zoom settles, at the stage's own scale, over
  /// the page's visible rect only, with the capped whole-page image
  /// underneath. They live in the page's frame, so the page's overlays stay
  /// on them through a pinch, which scales the tiles already shown and
  /// starts no new render.
  ///
  /// The memory: the Swift side holds its own copy of each tile the
  /// engine's tile plan paints over a page's visible rect, and the visible
  /// rects of all pages together are at most the viewport. At rest, once
  /// the current level's tiles are on screen, that is about the viewport's
  /// device pixels at 4 bytes each, plus the tiles each tiled page's
  /// visible edges cut (512 by 512 pixels, 1 MB each): about 12 MB plus
  /// edges for a 1179 by 2556 pixel screen. That holds for the default
  /// exact-scale tiles; a ladder of tile scales renders at the rung at or
  /// above the stage's scale (its highest rung when the scale is past it),
  /// which multiplies it by the square of their ratio, nearly 4 for a
  /// scale of 8.1 on a ladder of 8 and 16.
  ///
  /// After a zoom changes the tile level, the plan also paints the tiles of
  /// earlier levels that still overlap the visible rect, until the new
  /// level's tiles cover them on screen. A zoom out brings an earlier
  /// level's prefetched tiles into view as well, and levels that change
  /// again before their tiles land stack up, so the Swift side has no fixed
  /// bound while that lasts. Neither does the engine. Its raster store
  /// keeps 128 MiB of rasters, shared with the document's other renders
  /// (`DEFAULT_MAX_COST` in `crates/plugins/render/src/raster_store.rs`),
  /// but that is a cache budget, not a cap: a plan already made keeps its
  /// tiles' pixels alive after the store evicts them. The Swift copies come
  /// on top of the engine's, and a tile model copies a plan's new tiles
  /// before it lets go of the ones they replace, so for a moment it holds
  /// both. A new plan paints only tiles the store still holds, so the store
  /// budget limits what one plan brings in, not what is resident. The tile
  /// models render no whole-page base of their own.
  ///
  /// The tiles include annotations when the session may read them, as the
  /// whole-page image does, so a session that may not gets tiles without
  /// them.
  ///
  /// While ``task()`` runs the reader follows the render plugin's settings:
  /// turning tiles on or off, and a change to the whole-page budget or the
  /// tile options, takes effect without a camera move. After a change to
  /// the budget or the tile options, a page that had tiles shows its
  /// whole-page image alone until the new plan's tiles land.
  ///
  /// After an edit the tiles and the whole-page image render apart, and the
  /// annotation overlay holds a committed drawing until the image shows it.
  /// So a page shows its tiles only while they were made for the revision
  /// its image shows (``presentedRevision(for:)``): a tiled page is soft
  /// from the edit until both have rendered again, rather than drawing the
  /// edit twice or showing tiles from before it.
  public var drawsDetailTiles = true {
    didSet { if oldValue != drawsDetailTiles { updateDetailTiles() } }
  }

  /// The detail tiles of each visible page that has them, from
  /// ``detailTiles(for:zooming:held:)``. Empty while ``drawsDetailTiles``
  /// is off and while no tile surface is open, which ``task()`` opens.
  package private(set) var detailTiles: [PageRef: StageDetailTiles] = [:]
  /// The tile model of each page in ``detailTiles``. Observed, so a view
  /// that read a page's model reads it again when the surface under it
  /// changes, though the page's tiles stay the same.
  private var tiledPages: [PageRef: TiledPageModel] = [:]
  /// The tile surfaces the running ``task()`` calls have opened, oldest
  /// first, each with the run that owns it. A view that disappears and
  /// comes back starts a new run before the old one has finished, so two
  /// can be open for a moment. Each run disposes only its own.
  @ObservationIgnored private var tileSurfaces: [(run: Int, id: String, demand: RenderViewDemand)] = []
  /// View ids of tile surfaces the model has disposed of, for the next ones
  /// it opens.
  @ObservationIgnored private var retiredSurfaceIDs: [String] = []
  /// The number of ``task()`` runs started, which names each run's surface.
  @ObservationIgnored private var tileRuns = 0
  /// The ``task()`` runs that have started and not returned.
  @ObservationIgnored private var activeRuns = 0
  /// The release of each page whose tile model the model dropped, with a
  /// number that names it, until it finishes. The page's next model waits
  /// for it before its first demand.
  @ObservationIgnored private var tileReleases: [PageRef: (id: Int, task: Task<Void, Never>)] = [:]
  /// The number of page releases started.
  @ObservationIgnored private var tileReleaseCount = 0
  /// The run whose surface ``tiledPages`` tile on, `nil` while they are
  /// empty.
  @ObservationIgnored private var tiledRun: Int?
  /// The surface the pages tile on: the newest open run's, `nil` when no
  /// run has one, such as when ``task()`` isn't running or the render
  /// plugin has tiles off.
  private var tileDemand: RenderViewDemand? { tileSurfaces.last?.demand }
  /// The view id of the surface the pages tile on, `nil` when there is
  /// none.
  package var tileSurfaceID: String? { tileSurfaces.last?.id }
  /// Runs in ``task()`` once its tile surface has opened, before the run
  /// takes it. Tests hold it so another run can open its surface first.
  @ObservationIgnored package var tileSurfaceOpened: (@MainActor () async -> Void)?
  /// The render settings that shape the tile plan, as a run last read
  /// them, `nil` before the first read.
  @ObservationIgnored private var tilePlan: TilePlanSettings?
  /// The part of the render settings the tile plan depends on.
  private struct TilePlanSettings: Equatable {
    let fullPage: RenderFullPageOptions
    let tiles: RenderTilesSetting
  }
  /// Runs in ``task()`` with the render plugin's tiles setting each time
  /// the run reads it, before the run acts on it. Tests wait on it.
  @ObservationIgnored package var tileSettingsRead: (@MainActor (Bool) -> Void)?
  /// Runs as the model releases a page whose tile model it dropped, before
  /// the release reaches the surface. Tests hold it.
  @ObservationIgnored package var tileReleaseReached: (@MainActor (PageRef) async -> Void)?

  /// The tile model that renders `page`'s ``detailTiles``, `nil` for a page
  /// without them.
  package func tiledPageModel(for page: PageRef) -> TiledPageModel? { tiledPages[page] }

  /// Brings ``detailTiles`` and their models up to date with the visible
  /// pages, the zoom and ``drawsDetailTiles``. With `replacingModels` every
  /// page gets a new tile model, so the view updates its demand again.
  private func updateDetailTiles(replacingModels: Bool = false) {
    var next: [PageRef: StageDetailTiles] = [:]
    if drawsDetailTiles, tileDemand != nil {
      next = Self.detailTiles(for: visiblePages, zooming: isZooming, held: detailTiles)
    }
    // The page models of another surface go, so the pages tile on the
    // newest one.
    let surfaceChanged = tiledRun != tileSurfaces.last?.run
    tiledRun = tileSurfaces.last?.run
    // The models first, so a view that reads the new tiles finds them. The
    // model releases each page it drops, not the view that showed it, so
    // the release comes before the page's next model declares its demand.
    for (page, dropped) in tiledPages where surfaceChanged || replacingModels || next[page] == nil {
      tiledPages[page] = nil
      releaseTiles(of: page, from: dropped)
    }
    if let tileDemand {
      for page in next.keys where tiledPages[page] == nil {
        tiledPages[page] = TiledPageModel(
          tilesOnly: render, demand: tileDemand, page: page, after: tileReleases[page]?.task)
      }
    }
    if next != detailTiles { detailTiles = next }
  }

  /// Releases `page` from the surface `dropped` tiles it on, after any
  /// earlier release of the page, so releases and demands for one page
  /// reach the surface in the order the model made them.
  private func releaseTiles(of page: PageRef, from dropped: TiledPageModel) {
    let earlier = tileReleases[page]?.task
    tileReleaseCount += 1
    let id = tileReleaseCount
    let task = Task {
      await earlier?.value
      await self.tileReleaseReached?(page)
      await dropped.release()
      if self.tileReleases[page]?.id == id { self.tileReleases[page] = nil }
    }
    tileReleases[page] = (id, task)
  }

  /// Keeps the ``task()`` run `run`'s tile surface open while the render
  /// plugin has tiles on: opens it now if they are, and opens or closes it
  /// as an app turns them on or off while the run lasts. A change to the
  /// render settings bumps the viewer's state revision, which `revisions`
  /// delivers.
  private func followTileSettings(run: Int, revisions: AsyncStream<UInt64>) async {
    await syncTileSurface(run: run)
    for await _ in revisions {
      guard !Task.isCancelled else { return }
      // Performance: one `paintSettings` round trip for each state
      // revision, and the viewer bumps it for any change to its state, not
      // only to the render settings: a pan or a pinch that writes state can
      // bump it at each step. Revisions coalesce, so at most one read waits
      // while one runs. An event for render settings changes in the Swift
      // API would read only when they change.
      await syncTileSurface(run: run)
    }
  }

  /// Opens or closes the run `run`'s tile surface to match the render
  /// plugin's tiles setting, and while it stays open follows the settings
  /// that shape the tile plan. A failed read changes nothing.
  private func syncTileSurface(run: Int) async {
    guard let settings = try? await render.paintSettings(), !Task.isCancelled else { return }
    tileSettingsRead?(settings.tiles)
    let open = tileSurfaces.contains { $0.run == run }
    if settings.tiles, !open {
      await openTileDemand(run: run)
    } else if !settings.tiles, open {
      await closeTileDemand(run: run)
    }
    guard settings.tiles, !Task.isCancelled else { return }
    await followTilePlan(replans: open)
  }

  /// Reads the render settings that shape the tile plan: the whole-page
  /// budget, which decides whether a page gets tiles, and the tile plane's
  /// options, such as the tile size and the sharpest level. When they
  /// changed since the last read and `replans` is true, every tiled page
  /// gets a new tile model, whose view declares its demand again and polls
  /// the new plan. The engine plans again on a settings change, but a tile
  /// model polls only after an update, so without this a page would keep
  /// the old plan's tiles, or none, until the camera moves. A surface that
  /// has just opened has new models already, so it only records them.
  ///
  /// The cost: a new model starts with no tiles, so a page that had them
  /// shows its whole-page image alone until the new plan's tiles land.
  private func followTilePlan(replans: Bool) async {
    // Performance: a second round trip for each state revision while
    // tiles are on, beside `paintSettings`, under the same coalescing. An
    // event for render settings changes would read them only when they
    // change.
    guard let settings = try? await render.settings(), !Task.isCancelled else { return }
    let plan = TilePlanSettings(fullPage: settings.fullPage, tiles: settings.tiles)
    let changed = tilePlan.map { $0 != plan } ?? false
    tilePlan = plan
    if changed, replans { updateDetailTiles(replacingModels: true) }
  }

  /// Opens the tile surface of the ``task()`` run `run`. A failure leaves
  /// the reader without tiles: the whole-page images still draw, soft past
  /// the cap. A run cancelled while its surface opened disposes it at once
  /// rather than take it.
  private func openTileDemand(run: Int) async {
    guard !Task.isCancelled else { return }
    let id = retiredSurfaceIDs.popLast() ?? "stage-reader-\(UUID().uuidString)"
    guard let demand = try? await render.viewDemand(id) else {
      retiredSurfaceIDs.append(id)
      return
    }
    await tileSurfaceOpened?()
    guard !Task.isCancelled else {
      await dispose(demand, id: id)
      return
    }
    tileSurfaces.append((run, id, demand))
    updateDetailTiles()
  }

  /// Disposes of the tile surface of the ``task()`` run `run`, which
  /// releases every page it still tiles. When it was the surface the pages
  /// tile on, they move to the next newest run's, or drop their tiles when
  /// there is none.
  private func closeTileDemand(run: Int) async {
    guard let index = tileSurfaces.firstIndex(where: { $0.run == run }) else { return }
    let surface = tileSurfaces.remove(at: index)
    updateDetailTiles()
    await dispose(surface.demand, id: surface.id)
  }

  /// Disposes of a tile surface and, once that succeeds, keeps its view id
  /// for the next surface the model opens. The engine keeps a record of
  /// every view id it has seen for the document's life, so a new id for
  /// each run would leave one record behind per run. An id is reused only
  /// after its surface is disposed, so no two open surfaces share one, and
  /// a page's release from the old surface is ordered before its demand on
  /// the new one (``releaseTiles(of:from:)``).
  private func dispose(_ demand: RenderViewDemand, id: String) async {
    guard (try? await demand.dispose()) != nil else { return }
    retiredSurfaceIDs.append(id)
  }

  /// Creates a reader model.
  ///
  /// - Parameters:
  ///   - stage: The stage that lays the pages out.
  ///   - render: The capability that renders them.
  ///   - interaction: The document's pointer hub. With it the model follows
  ///     the active tool and the pointer calls reach the hub; without it
  ///     they do nothing.
  ///   - link: The document's links. With it ``task()`` lets taps on the
  ///     hub follow links and ``linkActivations`` reports them, and the
  ///     model loads each page's links when the page first comes into view.
  ///     A tap that lands before its page's load has finished finds no link.
  public init(
    stage: StageCapability, render: RenderCapability, interaction: InteractionCapability? = nil,
    link: LinkCapability? = nil
  ) {
    self.stage = stage
    self.render = render
    self.interaction = interaction
    self.link = link
    revisions = RenderRevisions(render: render)
    pointer = interaction.map { StagePointerForwarder(stage: stage, interaction: $0) }
    pointer?.lookedUp = { [weak self] error in
      if let error { self?.failed(.pageLookup, error) } else { self?.succeeded(.pageLookup) }
    }
  }

  /// Run for the view's lifetime, projecting stage events. With an
  /// `InteractionCapability` it also follows the active tool, and with a
  /// `LinkCapability` as well it registers the link tap handler, once, and
  /// keeps the registration until it returns. Each run reads the stage's
  /// current page as it starts, so navigation while no run was active
  /// reaches ``pageIndex``.
  public func task() async {
    let stageEvents = stage.events
    // Subscribed before the first read and before the handler registers, so
    // no tool change and no activation falls between.
    let toolEvents = interaction?.events
    let linkEvents = link?.events
    // Before the first read of the tiles setting, so no change falls
    // between.
    let revisions = render.stateRevisions
    let linkTaps = await registerLinkTaps()
    defer { linkTaps?.unregister() }
    tileRuns += 1
    let run = tileRuns
    activeRuns += 1
    // A pinch open as a run starts belongs to a view that went away: a view
    // rebuilt mid pinch starts its new run before the old one returns, so
    // the drop as the last run returns would never come.
    dropPinch()
    defer {
      activeRuns -= 1
      if activeRuns == 0 { dropPinch() }
    }
    await withTaskGroup(of: Void.self) { group in
      group.addTask {
        for await event in stageEvents {
          guard !Task.isCancelled else { return }
          await self.receiveStage(event)
        }
      }
      if let toolEvents {
        group.addTask {
          await self.refreshTool()
          for await event in toolEvents {
            guard !Task.isCancelled else { return }
            if case .toolChanged = event { await self.refreshTool() }
          }
        }
      }
      if let linkEvents {
        group.addTask {
          for await event in linkEvents {
            guard !Task.isCancelled else { return }
            if case let .activated(event) = event { self.linkFeed.yield(event.activation) }
          }
        }
      }
      // A run that starts again without a resize missed the page events in
      // between. Read after the subscription, so a page event that lands
      // meanwhile wins.
      await readStagePage()
      await refresh()
      // After the first read, so the pages show without waiting for the
      // tile surface.
      group.addTask { await self.followTileSettings(run: run, revisions: revisions) }
      _ = await group.next()
      group.cancelAll()
    }
    await closeTileDemand(run: run)
  }

  /// `nil` without a `LinkCapability`, or when registering fails; the
  /// failure is in ``error``.
  private func registerLinkTaps() async -> Registration? {
    guard let link else { return nil }
    do {
      let registration = try await link.registerTapHandler()
      succeeded(.linkTapRegistration)
      return registration
    } catch {
      failed(.linkTapRegistration, error)
      return nil
    }
  }

  /// Reads the active and the default tool. A failed read leaves no tool
  /// and no forwarding.
  private func refreshTool() async {
    guard let interaction else { return }
    do {
      let active = try await interaction.activeToolID()
      let fallback = try await interaction.defaultToolID()
      if activeToolID != active { activeToolID = active }
      if forwardsDrags != (active != fallback) { forwardsDrags = active != fallback }
      succeeded(.toolRead)
    } catch {
      if activeToolID != nil { activeToolID = nil }
      if forwardsDrags { forwardsDrags = false }
      failed(.toolRead, error)
    }
  }

  /// Link activations the document reports while ``task()`` runs: the
  /// outcome of a tap that lands on a link, and also of an activation the
  /// app makes itself through `LinkCapability`. For `.uri`, check the scheme,
  /// show the destination and ask before opening it. For `.openedUri`, the viewer queued the
  /// address for its `ViewerURIOpener`. Don't open it again.
  /// Never yields without a `LinkCapability`.
  ///
  /// Each read is a new stream, and every stream open when an activation
  /// arrives gets it, so a second reader takes nothing from the first. A
  /// stream gets no activation from before it was read. It finishes when
  /// the model is released.
  public var linkActivations: AsyncStream<LinkActivation> { linkFeed.stream() }

  /// Sends a pointer down at `location`, a point in the reader's viewport,
  /// to the hub, with the page the stage finds under it. Returns at once;
  /// the pointer calls reach the hub in the order they are made.
  public func pointerDown(at location: CGPoint) { pointer?.down(at: location) }

  /// Sends a pointer move. Moves that arrive while an earlier pointer call
  /// is still on its way collapse into the newest, so the hub sees fewer
  /// samples than a fast drag makes and always the latest position. A
  /// collapsed move reaches the hub before the up or cancel that follows it
  /// and never joins another gesture.
  public func pointerMoved(to location: CGPoint) { pointer?.move(to: location) }

  /// Sends a pointer up, after any move still waiting.
  public func pointerUp(at location: CGPoint) { pointer?.up(at: location) }

  /// Sends a pointer cancel at the last location, so the tool drops the
  /// gesture instead of committing it. A move of this gesture still waiting
  /// is dropped; an earlier gesture's samples are not.
  /// Call it when the system takes a drag away without ending it.
  public func pointerCancelled() { pointer?.cancel() }

  /// Sends a down and an up at `location`, each with a click count of 1:
  /// a tap for the active tool, and for a link under the default tool. A
  /// pointer gesture ``pointerDown(at:)`` opened and nothing closed is
  /// cancelled first, as ``pointerCancelled()`` does.
  public func tapped(at location: CGPoint) { pointer?.tap(at: location) }

  /// Returns once every pointer call made so far has been handed to the hub.
  @_spi(Testing) public func pointerCallsFinished() async { await pointer?.finished() }

  /// Returns once every link load started so far has finished.
  func linkLoadsFinished() async { await linkLoads.enqueue {}.value }

  /// A presentation revision that changes when Rust invalidates this page.
  public func renderRevision(for page: PageRef) -> UInt64 { revisions.revision(for: page) }

  /// The newest ``renderRevision(for:)`` the page's image shows: `0` until
  /// the page has shown a render, and it stays put after an invalidation
  /// until a render for the new revision lands. `StageReaderView` records it
  /// with ``pagePresented(_:revision:)``. Observable.
  public func presentedRevision(for page: PageRef) -> UInt64 { presented[page, default: 0] }

  /// Records that `page`'s image now shows a render made for `revision`.
  /// A revision older than the one recorded changes nothing.
  public func pagePresented(_ page: PageRef, revision: UInt64) {
    guard revision > presented[page, default: 0] else { return }
    presented[page] = revision
  }

  private func receiveStage(_ event: StageEvent) async {
    switch event {
    case let .cameraChanged(event):
      // A zoom still settling may have been stopped by a call that reports
      // no motion end and no zoom change, such as an app's instant
      // `goToPage` or a wheel step, so the camera change checks the motion.
      // Performance: three round trips instead of one for each camera event
      // while a zoom settles, and the settling animation emits one per
      // frame. The stage reporting the stop as a motion end would leave it
      // at one.
      if zoomPhase == .settling {
        await refresh()
        return
      }
      // The event carries the camera; only the pages it shows are read back.
      camera = event.camera
      // Performance: one `visiblePages` round trip per camera event, and a
      // pan, a pinch or a fling emits one per step. The events are handled
      // one at a time, so a read slower than the steps queues them and the
      // pages trail the camera. Skipping the read while a newer camera event
      // waits, or an event that carries the pages, keeps it to one read per
      // frame.
      do {
        show(try await stage.visiblePages())
        succeeded(.read)
      } catch {
        failed(.read, error)
      }
    case .motionEnded, .viewportChanged, .zoomChanged, .settingsChanged:
      await refresh()
    case let .pageChanged(event):
      stagePageEvents += 1
      do {
        stagePageIndex = try event.pageIndex.toInt("page index")
        applyPageRule()
      } catch {
        failed(.read, error)
      }
    }
  }

  /// Reports the view's size and the screen's scale to the stage, then reads
  /// ``pageIndex``, ``visiblePages`` and ``camera`` again.
  ///
  /// The first size with both sides positive places the document; a later
  /// real resize keeps the anchored spot. A failure lands in ``error``.
  ///
  /// - Parameters:
  ///   - size: The viewport's size, in points.
  ///   - displayScale: Device pixels per point, such as the environment's
  ///     `displayScale`. A value that isn't positive is ignored.
  public func sizeChanged(_ size: CGSize, displayScale: CGFloat) async {
    do {
      try await stage.setDevicePixelRatio(Double(displayScale))
      try await stage.setViewportSize(Size(width: size.width, height: size.height))
      viewportSize = size
      stagePageIndex = try await stage.currentPageIndex()
      applyPageRule()
      succeeded(.resize)
    } catch {
      failed(.resize, error)
    }
    await refresh()
  }

  /// Runs after every earlier drag call has finished. Does nothing to the
  /// stage while ``isPanEnabled`` is false.
  public func dragChanged(translation: CGSize) async {
    await dragCalls.enqueue { await self.applyDragChange(translation) }.value
  }

  /// `velocity` in points per second, as `DragGesture.Value.velocity`
  /// reports. Runs after every earlier drag call has finished. Skips the
  /// fling while ``isPanEnabled`` is false, and for a drag that never began
  /// a pan under ``panBeginsOnMovement``.
  public func dragEnded(velocity: CGSize) async {
    await dragCalls.enqueue { await self.applyDragEnd(velocity) }.value
  }

  /// Ends a pan the gesture system took away without ending it: closes the
  /// open stage gesture with no fling, so the next drag begins a gesture of
  /// its own. Call it when a drag stops without its end, as a SwiftUI
  /// gesture does when the system cancels it. Runs after every earlier drag
  /// call has finished, and does nothing to the stage's gesture when none is
  /// open.
  public func dragCancelled() async {
    await dragCalls.enqueue { await self.applyDragEnd(.zero) }.value
  }

  /// Scrolls by wheel deltas in points, signed like `panBy`. Pass
  /// `timeMs` from the event's own clock. Returns `false` when the
  /// stage leaves the wheel to the view around the reader.
  ///
  /// A step the stage takes stops a zoom animation still settling, such as
  /// a double tap's, and the stage reports no motion end for it, so the
  /// model reads the stage again before returning and ``isZooming`` ends
  /// with the animation.
  public func wheelScrolled(dx: Double, dy: Double, timeMs: Double) async -> Bool {
    let consumed = await dragCalls.enqueue {
      do throws(PDFError) {
        let consumed = try await self.stage.wheelBy(dx: dx, dy: dy, timeMs: timeMs)
        self.succeeded(.wheel)
        return consumed
      } catch {
        self.failed(.wheel, error)
        return true
      }
    }.value
    if consumed, zoomPhase == .settling { await refresh() }
    return consumed
  }

  private func applyDragChange(_ translation: CGSize) async {
    guard isPanEnabled else { return }
    var origin = CGSize.zero
    if panBeginsOnMovement, !gestureOpen {
      // A touch that has not moved past the threshold may be a tap.
      // Opening the gesture here would stop whatever motion that tap has
      // just started.
      let distance = hypot(translation.width, translation.height)
      guard distance > Self.panMovementThreshold else { return }
      // The pan starts where the drag crossed the threshold, so the page
      // does not jump by the distance the finger had already moved.
      let crossing = Self.panMovementThreshold / distance
      origin = CGSize(width: translation.width * crossing, height: translation.height * crossing)
    }
    do {
      if !gestureOpen {
        gestureOpen = true
        lastTranslation = origin
        try await stage.beginGesture(elastic: true)
      }
      // `panBy` follows the finger: a finger moving up scrolls down.
      stage.panBy(
        dx: translation.width - lastTranslation.width,
        dy: translation.height - lastTranslation.height)
      lastTranslation = translation
      succeeded(.drag)
    } catch {
      failed(.drag, error)
    }
    // The pan's `cameraChanged` event brings the camera and pages back.
  }

  private func applyDragEnd(_ velocity: CGSize) async {
    // A drag that never passed the threshold panned nothing, so it flings
    // nothing: a tap's lift can carry a velocity.
    let panned = gestureOpen || !panBeginsOnMovement
    do {
      if gestureOpen {
        gestureOpen = false
        try await stage.endGesture()
      }
      if velocity != .zero, isPanEnabled, panned {
        try await stage.fling(velocityX: velocity.width, velocityY: velocity.height)
      }
      stagePageIndex = try await stage.currentPageIndex()
      applyPageRule()
      succeeded(.drag)
    } catch {
      failed(.drag, error)
    }
    await refresh()
  }

  /// A pinch's first finger may already have opened a pointer gesture
  /// (``pointerDown(at:)``). The pinch cancels it at the hub, so the tool
  /// commits nothing, and the pointer calls for the rest of that touch send
  /// nothing; the next ``pointerDown(at:)`` or ``tapped(at:)`` sends again.
  public func magnifyChanged(_ magnification: CGFloat, at location: CGPoint) {
    pointer?.interrupt()
    zoomPhase = .pinching
    setZooming(true)
    let factor = magnification / lastMagnification
    lastMagnification = magnification
    stage.zoomAround(Point(x: location.x, y: location.y), factor: Double(factor))
  }

  /// Ends a pinch that ``magnifyChanged(_:at:)`` drove.
  ///
  /// ``isZooming`` stays `true` until a refresh finds the stage still or
  /// fails, so pages keep rendering at banded scales while the zoom settles.
  public func magnifyEnded() async {
    zoomPhase = .settling
    zoomEpoch &+= 1
    lastMagnification = 1
    await refresh()
  }

  /// Ends a pinch the gesture system took away without ending it, as a
  /// SwiftUI gesture does when the system cancels it: the next pinch zooms
  /// by its own magnification, not by its ratio to where this one stopped,
  /// and the zoom settles as after ``magnifyEnded()``. Does nothing to the
  /// zoom when no pinch is open, such as after the pinch's end.
  public func magnifyCancelled() async {
    lastMagnification = 1
    guard zoomPhase == .pinching else { return }
    await magnifyEnded()
  }

  /// Lets go of a pinch still open as a ``task()`` run starts or the last
  /// one returns, as when the view goes away mid pinch and SwiftUI never
  /// ends its gesture. The next pinch starts fresh, and the run's first
  /// refresh, or the next run's, settles the zoom.
  private func dropPinch() {
    lastMagnification = 1
    guard zoomPhase == .pinching else { return }
    zoomPhase = .settling
    zoomEpoch &+= 1
  }

  /// Zooms around a point as ``doubleTapZoom`` says: by default it steps
  /// the stage's double-tap zoom ladder, automatic, fit width, then 2.5
  /// times automatic, and around again. Under ``DoubleTapZoom/off`` it does
  /// nothing.
  ///
  /// ``isZooming`` is `true` until the zoom settles. A failure lands in
  /// ``error``.
  ///
  /// - Parameter location: The tap's point, in viewport points.
  public func doubleTapped(at location: CGPoint) async {
    // Read once, so a change while the calls are out does not mix two
    // policies in one tap.
    let policy = doubleTapZoom
    guard policy != .off else { return }
    if zoomPhase != .pinching { zoomPhase = .settling }
    zoomEpoch &+= 1
    zoomStartsInFlight += 1
    await zoomStartReached?()
    do {
      let point = Point(x: location.x, y: location.y)
      if policy == .stage {
        try await stage.doubleTapZoom(point)
      } else {
        // The read and the write run as one, after every earlier toggle's,
        // so a quick second tap reads the zoom the first one wrote.
        let call = toggleCalls.enqueue { () -> Result<Void, PDFError> in
          do throws(PDFError) {
            let zoom = try await self.stage.camera().zoom
            await self.toggleZoomRead?()
            if let target = policy.target(from: zoom) {
              // A jump, not an animation; the refresh below finds the stage
              // still and ends the zoom.
              try await self.stage.zoomTo(.level(level: target), around: point)
            }
            return .success(())
          } catch {
            return .failure(error)
          }
        }
        toggleQueued?()
        try await call.value.get()
      }
      succeeded(.doubleTap)
    } catch {
      failed(.doubleTap, error)
    }
    zoomStartsInFlight -= 1
    zoomEpoch &+= 1
    await refresh()
  }

  /// Reads the stage's current page as a run starts. A page event that
  /// arrives while the read is out is newer, so the read is dropped then. A
  /// failure lands in ``error`` as a failed read.
  private func readStagePage() async {
    let events = stagePageEvents
    do {
      let index = try await stage.currentPageIndex()
      guard events == stagePageEvents else { return }
      stagePageIndex = index
      applyPageRule()
    } catch {
      failed(.read, error)
    }
  }

  /// Reads the pages, the camera and, after a pinch's end or a double tap,
  /// whether the zoom animation still runs: the stage's `motionEnded` lands
  /// here too. A failed read ends the animation, so ``isZooming`` can't stay
  /// set. Only a refresh that began after the last zoom start returned may
  /// end the animation (``zoomEpoch``); that start's own refresh always
  /// does, so the animation still ends.
  private func refresh() async {
    let epoch = zoomEpoch
    let mayJudge = zoomStartsInFlight == 0
    do {
      // Performance: two round trips in sequence, three while a zoom
      // settles, for each `motionEnded`, `viewportChanged`, `zoomChanged`
      // and `settingsChanged` event and each gesture end. One stage read
      // that returns the pages, the camera and whether the stage moves
      // makes it one.
      show(try await stage.visiblePages())
      camera = try await stage.camera()
      if zoomPhase == .settling, mayJudge {
        let moving = try await stage.isMoving()
        await zoomReadReturned?()
        // A pinch may have started while the read was out.
        if epoch == zoomEpoch, zoomPhase == .settling, !moving { zoomPhase = .idle }
        if moving { scheduleSettleCheck() }
      }
      succeeded(.read)
    } catch {
      if mayJudge, epoch == zoomEpoch, zoomPhase == .settling { zoomPhase = .idle }
      failed(.read, error)
    }
    setZooming(zoomPhase != .idle)
  }

  /// Refreshes once after ``settleCheckDelay`` while the zoom still
  /// settles. A call can stop the motion and report nothing, no motion end
  /// and no camera change, as an app's `beginZoomDrag(at:)` does, so
  /// without this ``isZooming`` would stay set and hold the tiles. A
  /// refresh that finds the stage still moving schedules the next check,
  /// and only one waits at a time. The refresh keeps the ``zoomEpoch``
  /// guard, so a check never ends a zoom a later start began.
  ///
  /// Performance: while a zoom settles, one more refresh, three round trips,
  /// each ``settleCheckDelay``, on top of the one each camera event runs.
  private func scheduleSettleCheck() {
    guard !settleCheckPending else { return }
    settleCheckPending = true
    Task { [weak self] in
      guard let sleep = self?.settleCheckSleep else { return }
      try? await sleep(Self.settleCheckDelay)
      guard let self else { return }
      self.settleCheckPending = false
      if self.zoomPhase == .settling { await self.refresh() }
    }
  }

  /// Takes the stage's visible pages and, with a `LinkCapability`, starts
  /// loading the links of those that were not in view before.
  private func show(_ pages: [StageVisiblePage]) {
    defer {
      applyPageRule()
      updateDetailTiles()
    }
    guard let link else {
      visiblePages = pages
      return
    }
    // Performance: with a `LinkCapability`, each camera event builds a set
    // of the pages shown before it and filters the new list against it,
    // and a pan or a pinch emits one event per step. The lists hold the
    // few pages on screen, so each pass is short, but most steps show the
    // same pages. Comparing the two page lists first and returning when
    // they are equal skips the set and the filter for those steps.
    let shown = Set(visiblePages.map(\.page))
    visiblePages = pages
    let fresh = pages.map(\.page).filter { !shown.contains($0) && linkPages.insert($0).inserted }
    guard !fresh.isEmpty else { return }
    linkLoads.enqueue { await self.loadLinks(on: fresh, from: link) }
  }

  /// A failed load is in ``error``, and its page loads again the next time
  /// it comes into view.
  private func loadLinks(on pages: [PageRef], from link: LinkCapability) async {
    for page in pages {
      // Performance: one bridge call per page the first time it comes into
      // view, in a task of its own per set of new pages. A fast scroll
      // through a long document makes one per page passed, and the loads
      // queue behind each other. With the annotation plugin installed the
      // call returns at once without reading anything, because that
      // plugin's model already holds the links; the model cannot tell that
      // case apart without a call of its own. A link call that takes a
      // list of pages, or a flag on the capability that says the
      // annotation plugin owns the links, removes the per-page hop.
      do {
        try await link.ensureLoaded(page)
        succeeded(.linkLoad)
      } catch {
        linkPages.remove(page)
        failed(.linkLoad, error)
      }
    }
  }

  /// Records a failed call of one kind in ``error``.
  func failed(_ call: Call, _ error: PDFError) {
    self.error = error
    failedCall = call
  }

  /// Clears ``error`` when the call that set it was of this kind.
  private func succeeded(_ call: Call) {
    guard failedCall == call else { return }
    failedCall = nil
    error = nil
  }

  /// Sets ``pageIndex`` from ``currentPageRule``: the stage's page, or the
  /// rule's pick from the pages on screen.
  private func applyPageRule() {
    var next = stagePageIndex
    if let viewportSize, let picked = currentPageRule.pageIndex(in: visiblePages, viewportSize: viewportSize) {
      next = picked
    }
    if pageIndex != next { pageIndex = next }
  }

  private func setZooming(_ zooming: Bool) {
    guard isZooming != zooming else { return }
    isZooming = zooming
    updateDetailTiles()
  }
}

/// Hands each link activation to every stream open when it arrives.
private final class LinkActivationFeed: @unchecked Sendable {
  private let lock = NSLock()
  private var nextID: UInt64 = 0
  private var continuations: [UInt64: AsyncStream<LinkActivation>.Continuation] = [:]

  /// A new stream of the activations yielded from now on. Ending its
  /// iteration removes it.
  func stream() -> AsyncStream<LinkActivation> {
    // Performance: the default buffering policy has no bound, so a stream
    // that is read and never iterated keeps every activation until the
    // model is released. Activations come one per tap, so it grows slowly;
    // `.bufferingNewest` with a small count bounds it.
    let (stream, continuation) = AsyncStream<LinkActivation>.makeStream()
    let id = lock.withLock {
      nextID &+= 1
      continuations[nextID] = continuation
      return nextID
    }
    continuation.onTermination = { [weak self] _ in self?.remove(id) }
    return stream
  }

  func yield(_ activation: LinkActivation) {
    for continuation in lock.withLock({ Array(continuations.values) }) { continuation.yield(activation) }
  }

  private func remove(_ id: UInt64) {
    _ = lock.withLock { continuations.removeValue(forKey: id) }
  }

  deinit {
    for continuation in continuations.values { continuation.finish() }
  }
}
