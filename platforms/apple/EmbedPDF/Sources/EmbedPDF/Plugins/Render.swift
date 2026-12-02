public import CoreGraphics
public import EmbedPDFBindings

/// The render plugin's live settings, shared by every document: the
/// whole-page budget (`fullPage`), the tile plane (`tiles`), the stored
/// encoding preferences (`format`, `quality`), how long a page waits for its
/// first picture before it counts as slow (`slowAfterMs`, milliseconds),
/// `debug` logging, and the snapshot tool's settings.
///
/// > Note: `format` and `quality` are stored but change nothing here: a
/// > native raster is raw pixels, never encoded.
public typealias RenderSettings = EmbedPDFBindings.RenderSettings
/// A partial ``RenderSettings`` for `RenderCapability.updateSettings(_:)`.
///
/// A `nil` field leaves that setting as it is. `clearFormat` and
/// `clearQuality` set those back to the engine's default.
public typealias RenderSettingsPatch = EmbedPDFBindings.RenderSettingsPatch
/// An image encoding: `.png`, `.webp` or `.bmp`. Stored in the settings,
/// but native rasters are raw pixels and never encoded.
public typealias RenderEncodingFormat = EmbedPDFBindings.RenderEncodingFormat
/// The tile plane's strategy, as the settings hold it.
///
/// `size` is a tile's edge in device pixels (default 512). `maxScale` is the
/// sharpest tiles get, in device pixels a point (default 128): zooming past
/// it stretches them. `prefetch` sets how far around the view tiles load,
/// and `settleMs` how long a zoom rests before tiles redraw (default 150
/// ms).
///
/// `quantize` sets the tile scale levels. `.exact` tiles at the exact scale
/// at rest. `.ladder(widths:)` values are scale levels in device pixels a
/// point, not widths. Under a lattice the lattice's advertised tile scales
/// win; a lattice with no tiles block uses this ladder, else the pyramid 1,
/// 2, 4, 8, 16, 32.
///
/// `bleedPx` is how many device pixels each tile overlaps its neighbors, to
/// hide seams: default 1, and 0 turns it off. It's applied as
/// `bleedPx / scale` points a side, clipped to the page.
///
/// `engageRatio`: tiles engage when the desired device width divided by the
/// width the whole-page picture supplies exceeds it. `nil` is 1.0 for exact
/// whole-page sizes, and 1.25 under a whole-page ladder or a lattice.
public typealias RenderTilesSettings = EmbedPDFBindings.RenderTilesSettings
/// A change to the tile plane: `.off` turns it off, and `.on` merges the
/// ``RenderTilesOptions`` fields you set.
public typealias RenderTilesPatch = EmbedPDFBindings.RenderTilesPatch
/// The tile plane in the settings: `.off`, or `.on` with its
/// ``RenderTilesSettings``.
public typealias RenderTilesSetting = EmbedPDFBindings.RenderTilesSetting
/// The tile fields a ``RenderTilesPatch`` changes. A `nil` field leaves that
/// setting as it is, and `clearEngageRatio` sets `engageRatio` back to the
/// default.
public typealias RenderTilesOptions = EmbedPDFBindings.RenderTilesOptions
/// How far ahead tiles load: `margin` around the view, as a share of the
/// view (default 0.5), and `velocityBias`, which loads further in the
/// direction of the scroll (default `true`).
public typealias RenderPrefetchOptions = EmbedPDFBindings.RenderPrefetchOptions
/// The snapshot tool's settings: `scale`, a snapshot's pixels per point (2
/// is 144 DPI), and the look of the box you drag.
public typealias RenderSnapshotSettings = EmbedPDFBindings.RenderSnapshotSettings
/// A change to the snapshot tool's settings. A `nil` field leaves it as it
/// is. A box you pass replaces the box whole, so a color left `nil` in it
/// goes back to the viewer's accent.
public typealias RenderSnapshotPatch = EmbedPDFBindings.RenderSnapshotPatch
/// The colors of the snapshot tool's box, as `#rrggbb`: `fill` inside and
/// `stroke` for its edge. A `nil` color follows the viewer's accent, the
/// fill at 8%.
public typealias RenderSnapshotBox = EmbedPDFBindings.RenderSnapshotBox
import Foundation

