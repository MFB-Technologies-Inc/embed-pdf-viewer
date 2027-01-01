import EmbedPDF
import SwiftUI

/// A scrolling, zooming reader over a document's stage. Each visible page
/// sits where the stage put it and renders at the stage's render scale.
/// Past ``StageReaderModel/maxPagePixels`` the whole-page image stays at
/// its capped scale and detail tiles cover the page's visible part once a
/// zoom settles (``StageReaderModel/drawsDetailTiles``).
///
/// A model made with an `InteractionCapability` also gets the reader's
/// touches as pointer input. A drag pans under the default tool and goes to
/// the active tool under any other
/// (``StageReaderModel/forwardsDrags``); the route is chosen when the drag
/// starts and holds until it ends. A tap goes to the hub as
/// ``StageReaderModel/tapped(at:)`` when its touch pans, and as the
/// forwarded drag's own down and up when it does not; a quick tap under a
/// tool can arrive both ways. A forwarded drag the
/// system cancels is cancelled at the hub too, so the tool does not commit
/// it, and so is one a pinch joins: its first finger draws nothing.
///
/// The tap is not masked and does not yield to a page overlay by itself. A
/// tap an overlay's own gesture handles reaches
/// ``StageReaderModel/tapped(at:)`` as well, with
/// ``StageReaderModel/isPanEnabled`` true or false, so a link under the
/// overlay activates and the default tool sees the tap. An overlay keeps its
/// taps by reporting them through `overlayTakesTap`: a tap it reports
/// reaches neither ``StageReaderModel/tapped(at:)`` nor
/// ``StageReaderModel/doubleTapped(at:)``. A drag the active tool takes goes
/// to the tool whatever the overlay reports.
///
/// On macOS, a mouse wheel or trackpad scroll over the reader moves the
/// pages in any tool mode. A wheel the stage hands off through
/// `scrollChaining` goes to the view around the reader.
///
/// The view observes a `StageReaderModel` and runs its `task()`, so an app
/// doesn't run it again.
///
/// Open web links from the stage reader.
///
/// @Snippet(path: "EmbedPDF/Snippets/Reference/ReaderComponents", slice: "links")
public struct StageReaderView<PageOverlay: View>: View {
  let model: StageReaderModel
  let pageOverlay: (StageVisiblePage) -> PageOverlay
  let overlayTakesTap: @MainActor (StageVisiblePage, CGPoint) -> Bool
  let onLinkActivation: @MainActor (LinkActivation) -> Void
  /// Drawn under each page's image; `nil` draws nothing there and leaves
  /// the image's spinner. Set by ``pageBackground(_:)``.
  private var background: ((StageVisiblePage) -> AnyView)?
  /// Set by ``onPagePhase(_:)``.
  private var onPhase: (@MainActor (StageVisiblePage, PageImageView.Phase) -> Void)?
  @Environment(\.displayScale) private var displayScale
  /// Where the open drag goes, chosen at its first change.
  private enum DragRoute { case pan, tool }
  /// The open drag's route, or `nil` when no drag is open.
  @State private var drag: DragRoute?
  /// Whether the current touch's drag went to the tool, which then has its
  /// down and up already. Outlives `drag` by one turn so the tap that ends
  /// with the drag reads the route the touch began with, not the tool as it
  /// is by then.
  @State private var touchForwarded = false
  /// True while a drag is down. SwiftUI resets it when it cancels the
  /// gesture without calling `onEnded`.
  @GestureState private var touching = false
  /// Whether a pinch has changed and not ended.
  @State private var pinchOpen = false
  /// True while a pinch is down. SwiftUI resets it when it cancels the
  /// gesture without calling `onEnded`.
  @GestureState private var pinching = false

