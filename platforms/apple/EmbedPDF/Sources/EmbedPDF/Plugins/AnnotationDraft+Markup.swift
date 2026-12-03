public import EmbedPDFBindings
import Foundation

// Typed drafts and patches for the text markups (underline, squiggly,
// strikeout) and redactions. The rules are in `AnnotationDraft.swift`; each
// member's own rule is the engine's (`read_field` in
// `crates/epdf-engine/src/features/annotation/write/prepare.rs`).

// ── underline ───────────────────────────────────────────────────────────────

/// A new underline over text quads.
public struct UnderlineAnnotationDraft: AnnotationDraft, Hashable {
  /// `/QuadPoints`, page space: one quad per run of marked text, at least
  /// one.
  public var quadPoints: [Quad]
  /// `/C`. A text markup always has one, so there is no `.null`.
  public var color: AnnotationColor?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// `/Contents`. `.null` is none.
  public var contents: Nullable<String>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a draft that gives both needs them to agree. `.null` is a
  /// plain comment.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares.
  public var common: AnnotationCommonFields

  /// Mark text with a straight underline. Pass at least one quad in page space, one per run of
  /// text.
  public init(
    quadPoints: [Quad], color: AnnotationColor? = nil, opacity: Double? = nil,
    contents: Nullable<String>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.color = color
    self.opacity = opacity
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try TextMarkupFields(
      subtype: .underline, quadPoints: quadPoints, color: color, opacity: opacity, contents: contents,
      blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encode(to: encoder)
  }
}

/// A change to an underline, or to an underline tool's defaults. A member
/// left `nil` keeps its value.
public struct UnderlineAnnotationPatch: AnnotationPatch, Hashable {
  /// Replaces every quad.
  public var quadPoints: [Quad]?
  /// The color of the stroke that marks the text.
  public var color: AnnotationColor?
  /// Opacity from 0 (transparent) to 1 (opaque).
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

  /// Change the underline's style, comment, or marked text. If you change `quadPoints`, pass the
  /// full replacement list in page space.
  public init(
    quadPoints: [Quad]? = nil, color: AnnotationColor? = nil, opacity: Double? = nil,
    contents: Nullable<String>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.color = color
    self.opacity = opacity
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try TextMarkupFields(
      subtype: nil, quadPoints: quadPoints, color: color, opacity: opacity, contents: contents,
      blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let fields = try TextMarkupFields(from: decoder, strikeout: false)
    self.init(
      quadPoints: fields.quadPoints, color: fields.color, opacity: fields.opacity,
      contents: fields.contents, blendMode: fields.blendMode,
      richText: try AnnotationSharedMembers.decodeRichText(from: decoder),
      common: try AnnotationCommonFields(from: decoder))
  }
}

// ── squiggly ────────────────────────────────────────────────────────────────

/// A new squiggly underline over text quads.
public struct SquigglyAnnotationDraft: AnnotationDraft, Hashable {
  /// `/QuadPoints`, page space: one quad per run of marked text, at least
  /// one.
  public var quadPoints: [Quad]
  /// `/C`. A text markup always has one, so there is no `.null`.
  public var color: AnnotationColor?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// `/Contents`. `.null` is none.
  public var contents: Nullable<String>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a draft that gives both needs them to agree. `.null` is a
  /// plain comment.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares.
  public var common: AnnotationCommonFields

  /// Mark text with a wavy underline. Pass at least one quad in page space, one per run of text.
  public init(
    quadPoints: [Quad], color: AnnotationColor? = nil, opacity: Double? = nil,
    contents: Nullable<String>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.color = color
    self.opacity = opacity
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try TextMarkupFields(
      subtype: .squiggly, quadPoints: quadPoints, color: color, opacity: opacity, contents: contents,
      blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encode(to: encoder)
  }
}

/// A change to a squiggly underline, or to a squiggly tool's defaults. A
/// member left `nil` keeps its value.
public struct SquigglyAnnotationPatch: AnnotationPatch, Hashable {
  /// Replaces every quad.
  public var quadPoints: [Quad]?
  /// The color of the stroke that marks the text.
  public var color: AnnotationColor?
  /// Opacity from 0 (transparent) to 1 (opaque).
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