/// Installs the render plugin: `ViewerConfig(render: RenderConfig())`.
///
/// `fullPage` sets the whole-page budget for the renders a view drives, and
/// `debug` logs tile scheduling. `renderPage(_:options:)` ignores the
/// budget and renders at exactly the size you ask for.
public typealias RenderConfig = EmbedPDFBindings.RenderConfig
/// The whole-page picture's budget: `maxWidth`, the widest it may be in
/// device pixels (`nil` is 640), and `quantize`, how its sizes snap (`nil`
/// is `.exact`).
public typealias RenderFullPageOptions = EmbedPDFBindings.RenderFullPageOptions
/// How render sizes snap: `.exact` renders the size asked for, and
/// `.ladder(widths:)` snaps to a few reusable widths. For tiles, the ladder's
/// values are scales in device pixels a point, not widths.
public typealias RenderQuantize = EmbedPDFBindings.RenderQuantize
/// What `RenderCapability.renderPage(_:options:)` draws, and how big.
///
/// `width` is the exact output width in device pixels, and the height keeps
/// the aspect. Without it, `scale` is device pixels a point (`nil` is 1).
/// `rect` draws only that part of the page, in page space (points from the
/// top-left, y down), cut at the page's edge. `rotation` turns the picture
/// clockwise from the page as stored. `includeAnnotations` and
/// `includeFormFields` follow ``RenderCapability``'s layer rule when `nil`.
public typealias RenderPageOptions = EmbedPDFBindings.RenderPageOptions
/// A clockwise turn for a render: `.none`, `.clockwise90`, `.clockwise180`
/// or `.clockwise270`.
public typealias RenderRotation = EmbedPDFBindings.RenderRotation
/// What changed on a page: `.content` (the page itself, so every picture of
/// it is stale), `.annotations` (only pictures that draw annotations) or
/// `.fields` (only pictures that draw form fields).
public typealias RenderInvalidateScope = EmbedPDFBindings.RenderInvalidateScope
/// A page a batch couldn't render, with its error.
public typealias RenderBatchFailure = EmbedPDFBindings.RenderBatchFailure
/// What ``RenderCapability/events`` delivers.
///
/// `.invalidated` names the pages whose pixels changed, from an edit or an
/// `invalidate(_:scope:)` call. `.completed` and `.failed` are a raster
/// resolving or failing, by its cache `key`; an abort or a close sends
/// neither.
public typealias RenderEvent = EmbedPDFBindings.RenderEvent
/// The deployment's render policy: `.continuous` renders any size, and
/// `.lattice` snaps to the render points the server advertises. The local
/// engine is always `.continuous`.
public typealias RenderPolicy = EmbedPDFBindings.RenderPolicy
/// The render points a lattice deployment serves: whole-page widths, tile
/// sizes and scales, annotation appearance scales, and an optional pixel
/// cap. Requests snap up to the nearest point and cap at the largest.
public typealias RenderLatticePolicy = EmbedPDFBindings.RenderLatticePolicy
/// The size a render conforms to: `.scale` (device pixels a point, `nil` is
/// 1), `.width` (exact device pixels), or `.thumbnail`.
public typealias RenderViewport = EmbedPDFBindings.RenderViewport
/// What a view needs to paint: `tiles`, whether the tile plane is on.
public typealias RenderPaintSettings = EmbedPDFBindings.RenderPaintSettings
/// What a view wants of a page.
///
/// `desiredDeviceWidth` is the device pixels across the page's unrotated
/// width. `visibleRect` is the part on screen, in page points (`nil` is the
/// whole page). `velocityX` and `velocityY` are the scroll velocity, which
/// steers prefetch.
public typealias RenderPageViewDemand = EmbedPDFBindings.RenderPageViewDemand
/// One tile a view keeps on screen.
///
/// `key` is stable across plans: fetch its pixels with
/// `RenderViewDemand.tileImage(_:key:)`. `rect` places it, in page points
/// from the top-left, y down. `scale` is its device pixels a point, and `z`
/// stacks it: coarse under fine.
public typealias RenderTileSource = EmbedPDFBindings.RenderTileSource
/// A view's tile plan for a page.
///
/// `engaged` says whether tiles are needed: the whole-page picture is too
/// coarse for the zoom. `paint` lists the tiles to show and `fetching` the
/// keys still loading. `stamp` changes whenever the plan does.
public typealias RenderTilePlan = EmbedPDFBindings.RenderTilePlan

