import CoreGraphics
import EmbedPDF
import Observation

/// Main-actor raster state for one page with a budgeted base and detail tiles.
///
/// Retain one model per page, sharing a `RenderViewDemand` across pages in the
/// same reader surface. Demand, visibility, and tile rectangles all use the
/// page's unrotated point space, with x rightward and y downward. Rotate the
/// composed view as a whole when displaying a rotated page.
///
/// ``update(deviceScale:unrotatedWidth:visibleRect:onPainted:)`` polls for tiles
/// rather than subscribing to render events. The host must request an update
/// after pixel changes. Errors are suppressed; a missing base or incomplete
/// tiles do not provide a diagnostic error property.
@MainActor
@Observable
public final class TiledPageModel {
  /// An owned tile image positioned in unrotated page points.
  ///
  /// Equality compares identity, rectangle, and stacking order, not image bytes.
  public struct Tile: Identifiable, Equatable {
    /// Opaque raster-source key used for display acknowledgments.
    public let id: String
    /// Placement rectangle in unrotated page points with a top-left origin.
    public let rect: Rect
    /// Stacking order; larger values draw above coarser tiles.
    public let z: Double
    /// Immutable image that owns its pixel buffer independently of the document.
    public let image: CGImage

    /// Compares tile identity and placement without comparing pixel bytes.
    public static func == (lhs: Tile, rhs: Tile) -> Bool {
      lhs.id == rhs.id && lhs.rect == rhs.rect && lhs.z == rhs.z
    }
  }

  /// Budgeted whole-page raster, initially `nil`; retained by ``release()``.
  public private(set) var base: CGImage?
  /// Current plan's available tile images in paint order; initially empty.
  public private(set) var tiles: [Tile] = []
  /// The host revision of the update whose plan ``tiles`` follow, `0`
  /// before any. A host whose own whole-page image renders apart from the
  /// tiles shows them only while this is the revision that image shows.
  /// `-1` once the page's pixels changed under the update, until the next
  /// update: the tiles then come from after a change the update's revision
  /// doesn't count.
  package private(set) var revision = 0

  /// Stable page reference served by this model for its entire lifetime.
  public let page: PageRef
  /// Whether both raster planes include annotations; fixed at initialization.
  public let includeAnnotations: Bool

  @ObservationIgnored private let render: RenderCapability
  /// The annotation rule both planes render with.
  @ObservationIgnored private var annotations: ContentInclusion
  /// Whether an update renders ``base``. A host that draws its own image
  /// under the tiles turns it off.
  @ObservationIgnored private var rendersBase = true
  @ObservationIgnored private let demand: RenderViewDemand
  @ObservationIgnored private var baseKey: String?
  @ObservationIgnored private var images: [String: CGImage] = [:]
  @ObservationIgnored private var painted: Set<String> = []
  @ObservationIgnored private var lastStamp: String?
  @ObservationIgnored private let renderWork = PageRenderTask()
  @ObservationIgnored private var demandGeneration = 0
  /// The demand this model last sent the engine for its page, `nil`
  /// before any and after ``release()``.
  @ObservationIgnored private var sentDemand: RenderPageViewDemand?
  /// The release of this page by the model it replaces on the same demand,
  /// which the first demand waits for. `nil` once it has finished.
  @ObservationIgnored private var predecessor: Task<Void, Never>?

