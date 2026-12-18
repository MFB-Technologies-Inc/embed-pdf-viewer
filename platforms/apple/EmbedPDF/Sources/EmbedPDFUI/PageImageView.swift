import EmbedPDF
import SwiftUI

/// Renders one PDF page as a SwiftUI image with loading and error states.
///
/// The task restarts when page, scale, visibility or revision changes.
/// Cancelled results are ignored. The previous image stays visible during
/// scale or revision updates. Render failures show an error only when no image is already held.
/// The image is decorative: hosts should provide a page accessibility label
/// and any accessible document text needed by their interface.
///
/// The view observes no model: it takes the document's `RenderCapability`
/// and renders the page itself.
///
/// Track the page's visibility as the reader scrolls.
///
/// @Snippet(path: "EmbedPDF/Snippets/Reference/ReaderComponents", slice: "pageImage")
public struct PageImageView: View {
  /// Main-actor notifications for one render of the page, the same
  /// vocabulary `TiledPageImage` reports.
  ///
  /// For a page image, `.began` comes as the render starts, `.painted` when
  /// its image replaces the one shown (just before `onPresented`), and
  /// `.settled` when the render's task returns without being cancelled,
  /// after a failure as well as a success. A cancelled render sends nothing
  /// after `.began`.
  public typealias Phase = TiledPageImage.Phase

  let render: RenderCapability
  let page: PageRef
  let scale: Double
  let isOnScreen: Bool
  let revision: UInt64
  let onPresented: (@MainActor (UInt64) -> Void)?
  let onPhase: (@MainActor (Phase) -> Void)?
  /// Shown while no image is held and no error either; `nil` is the
  /// spinner.
  let placeholder: AnyView?
  @State private var rendered: RenderedPage?
  @State private var error: PDFError?
  @State private var renderedPage: PageRef?
  @Environment(\.pageRenderReturned) private var renderReturned: (@MainActor (PageRef) async -> Void)?

  /// Creates a page image whose raster resolution follows its visibility.
  ///
  /// - Parameters:
  ///   - render: Render capability for the page's open document.
  ///   - page: Stable page reference belonging to that document.
  ///   - scale: Positive device pixels per PDF point for an on-screen page.
  ///   - isOnScreen: Whether to use `scale`; defaults to `true`. When `false`,
  ///     renders at `PageRenderResolution.offScreenDeviceWidth` instead.
  ///   - revision: A presentation revision from render invalidations; defaults to zero.
  ///   - onPresented: Called with `revision` each time a render made for it
  ///     replaces the image shown; defaults to `nil`. An overlay that draws
  ///     what the next render will show keeps drawing it until then.
  ///
  /// Lazy scroll hosts can drive visibility with
  /// ``SwiftUICore/View/trackingScrollVisibility(_:)``. Change `revision` when
  /// Rust invalidates the page pixels. Recreate the view identity when switching
  /// render capabilities between documents.
  public init(
    render: RenderCapability, page: PageRef, scale: Double, isOnScreen: Bool = true, revision: UInt64 = 0,
    onPresented: (@MainActor (UInt64) -> Void)? = nil
  ) {
    self.init(
      render: render, page: page, scale: scale, isOnScreen: isOnScreen, revision: revision,
      onPresented: onPresented, onPhase: nil, placeholder: nil)
  }

  /// Creates a page image that reports each ``Phase`` of every render to
  /// `onPhase`.
  ///
  /// The other parameters are those of
  /// ``init(render:page:scale:isOnScreen:revision:onPresented:)``.
  /// `onPhase` has no default, so a call that leaves it out picks that
  /// initializer.
  public init(
    render: RenderCapability, page: PageRef, scale: Double, isOnScreen: Bool = true, revision: UInt64 = 0,
    onPresented: (@MainActor (UInt64) -> Void)? = nil, onPhase: (@MainActor (Phase) -> Void)?
  ) {
    self.init(
      render: render, page: page, scale: scale, isOnScreen: isOnScreen, revision: revision,
      onPresented: onPresented, onPhase: onPhase, placeholder: nil)
  }