/// A rendered page. `image` owns its pixels: it outlives the document and
/// the viewer.
public struct RenderedPage: @unchecked Sendable {
  /// The width in pixels.
  public let width: Int
  /// The height in pixels.
  public let height: Int
  /// Device pixels per PDF point across the rendered region's rotated width.
  public let scale: Double
  /// Immutable, so sharing it across tasks is safe.
  public let image: CGImage
}

/// One page of a batch.
public struct RenderedPageResult: Sendable {
  /// The page this entry is for.
  public let page: PageRef
  /// The page's image, with its size and the transform it was drawn with.
  public let rendered: RenderedPage
}

/// A batch, best effort per page, each list in input order.
public struct RenderBatchResult: Sendable {
  /// The pages that rendered.
  public let applied: [RenderedPageResult]
  /// The pages that didn't, each with its error.
  public let failed: [RenderBatchFailure]
}

/// A capture's immediate metadata and separate image wait. Keep the viewer
/// alive until the image resolves; returned pixels outlive it.
public struct RenderSnapshot: Sendable {
  /// The page the snapshot was taken on.
  public let page: PageRef
  /// The box taken, in page space: points from the page's top-left, y down.
  public let rect: Rect
  private let handle: RenderSnapshotImageHandle

  init(_ snapshot: EmbedPDFBindings.RenderSnapshot) {
    page = snapshot.page
    rect = snapshot.rect
    handle = snapshot.image
  }

  /// Cancelling this task ends only its wait. Clearing the snapshot or
  /// closing the document cancels a pending capture for every reader.
  public func image() async throws(PDFError) -> RenderedPage {
    let pixels = try await bridgedCancellable { token in
      try await handle.image(cancel: token)
    }
    return try RenderedPage(pixels)
  }
}