  /// Between polls while tiles are in flight. The controller re-plans an
  /// arrival on its own about 16 ms later.
  @ObservationIgnored static let pollInterval: Duration = .milliseconds(32)
  /// How long the plan must stay unchanged, with nothing in flight, to count
  /// as settled. Longer than the tile plane's default `settleMs` of 150, which
  /// holds fetches back after a level change.
  @ObservationIgnored static let quietPeriod: Duration = .milliseconds(250)
  /// How much longer than the tile plane's `settleMs` the plan must stay
  /// quiet, so the fetches the settle releases are seen in flight.
  @ObservationIgnored static let settleMargin: Duration = .milliseconds(100)
  /// The quiet period of the latest update: ``quietPeriod``, or the tile
  /// plane's `settleMs` and ``settleMargin`` when that is longer.
  @ObservationIgnored private var quiet = TiledPageModel.quietPeriod
  /// The longest an update keeps polling after the tile plane's
  /// `settleMs`, so a plan that never fills can't poll forever.
  @ObservationIgnored static let pollLimit: Duration = .seconds(5)
  /// The poll limit of the latest update: ``pollLimit`` past the tile
  /// plane's `settleMs`.
  @ObservationIgnored private var limit = TiledPageModel.pollLimit
  /// The tile level the latest update asks for, in device pixels per
  /// point, as the engine picks it, as a range of one; `nil` when that
  /// can't be told. A whole-page demand that left the page's height to be
  /// read off its whole-page image takes the highest level that height's
  /// range allows, until a tile shows where the page ends.
  @ObservationIgnored private var levels: ClosedRange<Double>?
  /// The latest update's device pixels per point and tile plane, which a
  /// whole-page demand's level is worked out again from once a tile shows
  /// the page's height.
  @ObservationIgnored private var deviceScale = 0.0
  @ObservationIgnored private var tilePlane: RenderTilesSettings?
  /// Whether the latest update's tile plane renders exact levels, whose
  /// tiles' scale is a whole device width over the page's width, rather
  /// than a ladder's rungs.
  @ObservationIgnored private var exactLevels = true
  /// The scale of the host's own whole-page image under the tiles, from
  /// the latest update. Tiles of a level at or under it are left out.
  @ObservationIgnored private var baseScale = 0.0
  /// The host revision the latest update was made for, `nil` for one that
  /// named none.
  @ObservationIgnored private var updateRevision: Int?
  /// The page's render epoch for the tiles' layers when the latest update
  /// began, `nil` when it couldn't be read or the update named no revision.
  @ObservationIgnored private var updateEpoch: UInt64?
  /// Whether the page's pixels changed since the latest update began, so
  /// its plan's tiles may be newer than its revision.
  @ObservationIgnored private var epochMoved = false
  /// The page width in points the latest update gave.
  @ObservationIgnored private var pageWidth = 0.0
  /// The latest update's visible rect, `nil` for the whole page.
  @ObservationIgnored private var visibleRect: Rect?
  /// The heights the page can have, from the latest update: its height,
  /// or the range the shape of ``base`` allows. `nil` when neither is
  /// known.
  @ObservationIgnored private var heights: ClosedRange<Double>?
  /// The tile plane's tile edge and bleed in device pixels, from the
  /// latest update, as the engine defaults them.
  @ObservationIgnored private var tileSize = 512.0
  @ObservationIgnored private var bleedPx = 1.0
  /// Runs on each plan a poll reads, and the poll goes on with the plan it
  /// returns. Tests stand in for the engine's plan with it.
  @ObservationIgnored package var planReceived: (@MainActor (RenderTilePlan) -> RenderTilePlan)?

  /// Creates a tiled raster model for one page in a reader surface.
  ///
  /// - Parameters:
  ///   - render: Render capability for the page's open document.
  ///   - demand: Surface handle from `RenderCapability.viewDemand(_:)`, shared
  ///     across this surface's pages. The owner must dispose it when done.
  ///   - page: Page belonging to the renderer's document.
  ///   - includeAnnotations: Whether to include annotations; defaults to `true`.
  ///
  /// The model does not dispose the shared demand handle or close the document.
  public init(render: RenderCapability, demand: RenderViewDemand, page: PageRef, includeAnnotations: Bool = true) {
    self.render = render
    self.demand = demand
    self.page = page
    self.includeAnnotations = includeAnnotations
    annotations = includeAnnotations ? .always : .never
  }

  /// A model that renders only the tiles, for a host that draws its own
  /// whole-page image under them, as `StageReaderView` does. ``base`` stays
  /// `nil`. The tiles include annotations when the session may read them,
  /// as a whole-page render does by default, so a session that may not
  /// still gets tiles, without them.
  ///
  /// Its first demand waits for `predecessor`, the release of the same page
  /// by the model it replaces on `demand`. The demand is keyed by page, so
  /// a release that landed after this model's demand would leave the page
  /// untiled.
  package convenience init(
    tilesOnly render: RenderCapability, demand: RenderViewDemand, page: PageRef,
    after predecessor: Task<Void, Never>?
  ) {
    self.init(render: render, demand: demand, page: page)
    annotations = .whenPermitted
    rendersBase = false
    self.predecessor = predecessor
  }