  /// A reader that lays `pageOverlay` over each visible page, in the page's
  /// frame with its origin at the page's top left.
  /// `StageVisiblePage.viewportPoint(_:)` turns a point in it into a
  /// viewport point. The overlay's own gestures take priority over the
  /// reader's drag, whether that drag pans or goes to the active tool; set
  /// ``StageReaderModel/isPanEnabled`` to false when the overlay needs
  /// every touch that would pan. They do not take priority over the
  /// reader's tap: a tap the overlay handles still goes to the hub, where a
  /// link under it activates, unless `overlayTakesTap` reports it.
  ///
  /// `overlayTakesTap` says whether the overlay of a page takes a tap at a
  /// point in the page's frame, with its origin at the page's top left. The
  /// reader asks it when a tap or a double tap ends on a visible page, and
  /// one it returns true for neither goes to the hub nor zooms. By default
  /// the overlay takes none. For an overlay that holds a ``FormLayer``,
  /// answer with ``FormLayer/takesTap(at:on:info:model:passesTouches:)``.
  ///
  /// `onLinkActivation` receives each of the model's
  /// ``StageReaderModel/linkActivations`` while the view is shown. For
  /// `.uri`, check the scheme, show the destination and ask before opening
  /// it. For `.openedUri`, the viewer queued the
  /// address for its `ViewerURIOpener`. Don't open it again.
  public init(
    model: StageReaderModel, @ViewBuilder pageOverlay: @escaping (StageVisiblePage) -> PageOverlay,
    overlayTakesTap: @escaping @MainActor (StageVisiblePage, CGPoint) -> Bool = { _, _ in false },
    onLinkActivation: @escaping @MainActor (LinkActivation) -> Void = { _ in }
  ) {
    self.model = model
    self.pageOverlay = pageOverlay
    self.overlayTakesTap = overlayTakesTap
    self.onLinkActivation = onLinkActivation
  }

  public var body: some View {
    ModelScope(model: model) { model in
      GeometryReader { geometry in
        ZStack(alignment: .topLeading) {
          // Performance: this body reads `visiblePages`, which changes with
          // every camera event, so each step of a pan or a pinch evaluates
          // every visible page's row again and calls `pageOverlay` for each.
          // It bites with an overlay that is costly to build. Page positions
          // in content space under one offset for the camera leave the rows
          // unchanged through a pan.
          ForEach(model.visiblePages, id: \.page.pageObjectNumber) { page in
            ZStack(alignment: .topLeading) {
              if let background { background(page) }
              StagePageLayers(page: page, model: model, showsSpinner: background == nil, onPhase: onPhase)
              pageOverlay(page)
            }
            .frame(
              width: page.transform.viewWidth, height: page.transform.viewHeight, alignment: .topLeading)
            .offset(x: page.screenX, y: page.screenY)
          }
        }
        .frame(width: geometry.size.width, height: geometry.size.height, alignment: .topLeading)
        .clipped()
        .contentShape(Rectangle())
        // Masked rather than `gesture(_:isEnabled:)`, which needs iOS 18
        // while the package supports iOS 17. Overlay gestures stay live
        // either way. A drag the active tool takes is live with the pan off.
        .gesture(
          DragGesture(minimumDistance: 0)
            .updating($touching) { _, touching, _ in touching = true }
            .onChanged { value in dragChanged(value, model: model) }
            .onEnded { value in dragEnded(value, model: model) },
          including: model.isPanEnabled || model.forwardsDrags ? .all : .subviews
        )
        .onChange(of: touching) { _, touching in
          // After the turn `onEnded` runs in, so a drag that ended is not
          // taken for one SwiftUI dropped.
          if !touching { Task { dragDropped(model: model) } }
        }
        .simultaneousGesture(
          MagnifyGesture()
            .updating($pinching) { _, pinching, _ in pinching = true }
            .onChanged { value in
              pinchOpen = true
              model.magnifyChanged(value.magnification, at: value.startLocation)
            }
            .onEnded { _ in
              pinchOpen = false
              Task { await model.magnifyEnded() }
            }
        )
        .onChange(of: pinching) { _, pinching in
          // After the turn `onEnded` runs in, as for the drag.
          if !pinching { Task { pinchDropped(model: model) } }
        }
        // Simultaneous: the zero-distance drag above recognizes on touch-down
        // and would otherwise win every tap. Masked while the model's
        // double-tap zoom is off, so a double tap starts nothing.
        .simultaneousGesture(
          SpatialTapGesture(count: 2, coordinateSpace: .local)
            .onEnded { value in
              guard !overlayTook(value.location, model: model) else { return }
              Task { await model.doubleTapped(at: value.location) }
            },
          including: Self.doubleTapMask(for: model.doubleTapZoom)
        )
        // A forwarded drag has already sent this touch's down and up; a
        // second pair would be a second tap.
        .simultaneousGesture(
          SpatialTapGesture(count: 1, coordinateSpace: .local)
            .onEnded { value in
              guard !touchForwarded, !overlayTook(value.location, model: model) else { return }
              model.tapped(at: value.location)
            }
        )
        #if os(macOS)
        .background(ScrollWheelRouting { sample in
          await model.wheelScrolled(dx: sample.dx, dy: sample.dy, timeMs: sample.timeMs)
        })
        #endif
        .task { await model.task() }
        .task {
          for await activation in model.linkActivations { onLinkActivation(activation) }
        }
        .task(id: geometry.size) { await model.sizeChanged(geometry.size, displayScale: displayScale) }
      }
    }
  }