/// A document's page rasters. Get one with `PDFViewer.render(for:)`; the
/// viewer needs `ViewerConfig(render: RenderConfig())`. It keeps the viewer
/// alive. After its document closes, every call throws `instance-closed`.
///
/// A picture's layers, `includeAnnotations` and `includeFormFields`, default
/// to ``ContentInclusion/whenPermitted``: annotations when the session may read
/// them (`doc.annotate.read`), form fields when it may read them
/// (`doc.forms.read`) and annotations are not ``ContentInclusion/never``. That is
/// the engine's rule, `resolve_page_layers` in
/// `crates/plugins/render/src/model.rs`. A call that renders throws
/// `permission-denied` for ``ContentInclusion/always`` on a layer the session may
/// not read; `renderEpoch`, `sourceKey` and `RenderViewDemand.setDemand`
/// leave that layer out instead.
public struct RenderCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  /// Encoding preferences are stored; native page images remain raw pixels and this host provides no encoder.
  public func settings() async throws(PDFError) -> RenderSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: RenderSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: RenderHandle
  let viewer: PDFViewer

  /// Whether the session may take a snapshot: it needs `doc.render` and
  /// `doc.content.copy`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canSnapshot() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canSnapshot() }
  }

  /// Read the existing capture without starting a render.
  public func snapshot() async throws(PDFError) -> RenderSnapshot? {
    try await bridged { try await handle.snapshot() }.map(RenderSnapshot.init)
  }

  /// Lets the snapshot go. A capture still rendering is cancelled for every
  /// reader, and ``snapshotChanges`` delivers `nil`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func clearSnapshot() async throws(PDFError) {
    try await bridged { try await handle.clearSnapshot() }
  }

  /// The capture tool's dragged or held box in page points.
  public func snapshotBox(on page: PageRef) async throws(PDFError) -> Rect? {
    try await bridged { try await handle.snapshotBox(page: page) }
  }

  /// Captures and clears (`nil`). Finishes when the document closes.
  public var snapshotChanges: AsyncStream<RenderSnapshot?> {
    viewer.registry.stream { handle.subscribeSnapshots(listener: $0) }
  }

  /// Whether page rasters would be served to this session (`doc.render`).
  public func canRender() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canRender() }
  }

  /// Whether the pages' thumbnails would be served to this session
  /// (`doc.render.thumbnail`, which `doc.render` includes). A session that
  /// may not render pages may still have them.
  public func canRenderThumbnail() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canRenderThumbnail() }
  }

  /// Render one page at exactly the size asked for: `width` device pixels,
  /// or `scale` device pixels a point (1 when neither is given). Throws
  /// `invalid-input` for a size that is not a positive number, `not-found`
  /// for a page not in this document, and `operation-cancelled` when the
  /// task is cancelled.
  public func renderPage(_ page: PageRef, options: RenderPageOptions = RenderPageOptions())
    async throws(PDFError) -> RenderedPage
  {
    try await measured("renderPage") { () async throws(PDFError) in
      let image = try await measured("renderPage.rust") { () async throws(PDFError) in
        try await bridgedCancellable { token in
          try await handle.renderPage(page: page, options: options, cancel: token)
        }
      }
      return try measured("renderPage.cgImage") { () throws(PDFError) in try RenderedPage(image) }
    }
  }

  /// The page's thumbnail: the whole page, 512 pixels on its long side,
  /// sharing the raster cache. Needs only `doc.render.thumbnail`; throws
  /// `permission-denied` without it, otherwise like `renderPage`.
  public func renderThumbnail(
    _ page: PageRef, includeAnnotations: ContentInclusion = .whenPermitted, includeFormFields: ContentInclusion = .whenPermitted
  ) async throws(PDFError) -> RenderedPage {
    try await renderThumbnail(
      page, engineAnnotations: includeAnnotations.engineValue, engineFormFields: includeFormFields.engineValue)
  }

  /// `nil` is ``ContentInclusion/whenPermitted``, `true` ``ContentInclusion/always`` and
  /// `false` ``ContentInclusion/never``.
  @available(*, deprecated, message: "Pass a ContentInclusion: leave it out for nil, .always for true, .never for false.")
  @_disfavoredOverload
  public func renderThumbnail(
    _ page: PageRef, includeAnnotations: Bool? = nil, includeFormFields: Bool? = nil
  ) async throws(PDFError) -> RenderedPage {
    try await renderThumbnail(page, engineAnnotations: includeAnnotations, engineFormFields: includeFormFields)
  }

  private func renderThumbnail(
    _ page: PageRef, engineAnnotations: Bool?, engineFormFields: Bool?
  ) async throws(PDFError) -> RenderedPage {
    let image = try await bridgedCancellable { token in
      try await handle.renderThumbnail(
        page: page, includeAnnotations: engineAnnotations, includeFormFields: engineFormFields, cancel: token)
    }
    return try RenderedPage(image)
  }

  /// Render several pages, `concurrency` at a time. The default, 4, is the
  /// engine's (`DEFAULT_BATCH_CONCURRENCY` in
  /// `crates/plugins/render/src/controller.rs`), and the engine runs 0 as 1.
  /// A page that fails is in `failed`; cancelling the task throws
  /// `operation-cancelled` for the whole batch. A `concurrency` below zero
  /// or past `UInt32.max` throws `invalid-input`.
  public func renderPages(
    _ pages: [PageRef], options: RenderPageOptions = RenderPageOptions(),
    concurrency: Int = 4
  ) async throws(PDFError) -> RenderBatchResult {
    let concurrency: UInt32 = try concurrency.toWire("concurrency")
    return try await renderPages(pages, options: options, wireConcurrency: concurrency)
  }

  /// Renders several pages, taking `concurrency` as a `UInt32?`. `nil` is the
  /// engine's default of 4.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for an option out of range,
  ///   such as a `rect` without a positive area,
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "Pass an Int: renderPages(_:options:concurrency:) takes an Int concurrency. Leave it out for the engine's default of 4.")
  @_disfavoredOverload
  public func renderPages(
    _ pages: [PageRef], options: RenderPageOptions = RenderPageOptions(),
    concurrency: UInt32?
  ) async throws(PDFError) -> RenderBatchResult {
    try await renderPages(pages, options: options, wireConcurrency: concurrency)
  }

  private func renderPages(
    _ pages: [PageRef], options: RenderPageOptions, wireConcurrency concurrency: UInt32?
  ) async throws(PDFError) -> RenderBatchResult {
    let batch = try await bridgedCancellable { token in
      try await handle.renderPages(
        pages: pages, options: options, concurrency: concurrency, cancel: token)
    }
    var applied: [RenderedPageResult] = []
    for entry in batch.applied {
      applied.append(RenderedPageResult(page: entry.page, rendered: try RenderedPage(entry.image)))
    }
    return RenderBatchResult(applied: applied, failed: batch.failed)
  }

  /// The version of the raster these options would produce. It goes up when
  /// the page's pixels change.
  public func renderEpoch(
    _ page: PageRef, includeAnnotations: ContentInclusion = .whenPermitted, includeFormFields: ContentInclusion = .whenPermitted
  ) async throws(PDFError) -> UInt64 {
    try await renderEpoch(
      page, engineAnnotations: includeAnnotations.engineValue, engineFormFields: includeFormFields.engineValue)
  }

  /// `nil` is ``ContentInclusion/whenPermitted``, `true` ``ContentInclusion/always`` and
  /// `false` ``ContentInclusion/never``.
  @available(*, deprecated, message: "Pass a ContentInclusion: leave it out for nil, .always for true, .never for false.")
  @_disfavoredOverload
  public func renderEpoch(_ page: PageRef, includeAnnotations: Bool? = nil, includeFormFields: Bool? = nil) async throws(PDFError)
    -> UInt64
  {
    try await renderEpoch(page, engineAnnotations: includeAnnotations, engineFormFields: includeFormFields)
  }

  private func renderEpoch(_ page: PageRef, engineAnnotations: Bool?, engineFormFields: Bool?) async throws(PDFError)
    -> UInt64
  {
    try await bridged {
      try await handle.renderEpoch(page: page, includeAnnotations: engineAnnotations, includeFormFields: engineFormFields)
    }
  }

  /// Declare that page pixels changed: every page when `pages` is `nil`,
  /// `.content` when `scope` is.
  public func invalidate(_ pages: [PageRef]? = nil, scope: RenderInvalidateScope? = nil)
    async throws(PDFError)
  {
    try await bridged { try await handle.invalidate(pages: pages, scope: scope) }
  }

  /// The deployment's render policy.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func renderPolicy() async throws(PDFError) -> RenderPolicy {
    try await bridged { try await handle.renderPolicy() }
  }

  /// Render at the scale a view shows the page (a `StagePageTransform`'s
  /// `renderScale`), conformed through the policy's render points. With
  /// `thumbnail`, the page's thumbnail instead (`scale` is ignored), which
  /// needs only `doc.render.thumbnail`. Leaving `thumbnail` out is `false`,
  /// as in the engine (`RenderHandle::render_source` in
  /// `crates/plugins/render/src/ffi.rs`).
  public func renderSource(
    _ page: PageRef, scale: Double, includeAnnotations: ContentInclusion = .whenPermitted,
    includeFormFields: ContentInclusion = .whenPermitted, thumbnail: Bool = false
  ) async throws(PDFError) -> RenderedPage {
    try await renderSource(
      page, scale: scale, engineAnnotations: includeAnnotations.engineValue,
      engineFormFields: includeFormFields.engineValue, engineThumbnail: thumbnail)
  }

  /// `nil` layers are ``ContentInclusion/whenPermitted``, `true` ``ContentInclusion/always``
  /// and `false` ``ContentInclusion/never``; a `nil` `thumbnail` is `false`.
  @available(*, deprecated, message: "Pass a ContentInclusion for each layer (leave it out for nil) and a Bool thumbnail (nil is false).")
  @_disfavoredOverload
  public func renderSource(
    _ page: PageRef, scale: Double, includeAnnotations: Bool? = nil, includeFormFields: Bool? = nil,
    thumbnail: Bool? = nil
  ) async throws(PDFError) -> RenderedPage {
    try await renderSource(
      page, scale: scale, engineAnnotations: includeAnnotations, engineFormFields: includeFormFields,
      engineThumbnail: thumbnail)
  }

  private func renderSource(
    _ page: PageRef, scale: Double, engineAnnotations: Bool?, engineFormFields: Bool?, engineThumbnail: Bool?
  ) async throws(PDFError) -> RenderedPage {
    let image = try await bridgedCancellable { token in
      try await handle.renderSource(
        page: page, scale: scale, includeAnnotations: engineAnnotations, includeFormFields: engineFormFields,
        thumbnail: engineThumbnail, cancel: token)
    }
    return try RenderedPage(image)
  }

  /// The identity of the raster `renderSource` would produce, the
  /// thumbnail's with `thumbnail`. Leaving `thumbnail` out is `false`, as in
  /// the engine (`RenderHandle::source_key` in `crates/plugins/render/src/ffi.rs`).
  public func sourceKey(
    _ page: PageRef, scale: Double, includeAnnotations: ContentInclusion = .whenPermitted,
    includeFormFields: ContentInclusion = .whenPermitted, thumbnail: Bool = false
  ) async throws(PDFError) -> String {
    try await sourceKey(
      page, scale: scale, engineAnnotations: includeAnnotations.engineValue,
      engineFormFields: includeFormFields.engineValue, engineThumbnail: thumbnail)
  }

  /// `nil` layers are ``ContentInclusion/whenPermitted``, `true` ``ContentInclusion/always``
  /// and `false` ``ContentInclusion/never``; a `nil` `thumbnail` is `false`.
  @available(*, deprecated, message: "Pass a ContentInclusion for each layer (leave it out for nil) and a Bool thumbnail (nil is false).")
  @_disfavoredOverload
  public func sourceKey(
    _ page: PageRef, scale: Double, includeAnnotations: Bool? = nil, includeFormFields: Bool? = nil,
    thumbnail: Bool? = nil
  ) async throws(PDFError) -> String {
    try await sourceKey(
      page, scale: scale, engineAnnotations: includeAnnotations, engineFormFields: includeFormFields,
      engineThumbnail: thumbnail)
  }

  private func sourceKey(
    _ page: PageRef, scale: Double, engineAnnotations: Bool?, engineFormFields: Bool?, engineThumbnail: Bool?
  ) async throws(PDFError) -> String {
    try await bridged {
      try await handle.sourceKey(
        page: page, scale: scale, includeAnnotations: engineAnnotations, includeFormFields: engineFormFields,
        thumbnail: engineThumbnail)
    }
  }

  /// The size a render at `scale` would actually use, after the policy's
  /// render points and the whole-page budget.
  ///
  /// - Parameters:
  ///   - page: The page whose width the scale converts against.
  ///   - scale: Device pixels a point.
  /// - Throws: ``PDFError/Code/notFound`` for a page the document doesn't
  ///   have, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func conformViewport(_ page: PageRef, scale: Double) async throws(PDFError) -> RenderViewport {
    try await bridged { try await handle.conformViewport(page: page, scale: scale) }
  }

  /// What a view needs to paint the pages, such as whether tiles are on.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func paintSettings() async throws(PDFError) -> RenderPaintSettings {
    try await bridged { try await handle.paintSettings() }
  }

  /// A view's tile surface. Pair with `dispose()`.
  public func viewDemand(_ viewId: String) async throws(PDFError) -> RenderViewDemand {
    RenderViewDemand(handle: try await bridged { try await handle.createViewDemand(viewId: viewId) }, render: self)
  }

  /// Invalidations, and rasters resolving or failing. Finishes when the
  /// document closes (at once if it already has) or the viewer is destroyed.
  /// Each read is a new subscription.
  public var events: AsyncStream<RenderEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