  /// Declares raster demand, refreshes the base, and polls for detail tiles.
  ///
  /// Polls at 32-millisecond intervals until the plan stays quiet for 250
  /// milliseconds, or for the tile plane's `settleMs` and 100 milliseconds
  /// more when that is longer, the calling task is cancelled, a plan request
  /// fails, or `settleMs` and five seconds more elapse. A level change holds
  /// the engine's fetches back for `settleMs`, with the plan unchanged
  /// meanwhile, and a tile shows in the plan as fetching only once its fetch
  /// starts, so polling also goes on until tiles of the level this update
  /// asks for cover its visible rect, or the whole page without one. For a
  /// whole-page demand, which the engine clamps by the page's shape, that
  /// level comes from the page's height. Without one from the host, the
  /// update reads the height off the shape of ``base``, good to a fraction
  /// of a point, until a tile of any level shows where the page ends, and
  /// works the level out again from that edge. Until then the page counts
  /// as its tallest, and its level is the highest the range allows, so a
  /// page that ends within half a device pixel of a tile row's edge, under
  /// tiles without bleed, polls to the limit when the tiles must reach its
  /// bottom, or when its level is a lower one than that. The engine's tile
  /// cache can evict a planned tile, acknowledged or not, and a re-plan
  /// that finds its pixels gone drops it without fetching it again. So
  /// when an engaged plan's tiles of the requested level leave a gap, with
  /// nothing in flight, for the quiet period, the update declares its
  /// demand again, once, which fetches what's missing. Returns without
  /// throwing and suppresses capability failures; returning does not
  /// guarantee that every requested pixel exists. Retains an earlier image
  /// if refreshing fails. A new update cancels and waits for the previous
  /// work before declaring its demand.
  ///
  /// - Parameters:
  ///   - deviceScale: Positive device pixels per page point at the current zoom.
  ///   - unrotatedWidth: Positive page width in points, without its rotation.
  ///   - visibleRect: The visible region in unrotated page points, y-down;
  ///     `nil` is the whole page and a zero-area rectangle is a page built but off screen.
  ///     The demand grows it out to whole points, as the engine keys its
  ///     plan by the rect rounded to them, and tiles must cover the grown rect.
  ///     The engine keys a whole-page plan by the page's size rounded the
  ///     same way, so a whole-page demand after a rect from the page's
  ///     corner to its rounded width first sends that rect a point wider,
  ///     and the engine plans the whole page afresh.
  ///   - onPainted: Main-actor callback invoked at most once after the base is
  ///     current and every tile in a nonwaiting plan has pixels. It can run
  ///     for a base-only plan. It acknowledges available pixels, not display
  ///     completion, and may never run on error, cancellation, or timeout.
  public func update(
    deviceScale: Double,
    unrotatedWidth: Double,
    visibleRect: Rect?,
    onPainted: (@MainActor () -> Void)? = nil
  ) async {
    await update(
      deviceScale: deviceScale, unrotatedWidth: unrotatedWidth, visibleRect: visibleRect, revision: nil, over: 0,
      onPainted: onPainted)
  }

  /// ``update(deviceScale:unrotatedWidth:visibleRect:onPainted:)`` under a
  /// whole-page image the host draws itself at `baseScale` device pixels a
  /// point. The engine judges a page soft against its own whole-page
  /// budget, not against the host's image, so its plan can hold tiles no
  /// sharper than that image: under a low `maxScale`, say. The tiles of a
  /// level at or under `baseScale` are left out of ``tiles``, and their
  /// pixels aren't fetched.
  ///
  /// A `revision` names the host revision the update is made for, which
  /// ``revision`` takes once the update's first plan has set ``tiles``.
  ///
  /// `unrotatedHeight` is the page's height in points, without its
  /// rotation. A demand without a visible rect tiles the whole page, and
  /// the engine clamps its level by the page's shape to keep the tile count
  /// down, so the update needs the height to know which level it asks for.
  /// Without it the update reads the page's shape off ``base``.
  package func update(
    deviceScale: Double, unrotatedWidth: Double, unrotatedHeight: Double? = nil, visibleRect: Rect?,
    revision: Int? = nil, over baseScale: Double, onPainted: (@MainActor () -> Void)? = nil
  ) async {
    demandGeneration += 1
    await renderWork.run { [weak self] in
      await self?.updateDemand(
        deviceScale: deviceScale, unrotatedWidth: unrotatedWidth, unrotatedHeight: unrotatedHeight,
        visibleRect: visibleRect, revision: revision, baseScale: baseScale, onPainted: onPainted)
    }
  }

