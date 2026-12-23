public import EmbedPDFBindings
import Foundation

// Typed drafts and patches for free text, carets and links, and patches for
// stamps and file attachments. The rules are in `AnnotationDraft.swift`;
// each member's own rule is the engine's (`read_field` in
// `crates/epdf-engine/src/features/annotation/write/prepare.rs`).
//
// Stamps and file attachments have no draft: a create needs their image or
// file bytes beside the field bag (`resource_roles` in `prepare.rs`), which
// `AnnotationCapability.create` doesn't carry. Place a stamp with
// `AnnotationDraftsCapability.armStamp(_:targetWidth:)`.

// ── free text ───────────────────────────────────────────────────────────────

/// A new free text: a text box drawn on the page.
public struct FreeTextAnnotationDraft: AnnotationDraft, Hashable {
  /// The text box, page space, before rotation.
  public var box: Rect
  /// `/Contents`: the text, plain. The engine lays it out in the body
  /// style below. Styled runs are `richText`; a draft that sets both needs
  /// `contents` to be `richText`'s plain text.
  public var contents: Nullable<String>?
  /// The body font: a standard font's name, such as `helvetica`.
  public var fontFamily: String?
  /// Points, above 0.
  public var fontSize: Double?
  /// The body text color. Inline styles can give individual runs their own color.
  public var fontColor: AnnotationColor?
  /// How the body text aligns horizontally in the box, including justified text.
  public var textAlign: AnnotationTextAlignment?
  /// Positions the text at the top, center, or bottom of the box.
  public var verticalAlign: AnnotationVerticalAlignment?
  /// The border, kept in `/DA`.
  public var color: AnnotationColor?
  /// `/C`, the fill. `.null` is none.
  public var interiorColor: Nullable<AnnotationColor>?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// The border width, 0 or more; 0 draws no border.
  public var strokeWidth: Double?
  /// Use `.solid` for a continuous stroke or `.dashed` to use the dash pattern.
  public var borderStyle: AnnotationBorderStyle?
  /// The dash lengths, each 0 or more, at least one. `.null` is none.
  public var dashArray: Nullable<[Double]>?
  /// `/BE`: a cloudy border's intensity, above 0. `.null` is a plain border.
  /// Saved in the PDF, but a text box's border is drawn plain.
  public var cloudyIntensity: Nullable<Double>?
  /// Degrees. `.null` is none.
  public var rotation: Nullable<Double>?
  /// `.null` is the engine's default, a plain text box.
  public var intent: Nullable<AnnotationFreeTextIntent>?
  /// A callout's leader line. `.null` is none.
  public var calloutLine: Nullable<AnnotationCalloutLine>?
  /// The ending at the called-out end of `calloutLine`. `.null` is none.
  public var lineEnding: Nullable<AnnotationLineEnding>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The text as styled runs. It sets `contents` to its plain text, and a
  /// draft that gives both needs them to agree. Left out, the engine makes
  /// one unstyled run per line of `contents`. There is no `.null`: a free
  /// text always has rich text.
  public var richText: AnnotationRichText?
  /// The fields every annotation shares.
  public var common: AnnotationCommonFields

