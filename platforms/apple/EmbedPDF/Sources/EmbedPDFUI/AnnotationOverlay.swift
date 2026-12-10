import EmbedPDF
import EmbedPDFModels
import SwiftUI

/// Draws the annotations being made on one page a stage shows: a stroke
/// while it is drawn, a markup or placement preview, and a committed
/// drawing until the page's image shows it.
///
/// The overlay loads its page into `model` while it shows, laid out for the
/// page's zoom and turn, and unloads it when it goes. It draws what
/// `AnnotationOverlayModel.items(on:)` returns, mapped from page points by
/// `StageVisiblePage.pageToLocal(info:)`, so size it to the page and place
/// it over the page's image. It does not run `model`: one model serves
/// every page, so run its `start()` once, as `PDFReaderView` does.
///
/// Each item draws at its opacity, its nodes turned by the item's frame
/// rotation about the frame's centre. Each node fills and then strokes as
/// its paint says, clipped to its clip rect. A node's blend mode blends it
/// with the page under the overlay: nodes of one blend mode draw together
/// in their own layer, so the order between nodes of different blend modes
/// is the order each mode first appears. A colour is read as CSS; one it
/// can't read draws nothing.
///
/// The overlay is decoration only. It is hidden from accessibility and
/// takes no touches, so a reader still forwards them to the pointer hub.
public struct AnnotationOverlay: View {
  let model: AnnotationOverlayModel
  let visiblePage: StageVisiblePage
  let info: PageInfo

  /// Creates an overlay for a page a stage shows, turned as the stage turns
  /// it, view rotation included.
  ///
  /// - Parameters:
  ///   - info: The page's `PageInfo`, for its unrotated size.
  ///   - model: The document's overlay model.
  ///   - visiblePage: The same page as the stage reports it.
  public init(info: PageInfo, model: AnnotationOverlayModel, visiblePage: StageVisiblePage) {
    self.model = model
    self.visiblePage = visiblePage
    self.info = info
  }

  public var body: some View {
    let page = visiblePage.page
    let items = model.items(on: page)
    let toLocal = visiblePage.pageToLocal(info: info)
    let view = AnnotationViewEnv(zoom: visiblePage.transform.zoom, rotation: visiblePage.transform.rotation)
    ZStack(alignment: .topLeading) {
      ForEach(Self.blends(in: items), id: \.self) { blend in
        // Performance: every move of a gesture reads the page's items across
        // the FFI again and this repaints every node of every item, and a
        // long ink stroke grows by one path per sample, so a repaint costs
        // the whole stroke. It bites on a long stroke, which stutters. A
        // `Path` cached per item id, rebuilt only for the item whose nodes
        // changed, cuts a repaint to the moving item.
        Canvas { context, _ in
          Self.draw(items, blend: blend, in: &context, toLocal: toLocal)
        }
        // A blend mode set inside the canvas reaches only what the canvas
        // drew, so the canvas of each mode blends with the page under it.
        .blendMode(blend.viewBlendMode)
      }
    }
    .allowsHitTesting(false)
    .accessibilityHidden(true)
    // Performance: the zoom changes on every step of a pinch, so each step
    // cancels this task and reads the page across the FFI again. It bites
    // when a pinch runs with many pages loaded. Keying on the zoom only once
    // the pinch settles cuts it to one read per pinch.
    .task(id: LoadKey(page: page, view: view)) { await model.load(page, view: view) }
    .onDisappear { model.unload(page) }
  }

  /// What the load task is keyed on: a new page, zoom or turn loads again.
  private struct LoadKey: Equatable {
    let page: PageRef
    let view: AnnotationViewEnv
  }