  /// Acknowledges that a tile has appeared so coarser covering tiles can retire.
  ///
  /// - Parameter key: A key from ``Tile/id`` currently held by this model.
  ///
  /// Ignores unknown and already acknowledged keys; suppresses capability
  /// errors and starts background polling. `TiledPageImage` calls this after
  /// a short display delay; custom painters should call it after presentation.
  public func tileDisplayed(_ key: String) async {
    guard !painted.contains(key), images[key] != nil else { return }
    let generation = demandGeneration
    painted.insert(key)
    try? await demand.markPainted(page, key: key)
    guard generation == demandGeneration, images[key] != nil else { return }
    renderWork.startIfIdle { [weak self] in
      guard let self, generation == demandGeneration else { return }
      await pollUntilSettled()
    }
  }

  /// Releases this page's tile demand and clears local tile images.
  ///
  /// Cancels and joins previous page work before releasing the demand, so
  /// an in-flight response cannot repopulate the retired tiles. The base
  /// raster and its key remain retained; discard the model to release them.
  /// Dispose the shared demand separately after all pages stop using it.
  public func release() async {
    demandGeneration += 1
    await renderWork.run { [weak self] in
      guard let self else { return }
      tiles = []
      images = [:]
      painted = []
      lastStamp = nil
      sentDemand = nil
      try? await demand.release(page)
    }
  }

  // MARK: - Polling

  private func updateDemand(
    deviceScale: Double,
    unrotatedWidth: Double,
    unrotatedHeight: Double?,
    visibleRect: Rect?,
    revision: Int?,
    baseScale: Double,
    onPainted: (@MainActor () -> Void)?
  ) async {
    let visibleRect = Self.demandRect(visibleRect)
    if let predecessor {
      await predecessor.value
      self.predecessor = nil
    }
    // Performance: a settings read per update, one more round trip each
    // time the visible rect or the scale changes. Following the render
    // settings, or an event for their changes, would read them only when
    // they change.
    let tilePlane = try? await render.settings().tilePlane
    guard !Task.isCancelled else { return }
    quiet = Self.quietPeriod(settleMs: tilePlane?.settleMs)
    limit = Self.pollLimit(settleMs: tilePlane?.settleMs)
    pageWidth = unrotatedWidth
    self.baseScale = baseScale
    updateRevision = revision
    epochMoved = false
    // Read before the demand, so any change after it moves the epoch.
    // Performance: one more round trip per update, and one per changed
    // plan while it polls; only an update that names a revision pays.
    updateEpoch = revision == nil ? nil : try? await render.renderEpoch(page, includeAnnotations: annotations)
    guard !Task.isCancelled else { return }
    levels = nil
    heights = nil
    self.visibleRect = visibleRect
    self.deviceScale = deviceScale
    self.tilePlane = tilePlane
    tileSize = tilePlane?.size ?? 512
    if case .ladder = tilePlane?.quantize { exactLevels = false } else { exactLevels = true }
    bleedPx = max(tilePlane?.bleedPx ?? 1, 0)
    if visibleRect != nil {
      levels = Self.tileLevel(deviceScale: deviceScale, unrotatedWidth: unrotatedWidth, tiles: tilePlane)
        .map { $0...$0 }
    }
    do {
      let next = RenderPageViewDemand(desiredDeviceWidth: deviceScale * unrotatedWidth, visibleRect: visibleRect)
      if let detour = Self.wholePageDetour(from: sentDemand, to: next, unrotatedWidth: unrotatedWidth) {
        try await demand.setDemand(page, detour, includeAnnotations: annotations)
        guard !Task.isCancelled else { return }
      }
      try await demand.setDemand(page, next, includeAnnotations: annotations)
      sentDemand = next
      guard !Task.isCancelled else { return }
      if rendersBase {
        let key = try await render.sourceKey(page, scale: deviceScale, includeAnnotations: annotations)
        guard !Task.isCancelled else { return }
        if key != baseKey {
          let rendered = try await render.renderSource(
            page, scale: deviceScale, includeAnnotations: annotations)
          guard !Task.isCancelled else { return }
          base = rendered.image
          baseKey = key
        }
      }
    } catch {
      return
    }
    heights = pageHeights(unrotatedWidth: unrotatedWidth, unrotatedHeight: unrotatedHeight)
    if visibleRect == nil {
      levels = heights.flatMap {
        wholePageLevels(deviceScale: deviceScale, unrotatedWidth: unrotatedWidth, heights: $0, tiles: tilePlane)
      }
    }
    await pollUntilSettled(onPainted: onPainted)
  }