  /// Change the wavy underline's style, comment, or marked text. If you change `quadPoints`, pass
  /// the full replacement list in page space.
  public init(
    quadPoints: [Quad]? = nil, color: AnnotationColor? = nil, opacity: Double? = nil,
    contents: Nullable<String>? = nil, blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.color = color
    self.opacity = opacity
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try TextMarkupFields(
      subtype: nil, quadPoints: quadPoints, color: color, opacity: opacity, contents: contents,
      blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let fields = try TextMarkupFields(from: decoder, strikeout: false)
    self.init(
      quadPoints: fields.quadPoints, color: fields.color, opacity: fields.opacity,
      contents: fields.contents, blendMode: fields.blendMode,
      richText: try AnnotationSharedMembers.decodeRichText(from: decoder),
      common: try AnnotationCommonFields(from: decoder))
  }
}

// ── strikeout ───────────────────────────────────────────────────────────────

/// A new strikeout over text quads.
public struct StrikeoutAnnotationDraft: AnnotationDraft, Hashable {
  /// `/QuadPoints`, page space: one quad per run of marked text, at least
  /// one.
  public var quadPoints: [Quad]
  /// `/C`. A text markup always has one, so there is no `.null`.
  public var color: AnnotationColor?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// `.null` is a plain strikeout.
  public var intent: Nullable<AnnotationStrikeoutIntent>?
  /// `/Contents`. `.null` is none.
  public var contents: Nullable<String>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a draft that gives both needs them to agree. `.null` is a
  /// plain comment.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares.
  public var common: AnnotationCommonFields

  /// Mark text with a strikeout. Pass at least one quad in page space, one per run of text.
  public init(
    quadPoints: [Quad], color: AnnotationColor? = nil, opacity: Double? = nil,
    intent: Nullable<AnnotationStrikeoutIntent>? = nil, contents: Nullable<String>? = nil,
    blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.color = color
    self.opacity = opacity
    self.intent = intent
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try TextMarkupFields(
      subtype: .strikeout, quadPoints: quadPoints, color: color, opacity: opacity, contents: contents,
      blendMode: blendMode, intent: intent
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encode(to: encoder)
  }
}

/// A change to a strikeout, or to a strikeout tool's defaults. A member left
/// `nil` keeps its value.
public struct StrikeoutAnnotationPatch: AnnotationPatch, Hashable {
  /// Replaces every quad.
  public var quadPoints: [Quad]?
  /// The color of the stroke that marks the text.
  public var color: AnnotationColor?
  /// Opacity from 0 (transparent) to 1 (opaque).
  public var opacity: Double?
  /// `.null` makes it a plain strikeout.
  public var intent: Nullable<AnnotationStrikeoutIntent>?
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

  /// Change the strikeout's style, intent, comment, or marked text. If you change `quadPoints`,
  /// pass the full replacement list in page space.
  public init(
    quadPoints: [Quad]? = nil, color: AnnotationColor? = nil, opacity: Double? = nil,
    intent: Nullable<AnnotationStrikeoutIntent>? = nil, contents: Nullable<String>? = nil,
    blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.color = color
    self.opacity = opacity
    self.intent = intent
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try TextMarkupFields(
      subtype: nil, quadPoints: quadPoints, color: color, opacity: opacity, contents: contents,
      blendMode: blendMode, intent: intent
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let fields = try TextMarkupFields(from: decoder, strikeout: true)
    self.init(
      quadPoints: fields.quadPoints, color: fields.color, opacity: fields.opacity,
      intent: fields.intent, contents: fields.contents, blendMode: fields.blendMode,
      richText: try AnnotationSharedMembers.decodeRichText(from: decoder),
      common: try AnnotationCommonFields(from: decoder))
  }
}

/// The field bag the three text markups share; `subtype` is `nil` on a
/// patch.
private struct TextMarkupFields: Encodable {
  var subtype: AnnotationSubtype?
  var quadPoints: [Quad]?
  var color: AnnotationColor?
  var opacity: Double?
  var contents: Nullable<String>?
  var blendMode: AnnotationBlendMode?
  var intent: Nullable<AnnotationStrikeoutIntent>?