  /// Start a text box at `box` in page space, before rotation. If you supply both `contents` and
  /// `richText`, their plain text must match.
  public init(
    box: Rect, contents: Nullable<String>? = nil, fontFamily: String? = nil,
    fontSize: Double? = nil, fontColor: AnnotationColor? = nil,
    textAlign: AnnotationTextAlignment? = nil, verticalAlign: AnnotationVerticalAlignment? = nil,
    color: AnnotationColor? = nil, interiorColor: Nullable<AnnotationColor>? = nil,
    opacity: Double? = nil, strokeWidth: Double? = nil, borderStyle: AnnotationBorderStyle? = nil,
    dashArray: Nullable<[Double]>? = nil, cloudyIntensity: Nullable<Double>? = nil,
    rotation: Nullable<Double>? = nil, intent: Nullable<AnnotationFreeTextIntent>? = nil,
    calloutLine: Nullable<AnnotationCalloutLine>? = nil,
    lineEnding: Nullable<AnnotationLineEnding>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: AnnotationRichText? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.box = box
    self.contents = contents
    self.fontFamily = fontFamily
    self.fontSize = fontSize
    self.fontColor = fontColor
    self.textAlign = textAlign
    self.verticalAlign = verticalAlign
    self.color = color
    self.interiorColor = interiorColor
    self.opacity = opacity
    self.strokeWidth = strokeWidth
    self.borderStyle = borderStyle
    self.dashArray = dashArray
    self.cloudyIntensity = cloudyIntensity
    self.rotation = rotation
    self.intent = intent
    self.calloutLine = calloutLine
    self.lineEnding = lineEnding
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try FreeTextFields(
      subtype: .freeText, box: box, contents: contents, fontFamily: fontFamily, fontSize: fontSize,
      fontColor: fontColor, textAlign: textAlign, verticalAlign: verticalAlign, color: color,
      interiorColor: interiorColor, opacity: opacity, strokeWidth: strokeWidth,
      borderStyle: borderStyle, dashArray: dashArray, cloudyIntensity: cloudyIntensity,
      rotation: rotation, intent: intent, calloutLine: calloutLine, lineEnding: lineEnding,
      blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encode(to: encoder)
  }
}

/// A change to a free text, or to a free-text tool's defaults. A member
/// left `nil` keeps its value.
public struct FreeTextAnnotationPatch: AnnotationPatch, Hashable {
  /// Moves or resizes the text box.
  public var box: Rect?
  /// Replaces the text, plain. `.null` removes it.
  public var contents: Nullable<String>?
  /// The body font. Pass a standard font name such as `helvetica`.
  public var fontFamily: String?
  /// The body text size in points. Use a value above 0.
  public var fontSize: Double?
  /// The body text color. Inline styles can give individual runs their own color.
  public var fontColor: AnnotationColor?
  /// How the body text aligns horizontally in the box, including justified text.
  public var textAlign: AnnotationTextAlignment?
  /// Positions the text at the top, center, or bottom of the box.
  public var verticalAlign: AnnotationVerticalAlignment?
  /// The color of the box border and any callout line.
  public var color: AnnotationColor?
  /// `.null` removes the fill.
  public var interiorColor: Nullable<AnnotationColor>?
  /// Opacity from 0 (transparent) to 1 (opaque).
  public var opacity: Double?
  /// Border width in points. Use 0 to draw no border.
  public var strokeWidth: Double?
  /// Use `.solid` for a continuous stroke or `.dashed` to use the dash pattern.
  public var borderStyle: AnnotationBorderStyle?
  /// `.null` removes the pattern.
  public var dashArray: Nullable<[Double]>?
  /// `.null` makes the border plain. Saved in the PDF, but a text box's border
  /// is drawn plain.
  public var cloudyIntensity: Nullable<Double>?
  /// `.null` removes the rotation.
  public var rotation: Nullable<Double>?
  /// `.null` removes the intent.
  public var intent: Nullable<AnnotationFreeTextIntent>?
  /// `.null` removes the leader line.
  public var calloutLine: Nullable<AnnotationCalloutLine>?
  /// `.null` removes the ending.
  public var lineEnding: Nullable<AnnotationLineEnding>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// Replaces the text with styled runs. It sets `contents` to its plain
  /// text, and a patch that gives both needs them to agree. A `body` it
  /// gives replaces the body style whole. There is no `.null`.
  public var richText: AnnotationRichText?
  /// The fields every annotation shares. A patch leaves `nm` out.
  public var common: AnnotationCommonFields