/// One view's tile plane over a document's pages.
public struct RenderViewDemand: Sendable {
  let handle: RenderViewDemandHandle
  let render: RenderCapability

  /// What this view wants for a page right now. The layers follow
  /// ``RenderCapability``'s rule.
  public func setDemand(
    _ page: PageRef, _ demand: RenderPageViewDemand, includeAnnotations: ContentInclusion = .whenPermitted,
    includeFormFields: ContentInclusion = .whenPermitted
  ) async throws(PDFError) {
    try await setDemand(
      page, demand, engineAnnotations: includeAnnotations.engineValue, engineFormFields: includeFormFields.engineValue)
  }

  /// `nil` is ``ContentInclusion/whenPermitted``, `true` ``ContentInclusion/always`` and
  /// `false` ``ContentInclusion/never``.
  @available(*, deprecated, message: "Pass a ContentInclusion: leave it out for nil, .always for true, .never for false.")
  @_disfavoredOverload
  public func setDemand(_ page: PageRef, _ demand: RenderPageViewDemand, includeAnnotations: Bool? = nil, includeFormFields: Bool? = nil) async throws(PDFError) {
    try await setDemand(page, demand, engineAnnotations: includeAnnotations, engineFormFields: includeFormFields)
  }

  private func setDemand(
    _ page: PageRef, _ demand: RenderPageViewDemand, engineAnnotations: Bool?, engineFormFields: Bool?
  ) async throws(PDFError) {
    try await bridged { try await handle.setDemand(page: page, demand: demand, includeAnnotations: engineAnnotations, includeFormFields: engineFormFields) }
  }