  private enum CodingKeys: String, CodingKey {
    case subtype, quadPoints, color, opacity, contents, blendMode, intent
  }

  func encode(to encoder: any Encoder) throws {
    var container = encoder.container(keyedBy: CodingKeys.self)
    try container.encodeIfPresent(subtype?.rawValue, forKey: .subtype)
    try container.encodeIfPresent(quadPoints.map { $0.map(WireQuad.init) }, forKey: .quadPoints)
    try container.encodeIfPresent(color, forKey: .color)
    try container.encodeIfPresent(opacity, forKey: .opacity)
    try container.encodeIfPresent(contents, forKey: .contents)
    try container.encodeIfPresent(blendMode, forKey: .blendMode)
    try container.encodeIfPresent(intent, forKey: .intent)
  }
}

extension TextMarkupFields {
  /// A patch's members. Only a strikeout declares `intent`, so the other
  /// two leave the key unread.
  init(from decoder: any Decoder, strikeout: Bool) throws {
    let container = try decoder.container(keyedBy: CodingKeys.self)
    quadPoints = try container.decodeQuadsIfPresent(forKey: .quadPoints)
    color = try container.decodeIfPresent(AnnotationColor.self, forKey: .color)
    opacity = try container.decodeIfPresent(Double.self, forKey: .opacity)
    contents = try container.decodeNullableIfPresent(String.self, forKey: .contents)
    blendMode = try container.decodeIfPresent(AnnotationBlendMode.self, forKey: .blendMode)
    if strikeout {
      intent = try container.decodeNullableIfPresent(AnnotationStrikeoutIntent.self, forKey: .intent)
    }
  }
}

// ── redaction ───────────────────────────────────────────────────────────────

/// A new redaction: marked for removal, applied later through the redaction
/// plugin. It marks text quads, an area (`rect`), or both.
public struct RedactionAnnotationDraft: AnnotationDraft, Hashable {
  /// `/QuadPoints`, page space: the text runs to remove. May be empty for an
  /// area redaction.
  public var quadPoints: [Quad]?
  /// `/Rect`, page space: the area. Left out, it bounds `quadPoints`.
  public var rect: Rect?
  /// `/C`: the outline drawn before the redaction is applied.
  public var color: AnnotationColor?
  /// `/CA`, 0 to 1.
  public var opacity: Double?
  /// `/IC`: what fills the area once applied. `.null` is no fill.
  public var interiorColor: Nullable<AnnotationColor>?
  /// `/OverlayText`: the text drawn over the area once applied. `.null` is
  /// none.
  public var overlayText: Nullable<String>?
  /// `/Repeat`: whether the overlay text tiles the area.
  public var `repeat`: Bool?
  /// The overlay text's font: a standard font's name (`helvetica`) or a
  /// registered font's key.
  public var fontFamily: String?
  /// Points, 0 or more; 0 fits the text to the area.
  public var fontSize: Double?
  /// The color of the text drawn over the area after you apply the redaction.
  public var fontColor: AnnotationColor?
  /// `justify` is refused.
  public var textAlign: AnnotationTextAlignment?
  /// `/Contents`. `.null` is none.
  public var contents: Nullable<String>?
  /// How the annotation's appearance blends with the page beneath it.
  public var blendMode: AnnotationBlendMode?
  /// The comment as styled text (`/RC`). It sets `contents` to its plain
  /// text, and a draft that gives both needs them to agree. `.null` is a
  /// plain comment.
  public var richText: Nullable<AnnotationRichText>?
  /// The fields every annotation shares.
  public var common: AnnotationCommonFields