  /// The heights the page can have: `unrotatedHeight`, or else the range
  /// the shape of ``base`` allows, whose sides the engine rounds to whole
  /// pixels, so its shape is good to half a pixel a side. `nil` when
  /// neither is known.
  private func pageHeights(unrotatedWidth: Double, unrotatedHeight: Double?) -> ClosedRange<Double>? {
    if let unrotatedHeight, unrotatedHeight > 0 {
      return unrotatedHeight...unrotatedHeight
    }
    guard let base, base.width > 1, base.height > 1 else { return nil }
    let width = Double(base.width)
    let height = Double(base.height)
    return (height - 0.5) / (width + 0.5) * unrotatedWidth...(height + 0.5) / (width - 0.5) * unrotatedWidth
  }

  /// The part of the page tiles must cover for a demand with `visibleRect`:
  /// the rect, or the whole page without one, within a page
  /// `unrotatedWidth` by `unrotatedHeight` points. Without the height a
  /// rect is cut to the page's width alone, and a whole-page demand has
  /// none.
  static func coverage(of visibleRect: Rect?, unrotatedWidth: Double, unrotatedHeight: Double?) -> Rect? {
    let rect: Rect
    if let visibleRect {
      rect = visibleRect
    } else if let unrotatedHeight {
      rect = Rect(x: 0, y: 0, width: unrotatedWidth, height: unrotatedHeight)
    } else {
      return nil
    }
    let left = max(rect.x, 0)
    let top = max(rect.y, 0)
    let right = min(rect.x + rect.width, unrotatedWidth)
    let bottom = unrotatedHeight.map { min(rect.y + rect.height, $0) } ?? rect.y + rect.height
    return Rect(x: left, y: top, width: max(right - left, 0), height: max(bottom - top, 0))
  }

  /// The level a whole-page demand asks for over a page whose height lies
  /// in `heights`: clamped by the page's shape. When the range allows two
  /// rungs of a ladder, or exact widths a few pixels apart, only the
  /// highest counts, since tiles of a lower one may be the old level's,
  /// until a tile shows where the page ends and the level is worked out
  /// again from that height. Only a page with no such tile (`bleedPx` 0,
  /// ending within half a device pixel of a row edge) held at a lower
  /// level polls to the limit.
  private func wholePageLevels(
    deviceScale: Double, unrotatedWidth: Double, heights: ClosedRange<Double>, tiles: RenderTilesSettings?
  ) -> ClosedRange<Double>? {
    // The shorter the page, the higher the clamp.
    guard
      let level = Self.tileLevel(
        deviceScale: deviceScale, unrotatedWidth: unrotatedWidth, unrotatedHeight: heights.lowerBound, tiles: tiles)
    else { return nil }
    return level...level
  }