  /// The page's tile plan under this view's demand. It has no side effect.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func plan(_ page: PageRef) async throws(PDFError) -> RenderTilePlan {
    try await bridged { try await handle.plan(page: page) }
  }

  /// `nil` for a key the current plan doesn't paint.
  public func tileImage(_ page: PageRef, key: String) async throws(PDFError) -> RenderedPage? {
    guard let image = try await bridged({ try await handle.tileImage(page: page, key: key) }) else { return nil }
    return try RenderedPage(image)
  }

  /// Tells the plane a planned tile is on screen.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func markPainted(_ page: PageRef, key: String) async throws(PDFError) { try await bridged { try await handle.markPainted(page: page, key: key) } }
  /// Tells the plane a tile left the screen.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func markUnpainted(_ page: PageRef, key: String) async throws(PDFError) { try await bridged { try await handle.markUnpainted(page: page, key: key) } }
  /// Stops tiling the page for this view: cancels its tile fetches and drops
  /// its bookkeeping. Rasters already rendered stay cached.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func release(_ page: PageRef) async throws(PDFError) { try await bridged { try await handle.release(page: page) } }
  /// Drops this view's reference to its surface. The last reference
  /// releases every page of the view.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func dispose() async throws(PDFError) { try await bridged { try await handle.dispose() } }
}