  /// Change the text box geometry, text, or appearance. Leave a field `nil` to keep its value. If
  /// you supply both `contents` and `richText`, their plain text must match.
  public init(
    box: Rect? = nil, contents: Nullable<String>? = nil, fontFamily: String? = nil,
    fontSize: Double? = nil, fontColor: AnnotationColor? = nil,
    textAlign: AnnotationTextAlignment? = nil, verticalAlign: AnnotationVerticalAlignment? = nil,
    color: AnnotationColor? = nil, interiorColor: Nullable<AnnotationColor>? = nil,
    opacity: Double? = nil, strokeWidth: Double? = nil, borderStyle: AnnotationBorderStyle? = nil,
    dashArray: Nullable<[Double]>? = nil, cloudyIntensity: Nullable<Double>? = nil,
    rotation: Nullable<Double>? = nil, intent: Nullable<AnnotationFreeTextIntent>? = nil,
    calloutLine: Nullable<AnnotationCalloutLine>? = nil,
    lineEnding: Nullable<AnnotationLineEnding>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: AnnotationRichText? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.box = box
    self.contents = contents
    self.fontFamily = fontFamily
    self.fontSize = fontSize
    self.fontColor = fontColor
    self.textAlign = textAlign
    self.verticalAlign = verticalAlign
    self.color = color
    self.interiorColor = interiorColor
    self.opacity = opacity
    self.strokeWidth = strokeWidth
    self.borderStyle = borderStyle
    self.dashArray = dashArray
    self.cloudyIntensity = cloudyIntensity
    self.rotation = rotation
    self.intent = intent
    self.calloutLine = calloutLine
    self.lineEnding = lineEnding
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try FreeTextFields(
      subtype: nil, box: box, contents: contents, fontFamily: fontFamily, fontSize: fontSize,
      fontColor: fontColor, textAlign: textAlign, verticalAlign: verticalAlign, color: color,
      interiorColor: interiorColor, opacity: opacity, strokeWidth: strokeWidth,
      borderStyle: borderStyle, dashArray: dashArray, cloudyIntensity: cloudyIntensity,
      rotation: rotation, intent: intent, calloutLine: calloutLine, lineEnding: lineEnding,
      blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let fields = try FreeTextFields(from: decoder)
    self.init(
      box: fields.box, contents: fields.contents, fontFamily: fields.fontFamily,
      fontSize: fields.fontSize, fontColor: fields.fontColor, textAlign: fields.textAlign,
      verticalAlign: fields.verticalAlign, color: fields.color,
      interiorColor: fields.interiorColor, opacity: fields.opacity,
      strokeWidth: fields.strokeWidth, borderStyle: fields.borderStyle,
      dashArray: fields.dashArray, cloudyIntensity: fields.cloudyIntensity,
      rotation: fields.rotation, intent: fields.intent, calloutLine: fields.calloutLine,
      lineEnding: fields.lineEnding, blendMode: fields.blendMode,
      richText: try AnnotationSharedMembers.decodeFreeTextRichText(from: decoder),
      common: try AnnotationCommonFields(from: decoder))
  }
}

private struct FreeTextFields: Encodable {
  var subtype: AnnotationSubtype?
  var box: Rect?
  var contents: Nullable<String>?
  var fontFamily: String?
  var fontSize: Double?
  var fontColor: AnnotationColor?
  var textAlign: AnnotationTextAlignment?
  var verticalAlign: AnnotationVerticalAlignment?
  var color: AnnotationColor?
  var interiorColor: Nullable<AnnotationColor>?
  var opacity: Double?
  var strokeWidth: Double?
  var borderStyle: AnnotationBorderStyle?
  var dashArray: Nullable<[Double]>?
  var cloudyIntensity: Nullable<Double>?
  var rotation: Nullable<Double>?
  var intent: Nullable<AnnotationFreeTextIntent>?
  var calloutLine: Nullable<AnnotationCalloutLine>?
  var lineEnding: Nullable<AnnotationLineEnding>?
  var blendMode: AnnotationBlendMode?

  private enum CodingKeys: String, CodingKey {
    case subtype, box, contents, fontFamily, fontSize, fontColor, textAlign, verticalAlign, color,
      interiorColor, opacity, strokeWidth, borderStyle, dashArray, cloudyIntensity, rotation,
      intent, calloutLine, lineEnding, blendMode
  }