  private func pollUntilSettled(onPainted: (@MainActor () -> Void)? = nil) async {
    var onPainted = onPainted
    let clock = ContinuousClock()
    let deadline = clock.now + limit
    var quietSince = clock.now
    // Since when the plan has stayed engaged and short of the requested
    // level with nothing in flight, and whether the demand was declared
    // again for it.
    var stalledSince: ContinuousClock.Instant?
    var redeclared = false
    while !Task.isCancelled, clock.now < deadline {
      guard var plan = try? await demand.plan(page), !Task.isCancelled else { return }
      if let planReceived { plan = planReceived(plan) }
      let changed = plan.stamp != lastStamp
      lastStamp = plan.stamp
      // The engine re-plans a page's tiles as its pixels change, before it
      // tells the host, so a changed plan read here can hold tiles newer
      // than the update's revision. The epoch is read after the plan: one
      // that hasn't moved since the update began means the plan predates
      // any change.
      if changed, let updateEpoch, !epochMoved {
        let epoch = try? await render.renderEpoch(page, includeAnnotations: annotations)
        guard !Task.isCancelled else { return }
        if epoch != updateEpoch { epochMoved = true }
      }
      await reconcile(plan)
      guard !Task.isCancelled else { return }
      let short = plan.engaged && !coversRequestedLevel(plan)
      let waiting = !plan.fetching.isEmpty || short
      if !waiting, shown(plan).allSatisfy({ images[$0.key] != nil }) {
        onPainted?()
        onPainted = nil
      }
      if changed || waiting {
        quietSince = clock.now
      } else if clock.now - quietSince >= quiet {
        return
      }
      // The engine's tile cache can evict a planned tile, acknowledged or
      // not. A re-plan that finds its pixels gone drops it without fetching
      // it again, and nothing in flight means nothing re-plans the page
      // until its demand is declared again. Waiting out the quiet period
      // first lets a level change's settle release its fetches.
      if !short || changed || !plan.fetching.isEmpty {
        stalledSince = nil
      } else if let since = stalledSince {
        if !redeclared, clock.now - since >= quiet, let sentDemand {
          redeclared = true
          try? await demand.setDemand(page, sentDemand, includeAnnotations: annotations)
          guard !Task.isCancelled else { return }
        }
      } else {
        stalledSince = clock.now
      }
      try? await Task.sleep(for: Self.pollInterval)
    }
  }

  /// Whether tiles of the level the latest update asks for cover, in
  /// `plan`, its visible rect, or the whole page without one, within the
  /// page. An engaged plan whose tiles of that level leave a gap still has
  /// them to fetch. When the level can't be told, or the page's height
  /// for a whole-page demand, any tile counts.
  ///
  /// A height read off ``base`` is good to a range. Until a tile of any
  /// level shows where the page ends, the page counts as its tallest, so
  /// a last row the plan doesn't hold yet keeps the update polling, to its
  /// limit if the page ends on a row's edge under tiles without bleed.
  /// A whole-page demand's level is the highest the range allows until
  /// one does, then comes from that height.
  private func coversRequestedLevel(_ plan: RenderTilePlan) -> Bool {
    guard var levels else { return !plan.paint.isEmpty }
    var height = heights?.lowerBound
    if let heights, heights.lowerBound != heights.upperBound {
      if let bottom = Self.pageBottom(in: plan.paint, tileSize: tileSize, bleedPx: bleedPx, heights: heights) {
        height = bottom
        // The tile's edge is the page's height to within float error. A
        // hair less tall never clamps lower than the engine does, so an
        // error can only keep the update polling, never settle it early.
        let shortest = bottom * (1 - 1e-9)
        if visibleRect == nil,
          let resolved = wholePageLevels(
            deviceScale: deviceScale, unrotatedWidth: pageWidth, heights: shortest...shortest, tiles: tilePlane)
        {
          levels = resolved
        }
      } else {
        height = heights.upperBound
      }
    }
    let sources = plan.paint.filter {
      Self.isLevel($0.scale, in: levels, exact: exactLevels, unrotatedWidth: pageWidth)
    }
    guard let coverage = Self.coverage(of: visibleRect, unrotatedWidth: pageWidth, unrotatedHeight: height) else {
      return !plan.paint.isEmpty
    }
    // Neighboring tiles meet to within rounding: a gap under half a device
    // pixel isn't one.
    return Self.covers(coverage, with: sources.map(\.rect), slack: 0.5 / levels.upperBound)
  }

  /// The visible rect a demand sends for `rect`: grown out to whole
  /// points. The engine keys its plan by the rect rounded to whole points,
  /// so a rect a fraction of a point off one it planned would read back
  /// that plan, which can stop short of the rect's edge. A whole-point
  /// rect is its own key, and its plan covers what it asks for. A rect
  /// without area, a page built but off screen, stays as it is.
  static func demandRect(_ rect: Rect?) -> Rect? {
    guard let rect, rect.width > 0, rect.height > 0 else { return rect }
    let left = rect.x.rounded(.down)
    let top = rect.y.rounded(.down)
    return Rect(
      x: left, y: top, width: (rect.x + rect.width).rounded(.up) - left,
      height: (rect.y + rect.height).rounded(.up) - top)
  }