  /// Mark an area to redact later with a page-space `rect`, a nonempty list of text quads, or both.
  /// If you give only quads, their bounds become the rectangle.
  public init(
    quadPoints: [Quad]? = nil, rect: Rect? = nil, color: AnnotationColor? = nil,
    opacity: Double? = nil, interiorColor: Nullable<AnnotationColor>? = nil,
    overlayText: Nullable<String>? = nil, repeat: Bool? = nil, fontFamily: String? = nil,
    fontSize: Double? = nil, fontColor: AnnotationColor? = nil,
    textAlign: AnnotationTextAlignment? = nil, contents: Nullable<String>? = nil,
    blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.rect = rect
    self.color = color
    self.opacity = opacity
    self.interiorColor = interiorColor
    self.overlayText = overlayText
    self.repeat = `repeat`
    self.fontFamily = fontFamily
    self.fontSize = fontSize
    self.fontColor = fontColor
    self.textAlign = textAlign
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try RedactionFields(
      subtype: .redact, quadPoints: quadPoints, rect: rect, color: color, opacity: opacity,
      interiorColor: interiorColor, overlayText: overlayText, repeat: `repeat`,
      fontFamily: fontFamily, fontSize: fontSize, fontColor: fontColor, textAlign: textAlign,
      contents: contents, blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encode(to: encoder)
  }
}

/// A change to a redaction, or to the redaction tool's defaults. A member
/// left `nil` keeps its value.
public struct RedactionAnnotationPatch: AnnotationPatch, Hashable {
  /// Replaces every quad.
  public var quadPoints: [Quad]?
  /// The replacement bounds in page space.
  public var rect: Rect?
  /// The outline color of the mark before you apply the redaction.
  public var color: AnnotationColor?
  /// Opacity of the redaction mark, from 0 (transparent) to 1 (opaque).
  public var opacity: Double?
  /// `.null` removes the fill.
  public var interiorColor: Nullable<AnnotationColor>?
  /// `.null` removes the overlay text.
  public var overlayText: Nullable<String>?
  /// Whether the overlay text tiles the area when you apply the redaction.
  public var `repeat`: Bool?
  /// The overlay font. Pass a standard font name such as `helvetica` or a registered font key.
  public var fontFamily: String?
  /// The overlay text size in points. Use 0 to fit the text to the area.
  public var fontSize: Double?
  /// The color of the text drawn over the area after you apply the redaction.
  public var fontColor: AnnotationColor?
  /// The overlay's horizontal alignment. The engine rejects `.justify` with `invalid-input`.
  public var textAlign: AnnotationTextAlignment?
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

  /// Change the marked area or the appearance of an existing redaction. Use an empty `quadPoints`
  /// list for an area mark and `.null` for `overlayText` to remove the label.
  public init(
    quadPoints: [Quad]? = nil, rect: Rect? = nil, color: AnnotationColor? = nil,
    opacity: Double? = nil, interiorColor: Nullable<AnnotationColor>? = nil,
    overlayText: Nullable<String>? = nil, repeat: Bool? = nil, fontFamily: String? = nil,
    fontSize: Double? = nil, fontColor: AnnotationColor? = nil,
    textAlign: AnnotationTextAlignment? = nil, contents: Nullable<String>? = nil,
    blendMode: AnnotationBlendMode? = nil,
    richText: Nullable<AnnotationRichText>? = nil,
    common: AnnotationCommonFields = AnnotationCommonFields()
  ) {
    self.quadPoints = quadPoints
    self.rect = rect
    self.color = color
    self.opacity = opacity
    self.interiorColor = interiorColor
    self.overlayText = overlayText
    self.repeat = `repeat`
    self.fontFamily = fontFamily
    self.fontSize = fontSize
    self.fontColor = fontColor
    self.textAlign = textAlign
    self.contents = contents
    self.blendMode = blendMode
    self.richText = richText
    self.common = common
  }

  public func encode(to encoder: any Encoder) throws {
    try RedactionFields(
      subtype: nil, quadPoints: quadPoints, rect: rect, color: color, opacity: opacity,
      interiorColor: interiorColor, overlayText: overlayText, repeat: `repeat`,
      fontFamily: fontFamily, fontSize: fontSize, fontColor: fontColor, textAlign: textAlign,
      contents: contents, blendMode: blendMode
    ).encode(to: encoder)
    try AnnotationSharedMembers.encode(richText: richText, to: encoder)
    try common.encodeAsPatch(to: encoder)
  }