  func encode(to encoder: any Encoder) throws {
    var container = encoder.container(keyedBy: CodingKeys.self)
    try container.encodeIfPresent(subtype?.rawValue, forKey: .subtype)
    try container.encodeIfPresent(box.map(WireRect.init), forKey: .box)
    try container.encodeIfPresent(contents, forKey: .contents)
    try container.encodeIfPresent(fontFamily, forKey: .fontFamily)
    try container.encodeIfPresent(fontSize, forKey: .fontSize)
    try container.encodeIfPresent(fontColor, forKey: .fontColor)
    try container.encodeIfPresent(textAlign, forKey: .textAlign)
    try container.encodeIfPresent(verticalAlign, forKey: .verticalAlign)
    try container.encodeIfPresent(color, forKey: .color)
    try container.encodeIfPresent(interiorColor, forKey: .interiorColor)
    try container.encodeIfPresent(opacity, forKey: .opacity)
    try container.encodeIfPresent(strokeWidth, forKey: .strokeWidth)
    try container.encodeIfPresent(borderStyle, forKey: .borderStyle)
    try container.encodeIfPresent(dashArray, forKey: .dashArray)
    try container.encodeIfPresent(cloudyIntensity, forKey: .cloudyIntensity)
    try container.encodeIfPresent(rotation, forKey: .rotation)
    try container.encodeIfPresent(intent, forKey: .intent)
    try container.encodeIfPresent(calloutLine, forKey: .calloutLine)
    try container.encodeIfPresent(lineEnding, forKey: .lineEnding)
    try container.encodeIfPresent(blendMode, forKey: .blendMode)
  }
}

extension FreeTextFields {
  /// A patch's members.
  init(from decoder: any Decoder) throws {
    let container = try decoder.container(keyedBy: CodingKeys.self)
    box = try container.decodeRectIfPresent(forKey: .box)
    contents = try container.decodeNullableIfPresent(String.self, forKey: .contents)
    fontFamily = try container.decodeIfPresent(String.self, forKey: .fontFamily)
    fontSize = try container.decodeIfPresent(Double.self, forKey: .fontSize)
    fontColor = try container.decodeIfPresent(AnnotationColor.self, forKey: .fontColor)
    textAlign = try container.decodeIfPresent(AnnotationTextAlignment.self, forKey: .textAlign)
    verticalAlign = try container.decodeIfPresent(AnnotationVerticalAlignment.self, forKey: .verticalAlign)
    color = try container.decodeIfPresent(AnnotationColor.self, forKey: .color)
    interiorColor = try container.decodeNullableIfPresent(AnnotationColor.self, forKey: .interiorColor)
    opacity = try container.decodeIfPresent(Double.self, forKey: .opacity)
    strokeWidth = try container.decodeIfPresent(Double.self, forKey: .strokeWidth)
    borderStyle = try container.decodeIfPresent(AnnotationBorderStyle.self, forKey: .borderStyle)
    dashArray = try container.decodeNullableIfPresent([Double].self, forKey: .dashArray)
    cloudyIntensity = try container.decodeNullableIfPresent(Double.self, forKey: .cloudyIntensity)
    rotation = try container.decodeNullableIfPresent(Double.self, forKey: .rotation)
    intent = try container.decodeNullableIfPresent(AnnotationFreeTextIntent.self, forKey: .intent)
    if container.contains(.calloutLine) {
      if try container.decodeNil(forKey: .calloutLine) {
        calloutLine = .null
      } else {
        let points = try container.decode([ReadPoint].self, forKey: .calloutLine).map(\.point)
        guard let line = AnnotationCalloutLine(points: points) else {
          throw DecodingError.dataCorruptedError(
            forKey: .calloutLine, in: container,
            debugDescription: "a callout line has two or three points")
        }
        calloutLine = .value(line)
      }
    }
    lineEnding = try container.decodeNullableIfPresent(AnnotationLineEnding.self, forKey: .lineEnding)
    blendMode = try container.decodeIfPresent(AnnotationBlendMode.self, forKey: .blendMode)
  }
}

// ── caret ───────────────────────────────────────────────────────────────────

/// A new caret: an insertion mark.
public struct CaretAnnotationDraft: AnnotationDraft, Hashable {
  /// The caret's box, page space, before rotation.
  public var box: Rect
  /// `/C`. A caret always has one, so there is no `.null`.
  public var color: AnnotationColor?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// Degrees. `.null` is none.
  public var rotation: Nullable<Double>?
  /// `.null` is an insertion.
  public var intent: Nullable<AnnotationCaretIntent>?
  /// `/Contents`: the text to insert. `.null` is none.
  public var contents: Nullable<String>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a draft that gives both needs them to agree. `.null` is a
  /// plain comment.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares.
  public var common: AnnotationCommonFields