extension RenderedPage {
  /// Wrap the owned pixels in a `CGImage`. `CGDataProvider` retains the
  /// buffer, so the image depends on nothing in Rust.
  init(_ rendered: RenderedImage) throws(PDFError) {
    let alpha: CGImageAlphaInfo =
      switch rendered.format {
      // Memory order R, G, B, A with straight alpha.
      case .rgba8: .last
      }
    guard
      let provider = CGDataProvider(data: rendered.pixels as CFData),
      let space = CGColorSpace(name: CGColorSpace.sRGB),
      let image = CGImage(
        width: Int(rendered.width), height: Int(rendered.height), bitsPerComponent: 8,
        bitsPerPixel: 32, bytesPerRow: Int(rendered.stride), space: space,
        bitmapInfo: CGBitmapInfo(rawValue: alpha.rawValue), provider: provider, decode: nil,
        shouldInterpolate: true, intent: .defaultIntent)
    else {
      throw PDFError(
        name: "InvalidState", code: .invalidState,
        detail: "Core Graphics refused a \(rendered.width)x\(rendered.height) raster")
    }
    self.init(
      width: Int(rendered.width), height: Int(rendered.height), scale: rendered.scale,
      image: image)
  }
}

extension EventRelay: RenderEventListener where Event == RenderEvent {
  func onEvent(event: RenderEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension EventRelay: RenderSnapshotListener where Event == RenderSnapshot? {
  func onSnapshot(snapshot: EmbedPDFBindings.RenderSnapshot?) {
    continuation.yield(snapshot.map(RenderSnapshot.init))
  }

  func onEnd() { continuation.finish() }
}

extension PDFViewer {
  /// The page rasters of an open document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.render` isn't
  ///   set, ``PDFError/Code/notFound`` when the viewer has no such document,
  ///   ``PDFError/Code/notReady`` when it hasn't finished opening, or
  ///   ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func render(for document: DocumentInfo) async throws(PDFError) -> RenderCapability {
    let handle = try await bridged { try await host.render(documentId: document.id) }
    return RenderCapability(handle: handle, viewer: self)
  }

  /// The page rasters of an open document, under its old name.
  ///
  /// - Throws: As `render(for:)` does.
  @available(*, deprecated, renamed: "render(for:)")
  public func render(in document: DocumentInfo) async throws(PDFError) -> RenderCapability {
    try await render(for: document)
  }
}
