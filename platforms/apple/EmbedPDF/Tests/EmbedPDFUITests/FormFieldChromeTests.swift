import CoreGraphics
import CustomDump
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI
import Testing

/// How a form field's box shows: its tint, its edge and its placeholder,
/// from the form plugin's widget and the form's `fields` settings.
@Suite struct FormFieldChromeTests {
  let s = FormFieldSettings(
    border: "#0000ff", background: "#ffffff", color: "#000000", tint: 0.25, tintColor: nil,
    anyoneTintColor: nil, placeholder: "#808080", required: "#d00")

  /// A text field's widget at `bounds`, with the look `lookJson` gives it.
  func item(
    yours: Bool, required: Bool = false, empty: Bool = true, accent: RecordAccent? = nil,
    lookJson: String = ##"{"border":"#000000","fontSize":null}"##,
    bounds: Rect = Rect(x: 100, y: 50, width: 40, height: 20), frame: Rect? = nil, rotation: Double = 0,
    placeholder: String? = "Name"
  ) -> FormFillItem {
    FormFillItem(
      fieldRef: .objectNumber(fieldObjectNumber: 7), annotObjectNumber: 8, annotationRef: nil,
      bounds: bounds, frame: frame ?? bounds, rotation: rotation, groupId: nil, assignment: .anyone,
      canFill: yours, yours: yours, required: required, empty: empty, purpose: nil, format: nil,
      placeholder: placeholder, placeholderAlign: .center, hint: nil, accent: accent,
      lookJson: lookJson, disabled: !yours, label: "Name",
      control: .text(value: "", multiline: false, password: false, maxLength: nil, comb: false))
  }

  @Test func accentGivesFillAtStrengthAndEdgeInColor() {
    let c = FormFieldChrome.of(
      item(yours: true, accent: .init(color: "#ff0000", strength: 0.25, setting: nil)),
      settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.fill == Color(red: 1, green: 0, blue: 0).opacity(0.25))
    #expect(c.edge == Color(red: 1, green: 0, blue: 0))
    #expect(c.edgeWidth == 1)
  }

  @Test func requiredEmptyYoursTakesRequiredEdge() {
    let c = FormFieldChrome.of(
      item(yours: true, required: true, empty: true, accent: .init(color: "#ff0000", strength: 0.25, setting: nil)),
      settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.fill == Color(red: 1, green: 0, blue: 0).opacity(0.25))
    #expect(c.edge == Color(red: 0xdd / 255.0, green: 0, blue: 0))
  }

  @Test func requiredEmptyYoursTakesRequiredEdgeOverItsOwnBorder() {
    let c = FormFieldChrome.of(
      item(yours: true, required: true, empty: true), settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.fill == nil)
    #expect(c.edge == Color(red: 0xdd / 255.0, green: 0, blue: 0))
  }

  @Test func requiredButFilledKeepsTintEdge() {
    let c = FormFieldChrome.of(
      item(yours: true, required: true, empty: false, accent: .init(color: "#ff0000", strength: 0.25, setting: nil)),
      settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.edge == Color(red: 1, green: 0, blue: 0))
  }

  @Test func requiredWithoutTheSettingKeepsTintEdge() {
    var settings = s
    settings.required = nil
    let c = FormFieldChrome.of(
      item(yours: true, required: true, empty: true, accent: .init(color: "#ff0000", strength: 0.25, setting: nil)),
      settings: settings, boxHeight: 20, viewScale: 1)
    #expect(c.edge == Color(red: 1, green: 0, blue: 0))
  }