  public init(from decoder: any Decoder) throws {
    let fields = try RedactionFields(from: decoder)
    self.init(
      quadPoints: fields.quadPoints, rect: fields.rect, color: fields.color,
      opacity: fields.opacity, interiorColor: fields.interiorColor,
      overlayText: fields.overlayText, repeat: fields.repeat, fontFamily: fields.fontFamily,
      fontSize: fields.fontSize, fontColor: fields.fontColor, textAlign: fields.textAlign,
      contents: fields.contents, blendMode: fields.blendMode,
      richText: try AnnotationSharedMembers.decodeRichText(from: decoder),
      common: try AnnotationCommonFields(from: decoder))
  }
}

private struct RedactionFields: Encodable {
  var subtype: AnnotationSubtype?
  var quadPoints: [Quad]?
  var rect: Rect?
  var color: AnnotationColor?
  var opacity: Double?
  var interiorColor: Nullable<AnnotationColor>?
  var overlayText: Nullable<String>?
  var `repeat`: Bool?
  var fontFamily: String?
  var fontSize: Double?
  var fontColor: AnnotationColor?
  var textAlign: AnnotationTextAlignment?
  var contents: Nullable<String>?
  var blendMode: AnnotationBlendMode?

  private enum CodingKeys: String, CodingKey {
    case subtype, quadPoints, rect, color, opacity, interiorColor, overlayText, `repeat`,
      fontFamily, fontSize, fontColor, textAlign, contents, blendMode
  }

  func encode(to encoder: any Encoder) throws {
    var container = encoder.container(keyedBy: CodingKeys.self)
    try container.encodeIfPresent(subtype?.rawValue, forKey: .subtype)
    try container.encodeIfPresent(quadPoints.map { $0.map(WireQuad.init) }, forKey: .quadPoints)
    try container.encodeIfPresent(rect.map(WireRect.init), forKey: .rect)
    try container.encodeIfPresent(color, forKey: .color)
    try container.encodeIfPresent(opacity, forKey: .opacity)
    try container.encodeIfPresent(interiorColor, forKey: .interiorColor)
    try container.encodeIfPresent(overlayText, forKey: .overlayText)
    try container.encodeIfPresent(`repeat`, forKey: .repeat)
    try container.encodeIfPresent(fontFamily, forKey: .fontFamily)
    try container.encodeIfPresent(fontSize, forKey: .fontSize)
    try container.encodeIfPresent(fontColor, forKey: .fontColor)
    try container.encodeIfPresent(textAlign, forKey: .textAlign)
    try container.encodeIfPresent(contents, forKey: .contents)
    try container.encodeIfPresent(blendMode, forKey: .blendMode)
  }
}

extension RedactionFields {
  /// A patch's members.
  init(from decoder: any Decoder) throws {
    let container = try decoder.container(keyedBy: CodingKeys.self)
    quadPoints = try container.decodeQuadsIfPresent(forKey: .quadPoints)
    rect = try container.decodeRectIfPresent(forKey: .rect)
    color = try container.decodeIfPresent(AnnotationColor.self, forKey: .color)
    opacity = try container.decodeIfPresent(Double.self, forKey: .opacity)
    interiorColor = try container.decodeNullableIfPresent(AnnotationColor.self, forKey: .interiorColor)
    overlayText = try container.decodeNullableIfPresent(String.self, forKey: .overlayText)
    `repeat` = try container.decodeIfPresent(Bool.self, forKey: .repeat)
    fontFamily = try container.decodeIfPresent(String.self, forKey: .fontFamily)
    fontSize = try container.decodeIfPresent(Double.self, forKey: .fontSize)
    fontColor = try container.decodeIfPresent(AnnotationColor.self, forKey: .fontColor)
    textAlign = try container.decodeIfPresent(AnnotationTextAlignment.self, forKey: .textAlign)
    contents = try container.decodeNullableIfPresent(String.self, forKey: .contents)
    blendMode = try container.decodeIfPresent(AnnotationBlendMode.self, forKey: .blendMode)
  }
}