  /// The demand to send between `sent` and `next`, over a page
  /// `unrotatedWidth` points wide, so the engine doesn't answer `next`
  /// with the plan it keeps for `sent`; `nil` when none is needed. The
  /// engine keys a plan by its level and its visible rect rounded to
  /// whole points, a whole-page demand's rect being the page, so a
  /// whole-page demand after a rect from the page's corner to its rounded
  /// width can share the rect's key, and read back a plan that stops
  /// short of the page's edge. The demand between is `sent` a point
  /// wider: its level, so nothing changes level twice, and past the
  /// page's edge, so its key is its own.
  static func wholePageDetour(
    from sent: RenderPageViewDemand?, to next: RenderPageViewDemand, unrotatedWidth: Double
  ) -> RenderPageViewDemand? {
    guard next.visibleRect == nil, var sent, let rect = sent.visibleRect,
      rect.x == 0, rect.y == 0, rect.height > 0,
      // The engine rounds halves up.
      rect.width == (unrotatedWidth + 0.5).rounded(.down)
    else { return nil }
    sent.visibleRect = Rect(x: 0, y: 0, width: rect.width + 1, height: rect.height)
    return sent
  }

  /// Whether a tile of `scale` is of one of `levels` over a page
  /// `unrotatedWidth` points wide. The engine works an exact level out as
  /// a whole device width over the page's width, so exact levels compare
  /// by that width, rounded: levels a pixel apart across the page are
  /// different levels. A ladder's tiles carry the rung itself, which
  /// compares within float error.
  static func isLevel(_ scale: Double, in levels: ClosedRange<Double>, exact: Bool, unrotatedWidth: Double) -> Bool {
    if exact {
      let width = (scale * unrotatedWidth).rounded()
      return width >= (levels.lowerBound * unrotatedWidth).rounded()
        && width <= (levels.upperBound * unrotatedWidth).rounded()
    }
    let tolerance = 1e-9 * levels.upperBound
    return scale >= levels.lowerBound - tolerance && scale <= levels.upperBound + tolerance
  }

  /// Where the page ends, in points, as a tile of `sources` in its last
  /// row shows it, `nil` when none does or it lies outside `heights`. The
  /// engine cuts its tiles, `tileSize` device pixels a side and grown by
  /// `bleedPx` on each side, at the page's edge, so a tile that falls
  /// short of its full span and bleed below ends where the page does.
  static func pageBottom(
    in sources: [RenderTileSource], tileSize: Double, bleedPx: Double, heights: ClosedRange<Double>
  ) -> Double? {
    for source in sources where source.scale > 0 {
      let span = tileSize / source.scale
      let bleed = bleedPx / source.scale
      let top = source.rect.y <= 0 ? 0 : source.rect.y + bleed
      let bottom = source.rect.y + source.rect.height
      // Half a device pixel short: rounding isn't a cut.
      let short = top + span + bleed - bottom > 0.5 / source.scale
      if short, bottom >= heights.lowerBound - 1, bottom <= heights.upperBound + 1 { return bottom }
    }
    return nil
  }

  /// Whether `rects` together cover `target`, leaving no gap wider and
  /// taller than `slack`.
  static func covers(_ target: Rect, with rects: [Rect], slack: Double) -> Bool {
    func uncovered(_ piece: Rect) -> Bool { piece.width > slack && piece.height > slack }
    var rest = [target].filter(uncovered)
    for rect in rects {
      guard !rest.isEmpty else { break }
      rest = rest.flatMap { piece -> [Rect] in
        let left = max(piece.x, rect.x)
        let top = max(piece.y, rect.y)
        let right = min(piece.x + piece.width, rect.x + rect.width)
        let bottom = min(piece.y + piece.height, rect.y + rect.height)
        guard right > left, bottom > top else { return [piece] }
        // What's left of the piece above, below, and to either side of the
        // rect.
        return [
          Rect(x: piece.x, y: piece.y, width: piece.width, height: top - piece.y),
          Rect(x: piece.x, y: bottom, width: piece.width, height: piece.y + piece.height - bottom),
          Rect(x: piece.x, y: top, width: left - piece.x, height: bottom - top),
          Rect(x: right, y: top, width: piece.x + piece.width - right, height: bottom - top),
        ].filter(uncovered)
      }
    }
    return rest.isEmpty
  }

