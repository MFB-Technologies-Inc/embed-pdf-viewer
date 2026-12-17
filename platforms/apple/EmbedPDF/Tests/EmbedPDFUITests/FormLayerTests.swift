import CoreGraphics
import CustomDump
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI
import Testing
#if canImport(UIKit)
import Darwin
import UIKit
#endif

/// The form layer of `form_fields.pdf`'s first page, drawn by itself.
@MainActor
@Suite(.serialized, .timeLimit(.minutes(3)))
struct FormLayerTests {
  struct Opened {
    let document: DocumentInfo
    let form: FormCapability
    let info: PageInfo
    let model: FormLayerModel
    let viewer: PDFViewer
  }

  /// The renderers a test drew with, kept until it ends: a renderer that
  /// goes away takes the layer off screen, and the layer unloads its page.
  @MainActor
  final class Kept {
    var renderers: [AnyObject] = []
  }

  /// `image` as 8-bit premultiplied sRGBA rows, from the top left.
  func bitmap(of image: CGImage) throws -> [UInt8] {
    let sRGB = try #require(CGColorSpace(name: CGColorSpace.sRGB))
    let context = try #require(
      CGContext(
        data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
        bytesPerRow: image.width * 4, space: sRGB,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue))
    let rect = CGRect(x: 0, y: 0, width: image.width, height: image.height)
    // A clear image draws nothing over what the memory held before.
    context.clear(rect)
    context.draw(image, in: rect)
    // The context owns the bytes, so it has to outlive the copy.
    return try withExtendedLifetime(context) {
      let bytes = try #require(context.data).assumingMemoryBound(to: UInt8.self)
      return Array(UnsafeBufferPointer(start: bytes, count: image.height * context.bytesPerRow))
    }
  }

  /// The item of the field named `name` on page 0, as the model holds it now.
  func item(_ name: String, in opened: Opened) async throws -> FormFillItem {
    let field = try #require(try await opened.form.fields().first { $0.name == name })
    return try #require(opened.model.items(on: opened.info.page).first { $0.fieldRef == field.fieldRef })
  }

  /// `form_fields.pdf` with the form plugin, read, and a model over it.
  /// `annotation` adds the annotation plugin, which design mode needs.
  func opened(annotation: Bool = false) async throws -> Opened {
    let viewer = try PDFViewer(
      ViewerConfig(interaction: true, annotation: annotation ? "" : nil, form: FormConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("form_fields"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let info = try #require(try await viewer.pages(of: document).first)
    return Opened(
      document: document, form: form, info: info, model: FormLayerModel(form: form, signature: nil),
      viewer: viewer)
  }

  /// How many pixels of `image` aren't clear, where the first one is and its
  /// colour, the image's alpha and its three commonest colours, so a failure
  /// says what was drawn.
  func notClear(in image: CGImage) throws -> String {
    let bytes = try bitmap(of: image)
    let count = bytes.count / 4
    let drawn = (0..<count).filter { i in bytes[(i * 4)..<(i * 4 + 4)].contains { $0 != 0 } }
    guard let first = drawn.first else { return "every pixel is clear" }
    let (y, x) = first.quotientAndRemainder(dividingBy: image.width)
    var counts: [RGBA: Int] = [:]
    for i in 0..<count {
      let color = RGBA(
        red: Int(bytes[i * 4]), green: Int(bytes[i * 4 + 1]), blue: Int(bytes[i * 4 + 2]),
        alpha: Int(bytes[i * 4 + 3]))
      counts[color, default: 0] += 1
    }
    let commonest = counts.sorted { $0.value > $1.value }.prefix(3).map { "\($0.value) of \($0.key)" }
    return "\(drawn.count) of \(count) pixels aren't clear, the first at (\(x), \(y)): "
      + "\(pixel(in: bytes, width: image.width, x: x, y: y)); alphaInfo \(image.alphaInfo.rawValue); "
      + "commonest: \(commonest.joined(separator: ", "))"
  }

  /// The pixel at `(x, y)`, counted from the top left, in 8-bit sRGBA.
  func pixel(in bytes: [UInt8], width: Int, x: Int, y: Int) -> RGBA {
    let offset = y * width * 4 + x * 4
    return RGBA(
      red: Int(bytes[offset]), green: Int(bytes[offset + 1]), blue: Int(bytes[offset + 2]),
      alpha: Int(bytes[offset + 3]))
  }

  /// A renderer of `layer` over `background`, at one pixel per view point.
  func renderer(
    _ layer: FormLayer, on page: StageVisiblePage, background: Color = .white
  ) -> ImageRenderer<some View> {
    let renderer = ImageRenderer(content: scene(layer, on: page, background: background))
    renderer.scale = 1
    return renderer
  }

  /// `layer` over `background`, sized to the page.
  func scene(_ layer: FormLayer, on page: StageVisiblePage, background: Color = .white) -> some View {
    ZStack {
      background
      layer
    }
    .frame(width: page.transform.viewWidth, height: page.transform.viewHeight)
  }

  /// The image of a renderer `makeRenderer` builds, once two renderers in a
  /// row draw the same pixels; as `SearchHighlightOverlayTests` waits out a
  /// renderer that slipped.
  func settledImage<Content: View>(
    keeping kept: Kept, sourceLocation: SourceLocation = #_sourceLocation,
    _ makeRenderer: () -> ImageRenderer<Content>
  ) async throws -> CGImage {
    func render() throws -> CGImage {
      let renderer = makeRenderer()
      kept.renderers.append(renderer)
      return try #require(renderer.cgImage, sourceLocation: sourceLocation)
    }
    var image = try render()
    var pixels = try bitmap(of: image)
    let deadline = ContinuousClock.now + .seconds(10)
    while ContinuousClock.now < deadline {
      let next = try render()
      let nextPixels = try bitmap(of: next)
      if nextPixels == pixels { return next }
      image = next
      pixels = nextPixels
      try await Task.sleep(for: .milliseconds(20))
    }
    Issue.record("no two renders in a row drew the same pixels for 10 seconds", sourceLocation: sourceLocation)
    return image
  }

  /// The page drawn at `scale` view points per PDF point, turned `rotation`
  /// degrees by the stage.
  func visiblePage(_ info: PageInfo, rotation: Double = 0, scale: Double = 1) -> StageVisiblePage {
    let turned = rotation == 90 || rotation == 270
    let viewWidth = (turned ? info.height : info.width) * scale
    let viewHeight = (turned ? info.width : info.height) * scale
    return StageVisiblePage(
      page: info.page, pageIndex: info.index, x: 0, y: 0, width: viewWidth, height: viewHeight,
      rotation: rotation, contentScale: scale, screenX: 0, screenY: 0,
      transform: StagePageTransform(
        rotation: rotation, viewWidth: viewWidth, viewHeight: viewHeight,
        contentWidth: info.width, contentHeight: info.height, deviceWidth: viewWidth,
        deviceHeight: viewHeight, renderScale: scale, viewScale: scale, baseScale: scale, zoom: 1),
      visibleRect: Rect(x: 0, y: 0, width: info.width, height: info.height))
  }

  struct RGBA: Hashable {
    var red: Int
    var green: Int
    var blue: Int
    var alpha: Int

    /// Dark enough to be text in the form's `fields.color`, `#1f2a44`, and
    /// not the field's tint or its edge.
    var isInk: Bool { alpha > 200 && red < 110 && green < 110 && blue < 130 }
  }

  /// A widget turned a quarter (`bounds` 20 wide and 40 tall hold its
  /// frame, 40 wide and 20 tall) lays its control out in the frame, turned
  /// with the widget and the page, and caps its placeholder by the frame's
  /// height in view points.
  @Test(arguments: [0.0, 90.0])
  func aTurnedWidgetLaysOutInItsFrame(pageTurn: Double) async throws {
    let info = PageInfo(page: PageRef(pageObjectNumber: 1), index: 0, width: 612, height: 792, rotation: 0)
    let widget = FormFillItem(
      fieldRef: .objectNumber(fieldObjectNumber: 7), annotObjectNumber: 8, annotationRef: nil,
      bounds: Rect(x: 110, y: 40, width: 20, height: 40), frame: Rect(x: 100, y: 50, width: 40, height: 20),
      rotation: 90, groupId: nil, assignment: .anyone, canFill: true, yours: true, required: false,
      empty: true, purpose: nil, format: nil, placeholder: "Name", placeholderAlign: .center, hint: nil,
      accent: nil, lookJson: #"{"border":null,"fontSize":24}"#, disabled: false, label: "Name",
      control: .text(value: "", multiline: false, password: false, maxLength: nil, comb: false))
    let page = visiblePage(info, rotation: pageTurn, scale: 2)
    let placement = FormLayer.placement(of: widget, on: page, info: info)
    expectNoDifference(placement.size, CGSize(width: 80, height: 40))
    expectNoDifference(placement.angle, (90 + pageTurn).truncatingRemainder(dividingBy: 360))
    let bounds = page.localRect(widget.bounds, info: info)
    expectNoDifference(placement.center, CGPoint(x: bounds.midX, y: bounds.midY))
    let chrome = FormLayer.chrome(of: widget, settings: FormLayerModel.defaultSettings, placement: placement)
    // 0.7 of the frame's 40 view points, where the bounds' 80 would allow
    // the full 24 × 2.
    #expect(abs(chrome.placeholderSize - 28) < 0.0001)
  }

  /// The tap area of `placement`, a box turned by a multiple of 90 degrees,
  /// in the layer: the box reaching `outset` past each unturned side.
  func hitRect(_ placement: FormLayer.Placement, _ outset: CGSize) -> CGRect {
    let turned = Int(placement.angle.rounded()) % 180 != 0
    let width = (turned ? placement.size.height : placement.size.width) + 2 * (turned ? outset.height : outset.width)
    let height = (turned ? placement.size.width : placement.size.height) + 2 * (turned ? outset.width : outset.height)
    return CGRect(x: placement.center.x - width / 2, y: placement.center.y - height / 2, width: width, height: height)
  }

  func box(x: CGFloat, y: CGFloat, width: CGFloat, height: CGFloat, angle: Double = 0) -> FormLayer.Placement {
    FormLayer.Placement(angle: angle, center: CGPoint(x: x, y: y), scale: 1, size: CGSize(width: width, height: height))
  }

  /// A frame whose edges are too far away to hold any tap area back.
  let boundless = CGSize(width: 10_000, height: 10_000)

  /// The frame the layer passes for `page`.
  func frame(of page: StageVisiblePage) -> CGSize {
    CGSize(width: page.transform.viewWidth, height: page.transform.viewHeight)
  }

  /// A 13-point checkbox takes a tap over 44 points, centred on it.
  @Test
  func aSmallBoxAloneReachesTheMinimumTapSize() {
    let outsets = FormLayer.hitOutsets(of: [box(x: 50, y: 50, width: 13, height: 13)], within: boundless)
    expectNoDifference(outsets, [CGSize(width: 15.5, height: 15.5)])
  }

  /// A box already 44 points along a side reaches no further along it.
  @Test
  func aWideBoxGrowsOnlyAcross() {
    let outsets = FormLayer.hitOutsets(of: [box(x: 100, y: 100, width: 146, height: 20)], within: boundless)
    expectNoDifference(outsets, [CGSize(width: 0, height: 12)])
  }

  /// Two radios 6 points apart each reach half the gap, so their tap areas
  /// meet and never overlap.
  @Test
  func neighboursShareTheGapBetweenThem() {
    let red = box(x: 56.5, y: 50, width: 13, height: 13)
    let blue = box(x: 75.5, y: 50, width: 13, height: 13)
    let outsets = FormLayer.hitOutsets(of: [red, blue], within: boundless)
    expectNoDifference(outsets, [CGSize(width: 3, height: 3), CGSize(width: 3, height: 3)])
    #expect(!hitRect(red, outsets[0]).intersection(hitRect(blue, outsets[1])).width.isNormal)
  }

  /// A quarter-turned box grows along its own unturned sides: its unturned
  /// width runs down the layer.
  @Test
  func aTurnedBoxGrowsAlongItsOwnSides() {
    let outsets = FormLayer.hitOutsets(of: [box(x: 50, y: 50, width: 30, height: 10, angle: 90)], within: boundless)
    expectNoDifference(outsets, [CGSize(width: 7, height: 17)])
  }

  /// Every box of `form_fields.pdf`'s first page at the size a phone fits
  /// it to: no two tap areas overlap, and none is smaller than its box.
  @Test
  func theFixturesTapAreasNeverOverlap() async throws {
    let opened = try await opened()
    await opened.model.load(opened.info.page)
    let page = visiblePage(opened.info, rotation: 0, scale: 0.64)
    let placements = opened.model.items(on: opened.info.page).map {
      FormLayer.placement(of: $0, on: page, info: opened.info)
    }
    #expect(placements.count > 5)
    let outsets = FormLayer.hitOutsets(of: placements, within: frame(of: page))
    let rects = zip(placements, outsets).map { hitRect($0, $1) }
    for i in rects.indices {
      #expect(outsets[i].width >= 0 && outsets[i].height >= 0)
      for j in rects.indices where j > i {
        let overlap = rects[i].intersection(rects[j])
        #expect(overlap.isNull || overlap.width * overlap.height < 0.0001, "boxes \(i) and \(j) overlap")
      }
    }
    try await opened.viewer.destroy()
  }

  /// A box 2 points from the page's left edge reaches 2 points on every side.
  @Test
  func aBoxAtThePageEdgeStopsAtTheEdge() {
    let outsets = FormLayer.hitOutsets(
      of: [box(x: 7, y: 100, width: 10, height: 10)], within: CGSize(width: 300, height: 300))
    expectNoDifference(outsets, [CGSize(width: 2, height: 2)])
  }

  /// The right and bottom edges hold a box back as the left and top do.
  @Test
  func everyPageEdgeHoldsABoxBack() {
    let frame = CGSize(width: 300, height: 200)
    for center in [CGPoint(x: 7, y: 100), CGPoint(x: 293, y: 100), CGPoint(x: 150, y: 7), CGPoint(x: 150, y: 193)] {
      let outsets = FormLayer.hitOutsets(of: [box(x: center.x, y: center.y, width: 10, height: 10)], within: frame)
      expectNoDifference(outsets, [CGSize(width: 2, height: 2)], "box at \(center)")
    }
  }

  @Test
  func aBoxFarFromTheEdgeKeepsTheMinimum() {
    let outsets = FormLayer.hitOutsets(
      of: [box(x: 150, y: 150, width: 10, height: 10)], within: CGSize(width: 300, height: 300))
    expectNoDifference(outsets, [CGSize(width: 17, height: 17)])
  }

  /// A box partly outside the page, one wider than it and one on a page the
  /// stage has not sized reach no further, and never shrink.
  @Test
  func aBoxPastThePageEdgeGetsNoOutset() {
    let frame = CGSize(width: 300, height: 300)
    let partlyOutside = box(x: 2, y: 100, width: 10, height: 10)
    let wider = box(x: 150, y: 200, width: 400, height: 10)
    expectNoDifference(FormLayer.hitOutsets(of: [partlyOutside], within: frame), [.zero])
    expectNoDifference(FormLayer.hitOutsets(of: [wider], within: frame), [.zero])
    expectNoDifference(FormLayer.hitOutsets(of: [box(x: 0, y: 0, width: 0, height: 0)], within: .zero), [.zero])
  }

  /// A quarter-turned box is measured as it stands: 30 by 10 points stand 10
  /// wide, so the left side is 3 points from the edge. Unturned, it would
  /// reach past the edge.
  @Test
  func aQuarterTurnedBoxAtThePageEdgeStopsAtTheEdge() throws {
    let outsets = FormLayer.hitOutsets(
      of: [box(x: 8, y: 100, width: 30, height: 10, angle: 90)], within: CGSize(width: 300, height: 300))
    let outset = try #require(outsets.first)
    #expect(abs(outset.width - 3) < 0.0001 && abs(outset.height - 3) < 0.0001, "it reaches \(outset)")
  }

  /// A box turned 45 degrees reaches until its corner is at the edge, less
  /// far than the gap: each point it grows moves the corner by √2.
  @Test
  func aTiltedBoxAtThePageEdgeStopsAtTheEdge() throws {
    let outsets = FormLayer.hitOutsets(
      of: [box(x: 20, y: 100, width: 30, height: 10, angle: 45)], within: CGSize(width: 300, height: 300))
    let outset = try #require(outsets.first)
    #expect(outset.width > 4)
    expectNoDifference(outset.width, outset.height)
    // Half the upright width of the box and its outsets: the corner's distance
    // from the middle, which is 20 points from the edge.
    let corner = (15 + outset.width + 5 + outset.height) / CGFloat(2).squareRoot()
    #expect(abs(corner - 20) < 0.0001, "the corner is \(corner) points from the middle")
  }

  /// On a page turned a quarter the edges are the turned page's: a widget 4
  /// points below the unturned top is 4 points from the right edge, 792
  /// points across.
  @Test
  func aTurnedPagesEdgesAreItsTurnedSides() {
    let info = PageInfo(page: PageRef(pageObjectNumber: 1), index: 0, width: 612, height: 792, rotation: 0)
    let bounds = Rect(x: 300, y: 4, width: 10, height: 10)
    let widget = FormFillItem(
      fieldRef: .objectNumber(fieldObjectNumber: 7), annotObjectNumber: 8, annotationRef: nil,
      bounds: bounds, frame: bounds, rotation: 0, groupId: nil, assignment: .anyone, canFill: true,
      yours: true, required: false, empty: true, purpose: nil, format: nil, placeholder: "",
      placeholderAlign: .center, hint: nil, accent: nil, lookJson: #"{"border":null,"fontSize":null}"#,
      disabled: false, label: "Agree",
      control: .text(value: "", multiline: false, password: false, maxLength: nil, comb: false))
    let page = visiblePage(info, rotation: 90)
    let placement = FormLayer.placement(of: widget, on: page, info: info)
    expectNoDifference(placement.center, CGPoint(x: 783, y: 305))
    expectNoDifference(
      FormLayer.hitOutsets(of: [placement], within: frame(of: page)), [CGSize(width: 4, height: 4)])
  }

  /// Every tap area of `form_fields.pdf`'s first page stays on the page, at
  /// the size a phone fits it to, upright and turned a quarter.
  @Test(arguments: [0.0, 90.0])
  func theFixturesTapAreasStayOnThePage(pageTurn: Double) async throws {
    let opened = try await opened()
    await opened.model.load(opened.info.page)
    let page = visiblePage(opened.info, rotation: pageTurn, scale: 0.64)
    let placements = opened.model.items(on: opened.info.page).map {
      FormLayer.placement(of: $0, on: page, info: opened.info)
    }
    #expect(placements.count > 5)
    let outsets = FormLayer.hitOutsets(of: placements, within: frame(of: page))
    // A hair wider, for the rounding.
    let edges = CGRect(origin: .zero, size: frame(of: page)).insetBy(dx: -0.0001, dy: -0.0001)
    for (index, rect) in zip(placements, outsets).map({ hitRect($0, $1) }).enumerated() {
      #expect(edges.contains(rect), "box \(index) reaches past the page")
    }
    try await opened.viewer.destroy()
  }

  /// A tap goes to the layer anywhere in a box's tap area and nowhere past
  /// it, and only while the layer takes touches.
  @Test
  func aTapInsideATapAreaIsTheLayers() async throws {
    let opened = try await opened()
    await opened.model.load(opened.info.page)
    let subscribe = try await item("subscribe", in: opened)
    let page = visiblePage(opened.info, scale: 360 / opened.info.width)
    let items = opened.model.items(on: opened.info.page)
    let placements = items.map { FormLayer.placement(of: $0, on: page, info: opened.info) }
    let index = try #require(items.firstIndex { $0.fieldRef == subscribe.fieldRef })
    let placement = placements[index]
    let outset = FormLayer.hitOutsets(of: placements, within: frame(of: page))[index]
    #expect(outset.width > 1)
    let reach = placement.size.width / 2 + outset.width
    let inside = CGPoint(x: placement.center.x + reach - 1, y: placement.center.y)
    let outside = CGPoint(x: placement.center.x + reach + 1, y: placement.center.y)
    func taken(_ point: CGPoint, passesTouches: Bool = false) -> Bool {
      FormLayer.takesTap(
        at: point, on: page, info: opened.info, model: opened.model, passesTouches: passesTouches)
    }
    #expect(taken(inside))
    #expect(!taken(outside))
    #expect(!taken(inside, passesTouches: true))

    let observing = Task { await opened.model.start() }
    defer { observing.cancel() }
    let interaction = try await opened.viewer.interaction(for: opened.document)
    try await expectObserved({ opened.model.mode }, equals: .show) { try await interaction.activateTool("zoom") }
    #expect(!taken(inside))
    try await opened.viewer.destroy()
  }

  /// A page the model hasn't loaded has no boxes, so its taps stay the page's.
  @Test
  func aPageThatIsNotLoadedTakesNoTap() async throws {
    let opened = try await opened()
    let page = visiblePage(opened.info, scale: 360 / opened.info.width)
    await opened.model.load(opened.info.page)
    let box = FormLayer.placement(of: try await item("subscribe", in: opened), on: page, info: opened.info)
    func taken() -> Bool {
      FormLayer.takesTap(at: box.center, on: page, info: opened.info, model: opened.model, passesTouches: false)
    }
    #expect(taken())
    opened.model.unload(opened.info.page)
    #expect(!taken())
    try await opened.viewer.destroy()
  }

  /// On a page turned a quarter the long side of `billing.name` runs down
  /// the layer, and so does its tap area.
  @Test
  func aTurnedBoxTakesTapsAlongItsOwnSides() async throws {
    let opened = try await opened()
    await opened.model.load(opened.info.page)
    let name = try await item("billing.name", in: opened)
    let page = visiblePage(opened.info, rotation: 90, scale: 360 / opened.info.width)
    let placement = FormLayer.placement(of: name, on: page, info: opened.info)
    // Near the end of the box's long side, further than its short side and
    // any outset reach.
    let along = placement.size.width / 2 - 2
    #expect(along > max(placement.size.height, FormLayer.minimumHitSize) / 2)
    func taken(_ point: CGPoint) -> Bool {
      FormLayer.takesTap(at: point, on: page, info: opened.info, model: opened.model, passesTouches: false)
    }
    #expect(taken(CGPoint(x: placement.center.x, y: placement.center.y + along)))
    #expect(!taken(CGPoint(x: placement.center.x + along, y: placement.center.y)))
    try await opened.viewer.destroy()
  }

  @Test
  func drawsNothingInDesignMode() async throws {
    let kept = Kept()
    let opened = try await opened(annotation: true)
    try await opened.form.updateSettings(
      FormSettingsPatch(
        fields: FormFieldSettingsPatch(tint: 1, tintColor: "#00ff00", clearAnyoneTintColor: true)))
    let interaction = try await opened.viewer.interaction(for: opened.document)
    try await interaction.activateTool(.formEdit)
    var observing: Task<Void, Never>?
    try await expectObserved({ opened.model.mode }, equals: .design) {
      observing = Task { await opened.model.start() }
    }
    defer { observing?.cancel() }
    await opened.model.load(opened.info.page)
    #expect(!opened.model.items(on: opened.info.page).isEmpty)
    let page = visiblePage(opened.info)
    let layer = FormLayer(drawnRevision: 1, info: opened.info, model: opened.model, passesTouches: false, visiblePage: page)
    // On the simulator the whole page has come out in opaque white, from a
    // clear background and a layer whose tint is green. The cause isn't known.
    // Nothing the layer reads changes here, so one that draws never gives a
    // clear image, however often it is rendered.
    var image: CGImage?
    let cleared = try await waitUntil(within: .seconds(10)) {
      let renderer = renderer(layer, on: page, background: .clear)
      kept.renderers.append(renderer)
      let rendered = try #require(renderer.cgImage)
      image = rendered
      return try bitmap(of: rendered).allSatisfy { $0 == 0 }
    }
    let drawn = try notClear(in: try #require(image))
    #expect(cleared, "\(drawn)")
    withExtendedLifetime(kept) {}
    try await opened.viewer.destroy()
  }

  @Test
  func drawsTintInsideAYoursBox() async throws {
    let kept = Kept()
    let opened = try await opened()
    try await opened.form.updateSettings(
      FormSettingsPatch(
        fields: FormFieldSettingsPatch(tint: 1, tintColor: "#00ff00", clearAnyoneTintColor: true)))
    await opened.model.load(opened.info.page)
    let name = try await item("billing.name", in: opened)
    #expect(name.yours)
    let page = visiblePage(opened.info)
    let layer = FormLayer(drawnRevision: 1, info: opened.info, model: opened.model, passesTouches: false, visiblePage: page)
    let image = try await settledImage(keeping: kept) { renderer(layer, on: page) }
    let box = page.localRect(name.bounds, info: opened.info)
    let bytes = try bitmap(of: image)
    let middle = pixel(in: bytes, width: image.width, x: Int(box.midX), y: Int(box.midY))
    expectNoDifference(middle, RGBA(red: 0, green: 255, blue: 0, alpha: 255))
    withExtendedLifetime(kept) {}
    try await opened.viewer.destroy()
  }

  /// Review Focus 2: a committed text stays drawn in its box until the page
  /// image is drawn again, which a new `drawnRevision` says.
  @Test
  func committedTextStaysUntilTheDrawnRevisionMoves() async throws {
    let kept = Kept()
    let opened = try await opened()
    await opened.model.load(opened.info.page)
    let name = try await item("billing.name", in: opened)
    await opened.model.commitText("WWWWWWWW", for: name)
    #expect(opened.model.committedText(for: name) == "WWWWWWWW")
    let page = visiblePage(opened.info)
    let box = page.localRect(name.bounds, info: opened.info)
    let before = try await settledImage(keeping: kept) {
      renderer(
        FormLayer(drawnRevision: 1, info: opened.info, model: opened.model, passesTouches: false, visiblePage: page),
        on: page)
    }
    #expect(try hasInk(in: before, rect: box))

    // One renderer whose content moves on to the same revision, then to
    // revision 2: the layer tells the model the page was drawn again only
    // when the revision moves.
    let renderer = ImageRenderer(
      content: scene(
        FormLayer(drawnRevision: 1, info: opened.info, model: opened.model, passesTouches: false, visiblePage: page),
        on: page))
    renderer.scale = 1
    kept.renderers.append(renderer)
    _ = renderer.cgImage
    renderer.content = scene(
      FormLayer(drawnRevision: 1, info: opened.info, model: opened.model, passesTouches: false, visiblePage: page),
      on: page)
    _ = renderer.cgImage
    await Task.yield()
    #expect(opened.model.committedText(for: name) == "WWWWWWWW")
    renderer.content = scene(
      FormLayer(drawnRevision: 2, info: opened.info, model: opened.model, passesTouches: false, visiblePage: page),
      on: page)
    _ = renderer.cgImage
    await Task.yield()
    #expect(opened.model.committedText(for: name) == nil)
    // The page stays loaded: the text went because the page was drawn
    // again, not because the layer went away.
    #expect(!opened.model.items(on: opened.info.page).isEmpty)
    let after = try await settledImage(keeping: kept) {
      self.renderer(
        FormLayer(drawnRevision: 2, info: opened.info, model: opened.model, passesTouches: false, visiblePage: page),
        on: page)
    }
    #expect(try !hasInk(in: after, rect: box))
    withExtendedLifetime(kept) {}
    try await opened.viewer.destroy()
  }

  /// Whether any pixel of `rect`, inset by 2 so the box's edge is left out,
  /// is ink.
  func hasInk(in image: CGImage, rect: CGRect) throws -> Bool {
    let bytes = try bitmap(of: image)
    let inner = rect.insetBy(dx: 2, dy: 2)
    for y in Int(inner.minY.rounded(.up))..<Int(inner.maxY) {
      for x in Int(inner.minX.rounded(.up))..<Int(inner.maxX)
      where pixel(in: bytes, width: image.width, x: x, y: y).isInk {
        return true
      }
    }
    return false
  }

  #if canImport(UIKit)
  /// The text input in `view` that has the keyboard.
  func firstResponder(in view: UIView) -> UIView? {
    view.isFirstResponder ? view : view.subviews.lazy.compactMap { firstResponder(in: $0) }.first
  }

  /// The cursor goes from the name to the notes and back while the form is
  /// still being told that it left the name. The form hears of every move in
  /// the order the view made them, and ends where the cursor is.
  @Test
  func aCursorSentBackWhileTheFormIsBusyEndsWhereTheViewHasIt() async throws {
    let model = PDFReaderModel(features: [.forms])
    await model.open(try pluginFixture("form_fields"))
    guard case let .ready(session) = model.phase else {
      Issue.record("the document did not open: \(model.phase)")
      return
    }
    let form = try #require(session.form)
    let capability = try await session.viewer.form(for: session.document)
    let page = try #require(session.pages.first).page
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    window.rootViewController = UIHostingController(rootView: PDFReaderView(model: model))
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    try #require(try await waitUntil { !form.items(on: page).isEmpty }, "the page's boxes did not load")
    // Only now: the form has no fields before it is read.
    let fields = try await capability.fields()
    func box(_ name: String) throws -> FormFillItem {
      let field = try #require(fields.first { $0.name == name })
      return try #require(form.items(on: page).first { $0.fieldRef == field.fieldRef })
    }
    let name = try box("billing.name")
    let notes = try box("notes")
    let (gate, open) = AsyncStream<Void>.makeStream()
    var holds = true
    var held = false
    var told: [String] = []
    form.cursorCall = { event, widget in
      if event == .blur, widget == name.annotationRef, holds {
        holds = false
        held = true
        for await _ in gate { break }
      }
      told.append("\(event) \(widget == name.annotationRef ? "name" : widget == notes.annotationRef ? "notes" : "other")")
    }
    #expect(await form.focus(name))
    try #require(try await waitUntil { told == ["focus name"] }, "told: \(told)")
    let nameEditor = try #require(firstResponder(in: window))
    #expect(await form.focus(notes))
    try #require(
      try await waitUntil { held && firstResponder(in: window).map { $0 !== nameEditor } == true },
      "the cursor did not reach the notes")
    let notesEditor = try #require(firstResponder(in: window))
    #expect(await form.focus(name))
    try #require(
      try await waitUntil { firstResponder(in: window).map { $0 !== notesEditor } == true },
      "the cursor did not come back to the name")
    open.yield()
    let expected = ["focus name", "blur name", "focus notes", "blur notes", "focus name"]
    _ = try await waitUntil(within: .seconds(10)) { told == expected }
    expectNoDifference(told, expected)
    #expect(try await capability.focusedField()?.fieldRef == name.fieldRef)
    expectNoDifference(form.focusedWidget, name.annotationRef)
    await model.close()
  }

  /// The reader of `form_fields.pdf` in a window, its first page's boxes
  /// loaded.
  struct Shown {
    let fields: [FormField]
    let form: FormLayerModel
    let model: PDFReaderModel
    let page: PageRef
    let window: UIWindow

    @MainActor
    func box(_ name: String) throws -> FormFillItem {
      let field = try #require(fields.first { $0.name == name })
      return try #require(form.items(on: page).first { $0.fieldRef == field.fieldRef })
    }

    @MainActor
    func close() async {
      window.isHidden = true
      window.rootViewController = nil
      await model.close()
    }
  }

  func shownReader() async throws -> Shown {
    let model = PDFReaderModel(features: [.forms])
    await model.open(try pluginFixture("form_fields"))
    guard case let .ready(session) = model.phase else {
      throw PDFError(.invalidInput, detail: "the document did not open: \(model.phase)")
    }
    let form = try #require(session.form)
    let page = try #require(session.pages.first).page
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    window.rootViewController = UIHostingController(rootView: PDFReaderView(model: model))
    window.makeKeyAndVisible()
    try #require(try await waitUntil { !form.items(on: page).isEmpty }, "the page's boxes did not load")
    let fields = try await session.viewer.form(for: session.document).fields()
    return Shown(fields: fields, form: form, model: model, page: page, window: window)
  }

  /// Types in `item`'s editor and ends the editing, with the write of the
  /// text held until the returned closure runs.
  func typeAndLeave(_ item: FormFillItem, in shown: Shown) async throws -> @MainActor () -> Void {
    let (gate, open) = AsyncStream<Void>.makeStream()
    let form = shown.form
    form.draftWrite = {
      form.draftWrite = nil
      for await _ in gate { break }
    }
    #expect(await form.focus(item))
    try #require(try await waitUntil { firstResponder(in: shown.window) != nil }, "no editor opened")
    form.setDraft("Typed", for: item)
    shown.window.endEditing(true)
    try #require(
      try await waitUntil { firstResponder(in: shown.window) == nil && form.draft(for: item) == nil },
      "the editor did not close")
    return { open.yield() }
  }

  /// The box is asked for while the text typed in it is still being written.
  @Test
  func aBoxAskedForAgainDuringItsWriteOpensItsEditor() async throws {
    let shown = try await shownReader()
    let name = try shown.box("billing.name")
    let release = try await typeAndLeave(name, in: shown)
    #expect(await shown.form.focus(name))
    #expect(try await waitUntil { firstResponder(in: shown.window) != nil }, "no editor opened")
    let editor = firstResponder(in: shown.window)
    release()
    await shown.form.cursorCallsEnd()
    #expect(firstResponder(in: shown.window) === editor)
    expectNoDifference(shown.form.focusedWidget, name.annotationRef)
    await shown.close()
  }

  /// Next is pressed before the text typed in the box just left is written.
  @Test
  func nextDuringTheWriteOpensAnEditor() async throws {
    let shown = try await shownReader()
    let release = try await typeAndLeave(try shown.box("billing.name"), in: shown)
    let moving = Task { await shown.form.focusNext(backward: false) }
    release()
    #expect(await moving.value)
    #expect(try await waitUntil { firstResponder(in: shown.window) != nil }, "no editor opened")
    await shown.close()
  }

  /// The text input in `view`, with the keyboard or not.
  func editor(in view: UIView) -> UIView? {
    view is UITextField || view is UITextView ? view : view.subviews.lazy.compactMap { editor(in: $0) }.first
  }

  /// What takes a box's control away.
  enum Loss: CaseIterable {
    case disabled
    case mode
    case unload
  }

  /// The form moves the cursor into a box, and the box loses its control
  /// before its editor has the keyboard, which a disabled layer never gives
  /// it. The box gets its control back with no editor open.
  @Test(arguments: Loss.allCases)
  func anEditorWhoseBoxGoesBeforeItHasFocusDoesNotOpenLater(loss: Loss) async throws {
    try enableAccessibility()
    let opened = try await opened()
    let form = opened.model
    await form.load(opened.info.page)
    let name = try await item("billing.name", in: opened)
    let interaction = try await opened.viewer.interaction(for: opened.document)
    let fillTool = try await interaction.defaultToolID()
    let observing = Task { await form.start() }
    defer { observing.cancel() }
    @MainActor func setReadOnly(_ readOnly: Bool) async throws {
      _ = try await opened.form.update(name.fieldRef, FormFieldPatch(readOnly: readOnly))
      await form.load(opened.info.page)
    }
    let page = visiblePage(opened.info)
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 612, height: 792))
    window.rootViewController = UIHostingController(
      rootView: FormLayer(
        drawnRevision: 1, info: opened.info, model: form, passesTouches: false, visiblePage: page
      ).disabled(true))
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    #expect(await form.focus(name))
    try #require(try await waitUntil(within: .seconds(10)) { editor(in: window) != nil }, "no editor opened")
    #expect(firstResponder(in: window) == nil)
    switch loss {
    case .disabled: try await setReadOnly(true)
    case .mode: try await interaction.activateTool("zoom")
    case .unload: form.unload(opened.info.page)
    }
    try #require(try await waitUntil(within: .seconds(10)) { editor(in: window) == nil }, "the editor stayed")
    switch loss {
    case .disabled: try await setReadOnly(false)
    case .mode: try await interaction.activateTool(fillTool)
    case .unload: await form.load(opened.info.page)
    }
    // Only a text box's control has a value, and an editor takes its place.
    try #require(
      try await waitUntil(within: .seconds(10)) {
        editor(in: window) != nil || element(name.label, in: window)?.accessibilityValue == "Ada Lovelace"
      }, "the box did not get its control back")
    #expect(editor(in: window) == nil, "an editor opened")
    try await opened.viewer.destroy()
  }

  /// Turns on the accessibility automation that UI tests run with. From iOS
  /// 27 SwiftUI builds its accessibility tree only for an assistive
  /// technology, so without this `element(_:in:)` finds no SwiftUI box.
  func enableAccessibility() throws {
    let library = try #require(dlopen("/usr/lib/libAccessibility.dylib", RTLD_NOW), "no libAccessibility")
    let symbol = try #require(dlsym(library, "_AXSSetAutomationEnabled"), "no _AXSSetAutomationEnabled")
    unsafeBitCast(symbol, to: (@convention(c) (Int32) -> Void).self)(1)
  }

  /// The accessibility element labelled `label` under `object`.
  func element(_ label: String, in object: NSObject) -> NSObject? {
    if object.isAccessibilityElement, object.accessibilityLabel == label { return object }
    var children = (object.accessibilityElements ?? []).compactMap { $0 as? NSObject }
    let count = object.accessibilityElementCount()
    if object.accessibilityElements == nil, count != NSNotFound, count > 0 {
      children += (0..<count).compactMap { object.accessibilityElement(at: $0) as? NSObject }
    }
    if children.isEmpty { children = (object as? UIView)?.subviews ?? [] }
    return children.lazy.compactMap { element(label, in: $0) }.first
  }

  /// A tap opens the box's editor before the form answers it. The editor the
  /// cursor left reports its blur meanwhile, which publishes no cursor; that
  /// must not close the one the tap opened.
  @Test
  func aBlurDoesNotCloseTheEditorATapOpened() async throws {
    try enableAccessibility()
    let shown = try await shownReader()
    let form = shown.form
    let name = try shown.box("billing.name")
    let notes = try shown.box("notes")
    var told: [String] = []
    form.cursorCall = { event, widget in
      told.append("\(event) \(widget == name.annotationRef ? "name" : widget == notes.annotationRef ? "notes" : "other")")
    }
    #expect(await form.focus(name))
    try #require(try await waitUntil { told == ["focus name"] }, "told: \(told)")
    let (gate, open) = AsyncStream<Void>.makeStream()
    form.cursorHop = { _ in for await _ in gate { break } }
    let box = try #require(element(notes.label, in: shown.window), "no element for the notes")
    #expect(box.accessibilityActivate())
    let expected = ["focus name", "blur name", "focus notes"]
    _ = try await waitUntil { told == expected }
    expectNoDifference(told, expected)
    #expect(try await waitUntil { firstResponder(in: shown.window) != nil }, "no editor is open")
    form.cursorHop = nil
    open.yield()
    #expect(try await waitUntil { form.focusedWidget == notes.annotationRef })
    await form.cursorCallsEnd()
    expectNoDifference(told, expected)
    #expect(firstResponder(in: shown.window) != nil)
    await shown.close()
  }

  /// The editor opens in one box, moves to the next, and its page goes away:
  /// the layer tells the form of each step once, in order. Back on screen,
  /// the box the cursor was in opens its editor again.
  @Test
  func theLayerTellsTheFormOfEachCursorMoveOnce() async throws {
    let model = PDFReaderModel(features: [.forms])
    await model.open(try pluginFixture("form_fields"))
    guard case let .ready(session) = model.phase else {
      Issue.record("the document did not open: \(model.phase)")
      return
    }
    let form = try #require(session.form)
    let page = try #require(session.pages.first).page
    let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
    window.rootViewController = UIHostingController(rootView: PDFReaderView(model: model))
    window.makeKeyAndVisible()
    defer {
      window.isHidden = true
      window.rootViewController = nil
    }
    try #require(try await waitUntil { !form.items(on: page).isEmpty }, "the page's boxes did not load")
    // Only now: the form has no fields before it is read.
    let fields = try await session.viewer.form(for: session.document).fields()
    func box(_ name: String) throws -> FormFillItem {
      let field = try #require(fields.first { $0.name == name })
      return try #require(form.items(on: page).first { $0.fieldRef == field.fieldRef })
    }
    let name = try box("billing.name")
    let notes = try box("notes")
    var told: [String] = []
    form.cursorCall = { event, widget in
      told.append("\(event) \(widget == name.annotationRef ? "name" : widget == notes.annotationRef ? "notes" : "other")")
    }
    #expect(await form.focus(name))
    try #require(try await waitUntil { told == ["focus name"] }, "told: \(told)")
    #expect(await form.focus(notes))
    try #require(try await waitUntil { told.count >= 3 }, "told: \(told)")
    window.rootViewController = nil
    try #require(try await waitUntil { form.items(on: page).isEmpty }, "the page did not unload")
    await form.cursorCallsEnd()
    expectNoDifference(told, ["focus name", "blur name", "focus notes", "blur notes"])
    expectNoDifference(form.focusedWidget, nil)
    window.rootViewController = UIHostingController(rootView: PDFReaderView(model: model))
    try #require(try await waitUntil { !form.items(on: page).isEmpty }, "the page's boxes did not load again")
    #expect(await form.focus(notes))
    #expect(try await waitUntil { told.count >= 5 }, "no editor took the cursor")
    expectNoDifference(told.last, "focus notes")
    await model.close()
  }
  #endif
}