  /// The outline of `node` in page points, or `nil` for a text node, which
  /// draws its glyphs instead.
  @_spi(Testing)
  public nonisolated static func path(for node: AnnotationSceneNode) -> Path? {
    switch node {
    case let .rectangle(rect, _, _):
      Path(CGRect(rect))
    case let .ellipse(rect, _, _):
      Path(ellipseIn: CGRect(rect))
    case let .line(a, b, _, _):
      Path { path in
        path.move(to: CGPoint(a))
        path.addLine(to: CGPoint(b))
      }
    case let .poly(points, closed, _, _):
      Path { path in
        path.addLines(points.map(CGPoint.init))
        if closed { path.closeSubpath() }
      }
    case let .path(segments, _, _):
      Path { path in
        for segment in segments {
          switch segment {
          case let .moveTo(to): path.move(to: CGPoint(to))
          case let .lineTo(to): path.addLine(to: CGPoint(to))
          case let .quadTo(control, to): path.addQuadCurve(to: CGPoint(to), control: CGPoint(control))
          case let .cubicTo(control1, control2, to):
            path.addCurve(to: CGPoint(to), control1: CGPoint(control1), control2: CGPoint(control2))
          case .close: path.closeSubpath()
          }
        }
      }
    case .text:
      nil
    }
  }

  /// The blend modes `items`' nodes use, each once, in the order each first
  /// appears.
  private static func blends(in items: [AnnotationOverlayItem]) -> [Blend] {
    var seen: [Blend] = []
    for item in items {
      for node in item.nodes {
        let blend = Blend(css: node.paint.blend)
        if !seen.contains(blend) { seen.append(blend) }
      }
    }
    return seen
  }

  /// Draws the nodes of `items` that blend as `blend`.
  private static func draw(
    _ items: [AnnotationOverlayItem], blend: Blend, in context: inout GraphicsContext,
    toLocal: CGAffineTransform
  ) {
    // View points per page point, for a hairline's 1-point width.
    let scale = (toLocal.a * toLocal.a + toLocal.b * toLocal.b).squareRoot()
    for item in items {
      let nodes = item.nodes.filter { Blend(css: $0.paint.blend) == blend }
      guard !nodes.isEmpty else { continue }
      var itemContext = context
      itemContext.concatenate(toLocal)
      if item.frameRotation != 0 {
        let centre = CGPoint(x: item.frame.x + item.frame.width / 2, y: item.frame.y + item.frame.height / 2)
        itemContext.translateBy(x: centre.x, y: centre.y)
        itemContext.rotate(by: .degrees(item.frameRotation))
        itemContext.translateBy(x: -centre.x, y: -centre.y)
      }
      if item.opacity < 1 {
        // The item fades as one, so its nodes don't show through each other.
        itemContext.opacity = item.opacity
        itemContext.drawLayer { layer in
          for node in nodes { draw(node, in: &layer, blend: blend, scale: scale) }
        }
      } else {
        for node in nodes { draw(node, in: &itemContext, blend: blend, scale: scale) }
      }
    }
  }

  /// Draws `node`, filled and then stroked, in a context already mapped to
  /// page points.
  private static func draw(_ node: AnnotationSceneNode, in context: inout GraphicsContext, blend: Blend, scale: CGFloat) {
    let paint = node.paint
    let fill = paint.fill.flatMap(SearchHighlightOverlay.cssColor)?.color
    let stroke = paint.stroke.flatMap(SearchHighlightOverlay.cssColor)?.color
    guard fill != nil || stroke != nil else { return }
    var context = context
    context.blendMode = blend.contextBlendMode
    if let clip = node.clip { context.clip(to: Path(CGRect(clip))) }
    if case let .text(at, text, fontSize, _, rotation, _, _) = node {
      drawText(text, at: CGPoint(at), size: fontSize, rotation: rotation, color: fill ?? stroke!, opacity: paint.opacity, in: context)
      return
    }
    guard let path = path(for: node) else { return }
    let style = strokeStyle(paint, scale: scale)
    // The node fades as one, so its stroke doesn't show through to its fill.
    let draw = { (context: inout GraphicsContext) in
      if let fill { context.fill(path, with: .color(fill), style: FillStyle(eoFill: paint.evenOdd)) }
      if let stroke { context.stroke(path, with: .color(stroke), style: style) }
    }
    if paint.opacity < 1, fill != nil, stroke != nil {
      context.opacity *= paint.opacity
      context.drawLayer { layer in draw(&layer) }
    } else {
      context.opacity *= paint.opacity
      draw(&context)
    }
  }