  /// Where the reader's double-tap gesture is live under `policy`: only in
  /// subviews, such as overlays, under ``StageReaderModel/DoubleTapZoom/off``,
  /// so the reader's own double tap starts nothing, and everywhere otherwise.
  package static func doubleTapMask(for policy: StageReaderModel.DoubleTapZoom) -> GestureMask {
    policy == .off ? .subviews : .all
  }

  /// The topmost of `pages` drawn at `point` in the viewport, and the point
  /// in that page's frame, or `nil` when no page is there.
  package static func page(at point: CGPoint, in pages: [StageVisiblePage])
    -> (page: StageVisiblePage, local: CGPoint)?
  {
    // A later page draws over an earlier one.
    let page = pages.last { page in
      CGRect(
        x: page.screenX, y: page.screenY, width: page.transform.viewWidth, height: page.transform.viewHeight
      ).contains(point)
    }
    return page.map { ($0, CGPoint(x: point.x - $0.screenX, y: point.y - $0.screenY)) }
  }

  /// Whether the page overlay under `point` takes a tap there.
  private func overlayTook(_ point: CGPoint, model: StageReaderModel) -> Bool {
    guard let hit = Self.page(at: point, in: model.visiblePages) else { return false }
    return overlayTakesTap(hit.page, hit.local)
  }

  /// Routes a drag's change. The first one picks the route, and a
  /// forwarded drag opens with a down where the touch began.
  private func dragChanged(_ value: DragGesture.Value, model: StageReaderModel) {
    let route = drag ?? (model.forwardsDrags ? .tool : .pan)
    let opening = drag == nil
    drag = route
    if opening { touchForwarded = route == .tool }
    switch route {
    case .pan:
      // Performance: three tasks per drag change: this one and the two
      // `SerialCalls` makes for it. After the gesture's begin has returned,
      // the model's pan step never suspends, so a synchronous model call
      // for a change in an open gesture needs no task.
      Task { await model.dragChanged(translation: value.translation) }
    case .tool:
      if opening { model.pointerDown(at: value.startLocation) }
      if !opening || value.location != value.startLocation { model.pointerMoved(to: value.location) }
    }
  }

  private func dragEnded(_ value: DragGesture.Value, model: StageReaderModel) {
    let route = drag ?? .pan
    drag = nil
    // After the turn this touch's tap ends in.
    Task { if drag == nil { touchForwarded = false } }
    switch route {
    case .pan:
      Task { await model.dragEnded(velocity: value.velocity) }
    case .tool:
      model.pointerUp(at: value.location)
    }
  }

  /// Ends a pinch SwiftUI cancelled without calling `onEnded`, so the zoom
  /// settles and the next pinch starts from a magnification of 1.
  private func pinchDropped(model: StageReaderModel) {
    guard pinchOpen else { return }
    pinchOpen = false
    Task { await model.magnifyCancelled() }
  }