  /// Creates a page image that shows `placeholder` in place of the spinner
  /// until its first image lands.
  ///
  /// The parameters other than `placeholder` are those of
  /// ``init(render:page:scale:isOnScreen:revision:onPresented:onPhase:)``,
  /// and `onPhase` defaults to `nil` here.
  /// The placeholder fills the view while no image is held: before the
  /// first render lands and after a switch to another page. A failed render
  /// with no image held still shows the error. A blank page shape, for
  /// instance, reads as paper during a fast scroll where a spinner reads as
  /// a slow app.
  public init<Placeholder: View>(
    render: RenderCapability, page: PageRef, scale: Double, isOnScreen: Bool = true, revision: UInt64 = 0,
    onPresented: (@MainActor (UInt64) -> Void)? = nil, onPhase: (@MainActor (Phase) -> Void)? = nil,
    @ViewBuilder placeholder: () -> Placeholder
  ) {
    self.init(
      render: render, page: page, scale: scale, isOnScreen: isOnScreen, revision: revision,
      onPresented: onPresented, onPhase: onPhase, placeholder: AnyView(placeholder()))
  }

  private init(
    render: RenderCapability, page: PageRef, scale: Double, isOnScreen: Bool, revision: UInt64,
    onPresented: (@MainActor (UInt64) -> Void)?, onPhase: (@MainActor (Phase) -> Void)?, placeholder: AnyView?
  ) {
    self.render = render
    self.page = page
    self.scale = scale
    self.isOnScreen = isOnScreen
    self.revision = revision
    self.onPresented = onPresented
    self.onPhase = onPhase
    self.placeholder = placeholder
  }

  /// The current page image, placeholder or loading indicator, or render error.
  public var body: some View {
    Group {
      if let rendered {
        Image(decorative: rendered.image, scale: rendered.scale)
          .resizable()
          .aspectRatio(contentMode: .fit)
      } else if let error {
        ContentUnavailableView(
          "Page unavailable", systemImage: "doc", description: Text(error.detail))
      } else if let placeholder {
        placeholder
      } else {
        ProgressView()
      }
    }
    .task(id: TaskID(page: page, scale: scale, isOnScreen: isOnScreen, revision: revision)) { await task() }
  }

  private struct TaskID: Hashable {
    let page: PageRef
    let scale: Double
    let isOnScreen: Bool
    let revision: UInt64
  }

  private func task() async {
    if renderedPage != page {
      rendered = nil
      renderedPage = nil
    }
    error = nil
    onPhase?(.began)
    do {
      let image = try await render.renderPage(page, options: Self.renderOptions(scale: scale, isOnScreen: isOnScreen))
      await renderReturned?(page)
      // A newer task owns the view now; this result is for a page or scale
      // or revision it no longer shows.
      guard !Task.isCancelled else { return }
      rendered = image
      renderedPage = page
      onPhase?(.painted)
      onPresented?(revision)
    } catch {
      guard !Task.isCancelled else { return }
      self.error = error
    }
    onPhase?(.settled)
  }
}

extension PageImageView {
  /// The options a page image renders with: `scale` while it is on screen,
  /// ``PageRenderResolution/offScreenDeviceWidth`` across otherwise.
  package static func renderOptions(scale: Double, isOnScreen: Bool) -> RenderPageOptions {
    isOnScreen
      ? RenderPageOptions(scale: scale)
      : RenderPageOptions(width: PageRenderResolution.offScreenDeviceWidth)
  }
}

extension EnvironmentValues {
  /// Runs in a ``PageImageView`` render after its image returns and before
  /// the view shows it, with the page rendered. Tests hold it so the page
  /// can change first.
  package var pageRenderReturned: (@MainActor (PageRef) async -> Void)? {
    get { self[PageRenderReturnedKey.self] }
    set { self[PageRenderReturnedKey.self] = newValue }
  }
}

private struct PageRenderReturnedKey: EnvironmentKey {
  static let defaultValue: (@MainActor (PageRef) async -> Void)? = nil
}