  /// The longest an update polls under a tile plane whose `settleMs` is
  /// `settleMs`: ``pollLimit`` past the settle.
  static func pollLimit(settleMs: Double?) -> Duration {
    guard let settleMs, settleMs.isFinite, settleMs > 0 else { return pollLimit }
    return pollLimit + .milliseconds(settleMs)
  }

  /// The tile level, in device pixels per point, the engine picks for a
  /// demand of `deviceScale` over a page `unrotatedWidth` points wide under
  /// the tile plane `tiles`: the demanded width up to `maxScale` for exact
  /// tiles, or a ladder's first scale at or above the demanded width over
  /// the page's width, else its top.
  /// `nil` while tiles are off or unread. A lattice's own tile scales,
  /// which the settings don't show, would win over the ladder; under one
  /// an update whose level never shows polls until its limit.
  ///
  /// With `unrotatedHeight`, the level of a whole-page demand, which the
  /// engine clamps so the page holds about 64 tiles: no wider than the tile
  /// size times the square root of 64 times the page's width over its
  /// height. A ladder then takes its widest scale within that, else its
  /// smallest.
  static func tileLevel(
    deviceScale: Double, unrotatedWidth: Double, unrotatedHeight: Double? = nil, tiles: RenderTilesSettings?
  ) -> Double? {
    guard let tiles, deviceScale > 0, unrotatedWidth > 0 else { return nil }
    let widest: Double? = unrotatedHeight.flatMap { height in
      guard height > 0 else { return nil }
      let size = tiles.size ?? 512
      return max(size, (size * (64 * unrotatedWidth / height).squareRoot()).rounded(.down))
    }
    switch tiles.quantize ?? .exact {
    case .exact:
      var width = min(
        max((deviceScale * unrotatedWidth).rounded(), 1), ((tiles.maxScale ?? 128) * unrotatedWidth).rounded())
      if let widest { width = min(width, widest) }
      return width / unrotatedWidth
    case let .ladder(scales):
      let sorted = scales.sorted()
      // The engine reads the scale back off the demanded width, which can
      // land a hair past the scale and so past a rung equal to it.
      let demanded = deviceScale * unrotatedWidth / unrotatedWidth
      let level = sorted.first { $0 >= demanded } ?? sorted.last
      guard let widest, let level, (level * unrotatedWidth).rounded() > widest else { return level }
      return sorted.last { ($0 * unrotatedWidth).rounded() <= widest } ?? sorted.first
    }
  }

  /// How long a plan must stay quiet under a tile plane whose `settleMs`
  /// is `settleMs`, `nil` when it can't be read or tiles are off.
  static func quietPeriod(settleMs: Double?) -> Duration {
    guard let settleMs, settleMs.isFinite, settleMs > 0 else { return quietPeriod }
    return max(quietPeriod, .milliseconds(settleMs) + settleMargin)
  }

  /// The tiles of `plan` sharper than the host's own image.
  private func shown(_ plan: RenderTilePlan) -> [RenderTileSource] {
    baseScale > 0 ? plan.paint.filter { $0.scale > baseScale } : plan.paint
  }

  private func reconcile(_ plan: RenderTilePlan) async {
    let paint = shown(plan)
    for source in paint where images[source.key] == nil {
      guard let tile = try? await demand.tileImage(page, key: source.key) else { continue }
      guard !Task.isCancelled else { return }
      images[source.key] = tile.image
    }
    let wanted = Set(paint.map(\.key))
    for key in Set(images.keys).subtracting(wanted) {
      images[key] = nil
      if painted.remove(key) != nil {
        try? await demand.markUnpainted(page, key: key)
      }
    }
    let next = paint.compactMap { source in
      images[source.key].map { Tile(id: source.key, rect: source.rect, z: source.z, image: $0) }
    }
    if next != tiles {
      tiles = next
    }
    // The engine keys its tiles by the document's render epoch, so a plan
    // read after the update's demand holds only tiles made since the edit
    // that moved the revision, and, until the epoch moves again, none
    // made after a later one.
    let label = epochMoved ? -1 : updateRevision
    if let label, label != revision {
      revision = label
    }
  }
}

extension RenderSettings {
  /// The tile plane's settings, `nil` while tiles are off.
  fileprivate var tilePlane: RenderTilesSettings? {
    guard case let .on(options) = tiles else { return nil }
    return options
  }
}