  /// Place a caret within `box` in page space, before rotation. Use `intent` to mark replacement
  /// text.
  public init(
    box: Rect, color: AnnotationColor? = nil, opacity: Double? = nil,
    rotation: Nullable<Double>? = nil, intent: Nullable<AnnotationCaretIntent>? = nil,
    contents: Nullable<String>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.box = box
    self.color = color
    self.opacity = opacity
    self.rotation = rotation
    self.intent = intent
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try CaretFields(
      subtype: .caret, box: box, color: color, opacity: opacity, rotation: rotation, intent: intent,
      contents: contents, blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encode(to: encoder)
  }
}

/// A change to a caret, or to a caret tool's defaults. A member left `nil`
/// keeps its value.
public struct CaretAnnotationPatch: AnnotationPatch, Hashable {
  /// Moves or resizes the caret.
  public var box: Rect?
  /// The color of the caret mark.
  public var color: AnnotationColor?
  /// Opacity from 0 (transparent) to 1 (opaque).
  public var opacity: Double?
  /// `.null` removes the rotation.
  public var rotation: Nullable<Double>?
  /// `.null` makes it an insertion.
  public var intent: Nullable<AnnotationCaretIntent>?
  /// `.null` removes `/Contents`.
  public var contents: Nullable<String>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a patch that gives both needs them to agree. `.null` makes
  /// the comment plain and keeps `contents`.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares. A patch leaves `nm` out.
  public var common: AnnotationCommonFields

  /// Move a caret or change its appearance or comment. Leave a field `nil` to keep its value.
  public init(
    box: Rect? = nil, color: AnnotationColor? = nil, opacity: Double? = nil,
    rotation: Nullable<Double>? = nil, intent: Nullable<AnnotationCaretIntent>? = nil,
    contents: Nullable<String>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.box = box
    self.color = color
    self.opacity = opacity
    self.rotation = rotation
    self.intent = intent
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try CaretFields(
      subtype: nil, box: box, color: color, opacity: opacity, rotation: rotation, intent: intent,
      contents: contents, blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let fields = try CaretFields(from: decoder)
    self.init(
      box: fields.box, color: fields.color, opacity: fields.opacity, rotation: fields.rotation,
      intent: fields.intent, contents: fields.contents, blendMode: fields.blendMode,
      richText: try AnnotationSharedMembers.decodeRichText(from: decoder),
      common: try AnnotationCommonFields(from: decoder))
  }
}

private struct CaretFields: Encodable {
  var subtype: AnnotationSubtype?
  var box: Rect?
  var color: AnnotationColor?
  var opacity: Double?
  var rotation: Nullable<Double>?
  var intent: Nullable<AnnotationCaretIntent>?
  var contents: Nullable<String>?
  var blendMode: AnnotationBlendMode?

  private enum CodingKeys: String, CodingKey {
    case subtype, box, color, opacity, rotation, intent, contents, blendMode
  }

  func encode(to encoder: any Encoder) throws {
    var container = encoder.container(keyedBy: CodingKeys.self)
    try container.encodeIfPresent(subtype?.rawValue, forKey: .subtype)
    try container.encodeIfPresent(box.map(WireRect.init), forKey: .box)
    try container.encodeIfPresent(color, forKey: .color)
    try container.encodeIfPresent(opacity, forKey: .opacity)
    try container.encodeIfPresent(rotation, forKey: .rotation)
    try container.encodeIfPresent(intent, forKey: .intent)
    try container.encodeIfPresent(contents, forKey: .contents)
    try container.encodeIfPresent(blendMode, forKey: .blendMode)
  }
}

extension CaretFields {
  /// A patch's members.
  init(from decoder: any Decoder) throws {
    let container = try decoder.container(keyedBy: CodingKeys.self)
    box = try container.decodeRectIfPresent(forKey: .box)
    color = try container.decodeIfPresent(AnnotationColor.self, forKey: .color)
    opacity = try container.decodeIfPresent(Double.self, forKey: .opacity)
    rotation = try container.decodeNullableIfPresent(Double.self, forKey: .rotation)
    intent = try container.decodeNullableIfPresent(AnnotationCaretIntent.self, forKey: .intent)
    contents = try container.decodeNullableIfPresent(String.self, forKey: .contents)
    blendMode = try container.decodeIfPresent(AnnotationBlendMode.self, forKey: .blendMode)
  }
}

// ── link ────────────────────────────────────────────────────────────────────

/// A new link: an area that goes somewhere when activated. A link draws
/// nothing, so it takes no `blendMode`.
public struct LinkAnnotationDraft: AnnotationDraft, Hashable {
  /// `/Rect`, page space: the area that activates.
  public var rect: Rect
  /// The URL to open or the page action or destination to follow when you activate the link.
  public var target: AnnotationLinkTarget
  /// `/Contents`. `.null` is none.
  public var contents: Nullable<String>?
  /// The fields every annotation shares.
  public var common: AnnotationCommonFields