  @Test func notYoursDrawsNothing() {
    let c = FormFieldChrome.of(
      item(yours: false, required: true, empty: true, lookJson: #"{"border":null}"#, placeholder: nil),
      settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.fill == nil)
    #expect(c.edge == nil)
    #expect(c.edgeWidth == 0)
    #expect(c.placeholder == nil)
  }

  @Test func defaultEdgeWhenNoAccentAndNoOwnBorder() {
    let c = FormFieldChrome.of(
      item(yours: true, lookJson: #"{"border":null}"#), settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.fill == nil)
    #expect(c.edge == Color(red: 0, green: 0, blue: 1))
    #expect(c.edgeWidth == 1)
  }

  @Test func ownBorderDrawsNoDefaultEdge() {
    let c = FormFieldChrome.of(item(yours: true), settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.edge == nil)
    #expect(c.edgeWidth == 0)
  }

  @Test func placeholderTakesTheSettingsColorAndTheItemsWordsAndAlign() {
    let c = FormFieldChrome.of(item(yours: true), settings: s, boxHeight: 20, viewScale: 1)
    #expect(c.placeholder == "Name")
    #expect(c.placeholderColor == Color(red: 0x80 / 255.0, green: 0x80 / 255.0, blue: 0x80 / 255.0))
    #expect(c.placeholderAlign == .center)
  }

  @Test func placeholderSizeCapsAtSeventyPercent() {
    let c = FormFieldChrome.of(
      item(yours: true, lookJson: #"{"border":null,"fontSize":24}"#), settings: s, boxHeight: 20,
      viewScale: 1)
    #expect(abs(c.placeholderSize - 14) < 0.0001)
  }

  @Test func placeholderSizeFallsBackTo12AndScales() {
    let c = FormFieldChrome.of(
      item(yours: true, lookJson: #"{"border":null}"#), settings: s, boxHeight: 100, viewScale: 2)
    #expect(abs(c.placeholderSize - 24) < 0.0001)
  }

  @Test func aLookThatDoesNotDecodeIsNoLook() {
    let c = FormFieldChrome.of(
      item(yours: true, lookJson: "not json"), settings: s, boxHeight: 100, viewScale: 1)
    #expect(c.edge == Color(red: 0, green: 0, blue: 1))
    #expect(abs(c.placeholderSize - 12) < 0.0001)
  }

  /// The page drawn at one view point per PDF point, turned `rotation`
  /// degrees by the stage.
  func visiblePage(_ info: PageInfo, rotation: Double) -> StageVisiblePage {
    let turned = rotation == 90 || rotation == 270
    let viewWidth = turned ? info.height : info.width
    let viewHeight = turned ? info.width : info.height
    return StageVisiblePage(
      page: info.page, pageIndex: info.index, x: 0, y: 0, width: viewWidth, height: viewHeight,
      rotation: rotation, contentScale: 1, screenX: 0, screenY: 0,
      transform: StagePageTransform(
        rotation: rotation, viewWidth: viewWidth, viewHeight: viewHeight,
        contentWidth: info.width, contentHeight: info.height, deviceWidth: viewWidth,
        deviceHeight: viewHeight, renderScale: 1, viewScale: 1, baseScale: 1, zoom: 1),
      visibleRect: Rect(x: 0, y: 0, width: info.width, height: info.height))
  }

  /// A widget's box lands on its `bounds` as the stage turns the page: a
  /// quarter turn swaps its width and height and moves it with the page.
  @Test(arguments: [0, 90, 180, 270])
  func boxLandsOnBoundsOnATurnedPage(turn: Int) {
    let info = PageInfo(page: PageRef(pageObjectNumber: 1), index: 0, width: 612, height: 792, rotation: 0)
    let widget = item(yours: true)
    let local = visiblePage(info, rotation: Double(turn)).localRect(widget.bounds, info: info)
    // bounds: x 100, y 50, 40 wide, 20 tall, on a 612 × 792 page.
    let expected: CGRect = switch turn {
    case 90: CGRect(x: 792 - 50 - 20, y: 100, width: 20, height: 40)
    case 180: CGRect(x: 612 - 100 - 40, y: 792 - 50 - 20, width: 40, height: 20)
    case 270: CGRect(x: 50, y: 612 - 100 - 40, width: 20, height: 40)
    default: CGRect(x: 100, y: 50, width: 40, height: 20)
    }
    #expect(abs(local.minX - expected.minX) < 0.001)
    #expect(abs(local.minY - expected.minY) < 0.001)
    #expect(abs(local.width - expected.width) < 0.001)
    #expect(abs(local.height - expected.height) < 0.001)
  }

  /// A widget turned a quarter: its `bounds` (20 wide, 40 tall) hold the
  /// turned frame (40 wide, 20 tall). `bounds` lands on the page as it is,
  /// and the placeholder is capped by the frame's height, not by the
  /// height of `bounds`.
  @Test func aTurnedWidgetCapsByItsFrameAndLandsOnItsBounds() {
    let info = PageInfo(page: PageRef(pageObjectNumber: 1), index: 0, width: 612, height: 792, rotation: 0)
    let widget = item(
      yours: true, lookJson: #"{"border":null,"fontSize":24}"#,
      bounds: Rect(x: 110, y: 40, width: 20, height: 40),
      frame: Rect(x: 100, y: 50, width: 40, height: 20), rotation: 90)
    let viewScale: CGFloat = 1
    let local = visiblePage(info, rotation: 0).localRect(widget.bounds, info: info)
    #expect(abs(local.minX - 110) < 0.001)
    #expect(abs(local.minY - 40) < 0.001)
    #expect(abs(local.width - 20) < 0.001)
    #expect(abs(local.height - 40) < 0.001)

    let c = FormFieldChrome.of(
      widget, settings: s, boxHeight: widget.frame.height * viewScale, viewScale: viewScale)
    // 0.7 of the frame's 20, where the bounds' 40 would allow the full 24.
    #expect(abs(c.placeholderSize - 14) < 0.0001)
  }
}