  /// `text` with its baseline start at `at`, turned `rotation` degrees
  /// clockwise about `at`.
  private static func drawText(
    _ text: String, at: CGPoint, size: Double, rotation: Double, color: Color, opacity: Double,
    in context: GraphicsContext
  ) {
    var context = context
    context.opacity *= opacity
    context.translateBy(x: at.x, y: at.y)
    if rotation != 0 { context.rotate(by: .degrees(rotation)) }
    let resolved = context.resolve(Text(text).font(.system(size: size)).foregroundColor(color))
    let measured = resolved.measure(in: CGSize(width: CGFloat.infinity, height: .infinity))
    let baseline = resolved.firstBaseline(in: measured)
    context.draw(resolved, in: CGRect(origin: CGPoint(x: 0, y: -baseline), size: measured))
  }

  /// The stroke `paint` asks for: a width in page points, or 1 view point
  /// for a hairline; joins miter at a limit of 10 unless it says otherwise.
  private static func strokeStyle(_ paint: AnnotationScenePaint, scale: CGFloat) -> StrokeStyle {
    let width = paint.hairline ? (scale > 0 ? 1 / scale : 1) : (paint.width ?? 1)
    let cap: CGLineCap = switch paint.lineCap {
    case "round": .round
    case "square": .square
    default: .butt
    }
    let join: CGLineJoin = switch paint.join {
    case "round": .round
    case "bevel": .bevel
    default: .miter
    }
    return StrokeStyle(
      lineWidth: width, lineCap: cap, lineJoin: join, miterLimit: 10, dash: paint.dash.map { CGFloat($0) })
  }

  /// A node's blend mode, read from its CSS name. A name it doesn't know is
  /// `normal`.
  enum Blend: String, Hashable {
    case normal
    case multiply
    case screen
    case overlay
    case darken
    case lighten
    case colorDodge = "color-dodge"
    case colorBurn = "color-burn"
    case hardLight = "hard-light"
    case softLight = "soft-light"
    case difference
    case exclusion
    case hue
    case saturation
    case color
    case luminosity

    init(css: String?) {
      self = css.flatMap { Blend(rawValue: $0.trimmingCharacters(in: .whitespaces).lowercased()) } ?? .normal
    }

    var contextBlendMode: GraphicsContext.BlendMode {
      switch self {
      case .normal: .normal
      case .multiply: .multiply
      case .screen: .screen
      case .overlay: .overlay
      case .darken: .darken
      case .lighten: .lighten
      case .colorDodge: .colorDodge
      case .colorBurn: .colorBurn
      case .hardLight: .hardLight
      case .softLight: .softLight
      case .difference: .difference
      case .exclusion: .exclusion
      case .hue: .hue
      case .saturation: .saturation
      case .color: .color
      case .luminosity: .luminosity
      }
    }

    var viewBlendMode: BlendMode {
      switch self {
      case .normal: .normal
      case .multiply: .multiply
      case .screen: .screen
      case .overlay: .overlay
      case .darken: .darken
      case .lighten: .lighten
      case .colorDodge: .colorDodge
      case .colorBurn: .colorBurn
      case .hardLight: .hardLight
      case .softLight: .softLight
      case .difference: .difference
      case .exclusion: .exclusion
      case .hue: .hue
      case .saturation: .saturation
      case .color: .color
      case .luminosity: .luminosity
      }
    }
  }
}

extension AnnotationSceneNode {
  /// The node's paint, whatever its kind.
  fileprivate var paint: AnnotationScenePaint {
    switch self {
    case let .rectangle(_, paint, _), let .ellipse(_, paint, _), let .line(_, _, paint, _),
      let .poly(_, _, paint, _), let .path(_, paint, _), let .text(_, _, _, _, _, paint, _):
      paint
    }
  }

  /// The rect the node is clipped to, if any.
  fileprivate var clip: Rect? {
    switch self {
    case let .rectangle(_, _, clip), let .ellipse(_, _, clip), let .line(_, _, _, clip),
      let .poly(_, _, _, clip), let .path(_, _, clip), let .text(_, _, _, _, _, _, clip):
      clip
    }
  }
}