  /// Closes a drag SwiftUI cancelled without calling `onEnded`, whatever
  /// took it: a system gesture, the app leaving the foreground, or the mask
  /// when ``StageReaderModel/isPanEnabled`` turns false. A forwarded one is
  /// cancelled at the hub. A pan is ended with no fling, so the stage
  /// gesture closes and the next drag pans from its own start. In the mask
  /// case the model has already ended the pan, and this second end finds no
  /// gesture open.
  private func dragDropped(model: StageReaderModel) {
    guard let route = drag else { return }
    drag = nil
    touchForwarded = false
    switch route {
    case .pan:
      // Performance: when the mask cut the pan off, the model's own end has
      // already run, and this one repeats its `currentPageIndex` read and
      // refresh: three stage round trips for each pan dropped that way.
      // Skipping the reads in the model when no gesture was open removes
      // them.
      Task { await model.dragCancelled() }
    case .tool:
      model.pointerCancelled()
    }
  }
}

extension StageReaderView {
  /// The reader with `background` drawn under each visible page's image, in
  /// the page's frame with its origin at the page's top left, as the page
  /// overlay is laid out.
  ///
  /// While a page renders, its background shows in place of the spinner
  /// the reader shows by default, and once the image lands the image covers
  /// it. A page whose first render fails shows its error over the
  /// background; a later render that fails keeps the image already shown. A
  /// white shape with a shadow, for instance, reads as paper during a fast
  /// scroll where a spinner reads as a slow app, and the shadow stays around
  /// the page once it renders. The background takes no touches from the
  /// reader's gestures beyond what its own views take.
  public func pageBackground<Background: View>(
    @ViewBuilder _ background: @escaping (StageVisiblePage) -> Background
  ) -> StageReaderView {
    var reader = self
    reader.background = { AnyView(background($0)) }
    return reader
  }

  /// The reader calling `action` with each ``PageImageView/Phase`` of each
  /// visible page's whole-page render, and the page it is for.
  ///
  /// The phases are ``PageImageView``'s: `.began` as a render starts,
  /// `.painted` as its image replaces the one shown, and `.settled` as it
  /// returns uncancelled. A page renders again when it zooms across a width
  /// band, when its pixels are invalidated, and when it comes back into
  /// view, so one page reports many renders. `action` runs on the main
  /// actor while the view's body is not being evaluated.
  ///
  /// The page comes as the model shows it when the phase is reported, so
  /// its layout is current even when the page moved while it rendered. A
  /// page that has left the view by then comes as it was laid out when its
  /// render began.
  public func onPagePhase(
    _ action: @escaping @MainActor (StageVisiblePage, PageImageView.Phase) -> Void
  ) -> StageReaderView {
    var reader = self
    reader.onPhase = action
    return reader
  }
}

extension StageReaderView where PageOverlay == EmptyView {
  /// A reader with no page overlay. `onLinkActivation` receives each of the
  /// model's ``StageReaderModel/linkActivations`` while the view is shown.
  public init(model: StageReaderModel, onLinkActivation: @escaping @MainActor (LinkActivation) -> Void = { _ in }) {
    self.init(model: model, pageOverlay: { _ in EmptyView() }, onLinkActivation: onLinkActivation)
  }
}