  /// Make `rect` in page space activate a URL or a page target.
  public init(
    rect: Rect, target: AnnotationLinkTarget, contents: Nullable<String>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.rect = rect
    self.target = target
    self.contents = contents
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try LinkFields(subtype: .link, rect: rect, target: .value(target), contents: contents)
      .encode(to: encoder)
    try common.encode(to: encoder)
  }
}

/// A change to a link. A member left `nil` keeps its value.
public struct LinkAnnotationPatch: AnnotationPatch, Hashable {
  /// Moves or resizes the area.
  public var rect: Rect?
  /// `.null` removes the target: the link goes nowhere.
  public var target: Nullable<AnnotationLinkTarget>?
  /// `.null` removes `/Contents`.
  public var contents: Nullable<String>?
  /// The fields every annotation shares. A patch leaves `nm` out.
  public var common: AnnotationCommonFields

  /// Move the active area or change where it goes. Use `.null` for `target` to remove the
  /// destination.
  public init(
    rect: Rect? = nil, target: Nullable<AnnotationLinkTarget>? = nil,
    contents: Nullable<String>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.rect = rect
    self.target = target
    self.contents = contents
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try LinkFields(subtype: nil, rect: rect, target: target, contents: contents).encode(to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  /// Throws for a `target` outside the three `AnnotationLinkTarget` holds.
  public init(from decoder: any Decoder) throws {
    let fields = try LinkFields(from: decoder)
    self.init(
      rect: fields.rect, target: fields.target, contents: fields.contents,
      common: try AnnotationCommonFields(from: decoder))
  }
}

private struct LinkFields: Encodable {
  var subtype: AnnotationSubtype?
  var rect: Rect?
  var target: Nullable<AnnotationLinkTarget>?
  var contents: Nullable<String>?

  private enum CodingKeys: String, CodingKey {
    case subtype, rect, target, contents
  }

  func encode(to encoder: any Encoder) throws {
    var container = encoder.container(keyedBy: CodingKeys.self)
    try container.encodeIfPresent(subtype?.rawValue, forKey: .subtype)
    try container.encodeIfPresent(rect.map(WireRect.init), forKey: .rect)
    try container.encodeIfPresent(target, forKey: .target)
    try container.encodeIfPresent(contents, forKey: .contents)
  }
}

extension LinkFields {
  /// A patch's members.
  init(from decoder: any Decoder) throws {
    let container = try decoder.container(keyedBy: CodingKeys.self)
    rect = try container.decodeRectIfPresent(forKey: .rect)
    target = try container.decodeNullableIfPresent(AnnotationLinkTarget.self, forKey: .target)
    contents = try container.decodeNullableIfPresent(String.self, forKey: .contents)
  }
}

// ── stamp ───────────────────────────────────────────────────────────────────

/// A change to a stamp. A member left `nil` keeps its value.
///
/// There is no `blendMode`: the engine sets `/BM` while it draws an
/// appearance, and it keeps a stamp's image as placed instead of drawing
/// one (`write/update.rs` in `crates/epdf-engine/src/features/annotation`),
/// so the field would be accepted and dropped.
public struct StampAnnotationPatch: AnnotationPatch, Hashable {
  /// Moves or resizes the stamp's box, page space, before rotation.
  public var box: Rect?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// Degrees. `.null` removes the rotation.
  public var rotation: Nullable<Double>?
  /// `/Name`: the stamp's name (`Approved`, or a custom one). `.null`
  /// removes it.
  public var name: Nullable<String>?
  /// How the image fills the box. `.null` removes it.
  public var fit: Nullable<AnnotationStampFit>?
  /// `.null` removes `/Contents`.
  public var contents: Nullable<String>?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a patch that gives both needs them to agree. `.null` makes
  /// the comment plain and keeps `contents`.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares. A patch leaves `nm` out.
  public var common: AnnotationCommonFields

  /// Change an existing stamp's box, appearance settings, or comment. Leave a field `nil` to keep
  /// its value and use `.null` for `fit` to remove the recorded image fit.
  public init(
    box: Rect? = nil, opacity: Double? = nil, rotation: Nullable<Double>? = nil,
    name: Nullable<String>? = nil, fit: Nullable<AnnotationStampFit>? = nil,
    contents: Nullable<String>? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.box = box
    self.opacity = opacity
    self.rotation = rotation
    self.name = name
    self.fit = fit
    self.contents = contents
    self.richText = richText
    self.common = common
  }

  private enum CodingKeys: String, CodingKey {
    case box, opacity, rotation, name, fit, contents
  }

  public func encode(to encoder: any Encoder) throws {
    var container = encoder.container(keyedBy: CodingKeys.self)
    try container.encodeIfPresent(box.map(WireRect.init), forKey: .box)
    try container.encodeIfPresent(opacity, forKey: .opacity)
    try container.encodeIfPresent(rotation, forKey: .rotation)
    try container.encodeIfPresent(name, forKey: .name)
    try container.encodeIfPresent(fit, forKey: .fit)
    try container.encodeIfPresent(contents, forKey: .contents)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let container = try decoder.container(keyedBy: CodingKeys.self)
    box = try container.decodeRectIfPresent(forKey: .box)
    opacity = try container.decodeIfPresent(Double.self, forKey: .opacity)
    rotation = try container.decodeNullableIfPresent(Double.self, forKey: .rotation)
    name = try container.decodeNullableIfPresent(String.self, forKey: .name)
    fit = try container.decodeNullableIfPresent(AnnotationStampFit.self, forKey: .fit)
    contents = try container.decodeNullableIfPresent(String.self, forKey: .contents)
    richText = try AnnotationSharedMembers.decodeRichText(from: decoder)
    common = try AnnotationCommonFields(from: decoder)
  }
}

// ── file attachment ─────────────────────────────────────────────────────────

/// A change to a file attachment's icon. A member left `nil` keeps its
/// value. The file itself is the attachment plugin's.
public struct FileAttachmentAnnotationPatch: AnnotationPatch, Hashable {
  /// Moves or resizes the icon.
  public var rect: Rect?
  /// The symbol drawn on the page for the existing attachment.
  public var icon: AnnotationFileAttachmentIcon?
  /// `/C`.
  public var color: AnnotationColor?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// `.null` removes `/Contents`.
  public var contents: Nullable<String>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a patch that gives both needs them to agree. `.null` makes
  /// the comment plain and keeps `contents`.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares. A patch leaves `nm` out.
  public var common: AnnotationCommonFields

  /// Move or resize an existing attachment icon in page space. You can also change its symbol,
  /// style, or comment. Leave a field `nil` to keep its value.
  public init(
    rect: Rect? = nil, icon: AnnotationFileAttachmentIcon? = nil, color: AnnotationColor? = nil,
    opacity: Double? = nil, contents: Nullable<String>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.rect = rect
    self.icon = icon
    self.color = color
    self.opacity = opacity
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  private enum CodingKeys: String, CodingKey {
    case rect, icon, color, opacity, contents, blendMode
  }

  public func encode(to encoder: any Encoder) throws {
    var container = encoder.container(keyedBy: CodingKeys.self)
    try container.encodeIfPresent(rect.map(WireRect.init), forKey: .rect)
    try container.encodeIfPresent(icon, forKey: .icon)
    try container.encodeIfPresent(color, forKey: .color)
    try container.encodeIfPresent(opacity, forKey: .opacity)
    try container.encodeIfPresent(contents, forKey: .contents)
    try container.encodeIfPresent(blendMode, forKey: .blendMode)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let container = try decoder.container(keyedBy: CodingKeys.self)
    rect = try container.decodeRectIfPresent(forKey: .rect)
    icon = try container.decodeIfPresent(AnnotationFileAttachmentIcon.self, forKey: .icon)
    color = try container.decodeIfPresent(AnnotationColor.self, forKey: .color)
    opacity = try container.decodeIfPresent(Double.self, forKey: .opacity)
    contents = try container.decodeNullableIfPresent(String.self, forKey: .contents)
    blendMode = try container.decodeIfPresent(AnnotationBlendMode.self, forKey: .blendMode)
    richText = try AnnotationSharedMembers.decodeRichText(from: decoder)
    common = try AnnotationCommonFields(from: decoder)
  }
}
