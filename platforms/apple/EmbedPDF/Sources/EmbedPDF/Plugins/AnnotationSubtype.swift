/// An annotation's subtype, the PDF's own `/Subtype` as the engine spells
/// it. `rawValue` is the wire string.
///
/// The set is open, so this is a struct rather than an enum: the constants
/// are the engine's subtype catalog, but the annotation plugin takes any kind
/// name, and a newer engine can add subtypes without breaking a caller's
/// `switch`. Any other subtype is a string literal or
/// `AnnotationSubtype("sound")`.
public struct AnnotationSubtype: RawRepresentable, Hashable, Sendable, Codable,
  ExpressibleByStringLiteral, CustomStringConvertible
{
  public let rawValue: String

  /// A subtype from its wire string, such as `"free-text"`. Any string is
  /// accepted.
  public init(rawValue: String) { self.rawValue = rawValue }

  /// A subtype from its wire string, without the `rawValue:` label.
  public init(_ rawValue: String) { self.rawValue = rawValue }

  /// A subtype written as a string literal: `"sound"`.
  public init(stringLiteral rawValue: String) { self.rawValue = rawValue }

  public var description: String { rawValue }

  /// `/Text`: a sticky note, an icon that opens a comment.
  public static let text = AnnotationSubtype("text")
  /// `/Link`: a clickable area that goes to a destination or a URI.
  public static let link = AnnotationSubtype("link")
  /// `/FreeText`: text drawn on the page, in a box or as a callout.
  public static let freeText = AnnotationSubtype("free-text")
  /// `/Line`: a straight line between two points, with optional line
  /// endings.
  public static let line = AnnotationSubtype("line")
  /// `/Square`: a rectangle, which needn't be square.
  public static let square = AnnotationSubtype("square")
  /// `/Circle`: an ellipse inscribed in its rectangle.
  public static let circle = AnnotationSubtype("circle")
  /// `/Polygon`: a closed shape through its vertices.
  public static let polygon = AnnotationSubtype("polygon")
  /// `/PolyLine`: an open path through its vertices.
  public static let polyline = AnnotationSubtype("polyline")
  /// `/Highlight`: text markup that tints the text behind it.
  public static let highlight = AnnotationSubtype("highlight")
  /// `/Underline`: text markup drawn under the text.
  public static let underline = AnnotationSubtype("underline")
  /// `/Squiggly`: text markup drawn as a wavy line under the text.
  public static let squiggly = AnnotationSubtype("squiggly")
  /// `/StrikeOut`: text markup drawn through the text.
  public static let strikeout = AnnotationSubtype("strikeout")
  /// `/Stamp`: a picture or a drawing placed on the page.
  public static let stamp = AnnotationSubtype("stamp")
  /// `/Caret`: a mark where text should be inserted.
  public static let caret = AnnotationSubtype("caret")
  /// `/Ink`: freehand strokes.
  public static let ink = AnnotationSubtype("ink")
  /// `/Popup`: the window that shows another annotation's comment.
  public static let popup = AnnotationSubtype("popup")
  /// `/FileAttachment`: an icon that carries an embedded file.
  public static let fileAttachment = AnnotationSubtype("file-attachment")
  /// `/Redact`: an area marked for redaction, not yet applied.
  public static let redact = AnnotationSubtype("redact")
  /// `/Widget`: a form field's appearance on the page.
  public static let widget = AnnotationSubtype("widget")
  /// An annotation whose PDF subtype the engine has no reader for.
  public static let unsupported = AnnotationSubtype("unsupported")

  /// The built-in constants above, in the engine catalog's order. It isn't
  /// every subtype: any string is an `AnnotationSubtype`, and the annotation
  /// plugin takes kinds this list doesn't name.
  public static let builtIn: [AnnotationSubtype] = [
    .text, .link, .freeText, .line, .square, .circle, .polygon, .polyline, .highlight, .underline,
    .squiggly, .strikeout, .stamp, .caret, .ink, .popup, .fileAttachment, .redact, .widget,
    .unsupported,
  ]
}