/// A visible page's whole-page image with its detail tiles over it, laid
/// out unrotated at the page's content size and then turned with the page
/// about the frame's centre into its footprint, as the overlays place page
/// points. The image renders unrotated, as the tiles do, so both turn once,
/// together.
package struct StagePageLayers: View {
  let page: StageVisiblePage
  let model: StageReaderModel
  /// Whether the image shows its spinner while it renders; `false` leaves
  /// that space clear, for a background under it.
  let showsSpinner: Bool
  let onPhase: (@MainActor (StageVisiblePage, PageImageView.Phase) -> Void)?

  package init(
    page: StageVisiblePage, model: StageReaderModel, showsSpinner: Bool = true,
    onPhase: (@MainActor (StageVisiblePage, PageImageView.Phase) -> Void)? = nil
  ) {
    self.page = page
    self.model = model
    self.showsSpinner = showsSpinner
    self.onPhase = onPhase
  }

  package var body: some View {
    let transform = page.transform
    ZStack(alignment: .topLeading) {
      pageImage
        .frame(width: transform.contentWidth, height: transform.contentHeight)
      if let tiles = model.detailTiles[page.page], let tileModel = model.tiledPageModel(for: page.page) {
        detailTiles(tiles, model: tileModel, revision: model.renderRevision(for: page.page))
      }
    }
    .frame(width: transform.contentWidth, height: transform.contentHeight, alignment: .topLeading)
    .rotationEffect(.degrees(transform.rotation))
    .frame(width: transform.viewWidth, height: transform.viewHeight)
  }

  /// What the whole-page image renders with.
  package var pageImageOptions: RenderPageOptions {
    PageImageView.renderOptions(scale: pageImageScale, isOnScreen: true)
  }

  /// Whether any of the page is on screen. The stage lays out pages past
  /// each end of the viewport ahead of a scroll, with an empty visible
  /// rect.
  private var isOnScreen: Bool { page.visibleRect.width > 0 && page.visibleRect.height > 0 }

  /// The page's render scale. A page off screen is capped to
  /// ``StageReaderModel/maxOffScreenPagePixels``, so it renders as it will
  /// show at the default zoom and renders within that budget at a deep
  /// one. A page whose scale changes keeps its image up while the new one
  /// renders, and keeps it if that render fails.
  private var pageImageScale: Double {
    StageReaderModel.renderScale(for: page, zooming: model.isZooming, onScreen: isOnScreen)
  }

  /// The whole-page image, with a clear space in place of its spinner when
  /// a background shows under it.
  private var pageImage: PageImageView {
    let scale = pageImageScale
    let revision = model.renderRevision(for: page.page)
    let pageRef = page.page
    let model = model
    let onPresented: @MainActor (UInt64) -> Void = { revision in
      model.pagePresented(pageRef, revision: revision)
    }
    var onPhase: (@MainActor (PageImageView.Phase) -> Void)?
    if let report = self.onPhase {
      // A render's task keeps the closure it started with, so the page is
      // looked up as each phase lands, not taken from when it began.
      let page = page
      onPhase = { phase in report(model.visiblePages.first { $0.page == pageRef } ?? page, phase) }
    }
    guard !showsSpinner else {
      return PageImageView(
        render: model.render, page: pageRef, scale: scale, revision: revision, onPresented: onPresented,
        onPhase: onPhase)
    }
    // The background shows through while the page renders.
    return PageImageView(
      render: model.render, page: pageRef, scale: scale, revision: revision, onPresented: onPresented,
      onPhase: onPhase
    ) { Color.clear }
  }

  /// The page's detail tiles over its whole-page image, at the page's
  /// content size. While a pinch runs the tiles' demand holds still, so
  /// they scale with the frame and start no render.
  // Performance: a pan at deep zoom changes the visible rect at each step,
  // and each change restarts the tile model's update: a demand call and a
  // new poll loop, though the engine holds fetches back for its 150 ms
  // settle. It bites on a long slow pan. Snapping the rect outward to the
  // tile grid restarts it only as the pan crosses a tile.
  private func detailTiles(_ tiles: StageDetailTiles, model: TiledPageModel, revision: UInt64) -> some View {
    let transform = page.transform
    let size = StageReaderModel.pointSize(of: page)
    // The whole-page image's scale at the tiles' own: its cap, as they
    // exist only past it. Unlike the image's, it holds still through a
    // pinch, as the tiles' demand does.
    let baseScale = StageReaderModel.renderScale(
      tiles.deviceScale, contentWidth: size.width, contentHeight: size.height)
    return TiledPageImage(
      model: model,
      unrotatedSize: size,
      deviceScale: tiles.deviceScale, visibleRect: tiles.visibleRect,
      revision: Int(truncatingIfNeeded: revision), showsBase: false, baseScale: baseScale,
      shownRevision: Int(truncatingIfNeeded: self.model.presentedRevision(for: page.page)),
      releasesOnDisappear: false)
      .frame(width: transform.contentWidth, height: transform.contentHeight)
      .allowsHitTesting(false)
  }
}
