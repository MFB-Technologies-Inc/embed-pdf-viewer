public import EmbedPDFBindings

/// A tool's id in a document's pointer hub, the interaction plugin's
/// ``InteractionCapability``, which every plugin's tools join: the
/// annotation plugin's authoring tools, the form plugin's field tools, and
/// the hub's own. `rawValue` is the wire string.
///
/// The set is open, so this is a struct rather than an enum, the way
/// `Notification.Name` is: the constants are the built-in tools, and an app's
/// own tool, registered through `InteractionCapability.registerTool(_:replace:)`
/// or the annotation settings' tool table, is a string literal or
/// `ToolID("laser")`. A tool a newer engine adds needs no new constant to
/// pass, and adding one breaks no caller's `switch`.
public struct ToolID: RawRepresentable, Hashable, Sendable, Codable,
  ExpressibleByStringLiteral, CustomStringConvertible
{
  public let rawValue: String

  /// A tool id from its wire string, such as `"form-text"`. Any string is accepted.
  public init(rawValue: String) { self.rawValue = rawValue }

  /// A tool id from its wire string, without the `rawValue:` label.
  public init(_ rawValue: String) { self.rawValue = rawValue }

  /// A tool id written as a string literal: `"laser"`.
  public init(stringLiteral rawValue: String) { self.rawValue = rawValue }

  public var description: String { rawValue }

  // The hub's own.
  /// `pointer`: selects text, edits annotations, fills forms and follows
  /// links. The default tool.
  ///
  /// That's what it does with the pointer samples it gets. An `EmbedPDFUI`
  /// reader sends it taps but not drags, which pan the page: a tap selects
  /// an annotation, and moving or resizing one by a drag needs another tool,
  /// such as ``pan``.
  public static let pointer = ToolID("pointer")
  /// `pan`: a drag scrolls, like a hand tool. It still edits annotations and
  /// follows links, but a drag doesn't select text. In an `EmbedPDFUI` reader,
  /// form fields take taps, and a long press selects text, only under the
  /// default tool.
  public static let pan = ToolID("pan")
  /// `zoom`: for a drag that draws a box and zooms to it. The package has no
  /// handler for it, so it does nothing until you register one for tools that
  /// enable `zoom-box`.
  public static let zoom = ToolID("zoom")
  // The render plugin's.
  /// `snapshot`: a box dragged on a page, or a click for the whole page, takes
  /// that part of the page as an image.
  public static let snapshot = ToolID("snapshot")
  // The form plugin's.
  /// `form-fill`: fill-only mode. Form fields are fillable, links still work,
  /// and annotations can't be edited. In an `EmbedPDFUI` reader, fields take
  /// taps only under the default tool, so make this one the default.
  public static let formFill = ToolID("form-fill")
  /// `form-edit`: form design mode's resting tool. Fields select, move and
  /// resize like annotations instead of taking input.
  public static let formEdit = ToolID("form-edit")
  /// Places a text field.
  public static let formText = ToolID("form-text")
  /// Places a checkbox.
  public static let formCheckbox = ToolID("form-checkbox")
  /// Places a radio button.
  public static let formRadio = ToolID("form-radio")
  /// Places a combo box: a drop-down list.
  public static let formCombobox = ToolID("form-combobox")
  /// Places a list box.
  public static let formListbox = ToolID("form-listbox")
  /// Places a push button. Its caption is its text, and what it does is its
  /// actions.
  public static let formButton = ToolID("form-button")
  /// Places a signature field: an empty box that signing draws the mark into
  /// later.
  public static let formSignature = ToolID("form-signature")
  /// An image field: a push button that takes a picture and shows it alone.
  public static let formImage = ToolID("form-image")
  // The form plugin's signing tools: each places a required field with the
  // purpose its id names, but the day of signing, which is not required.
  /// Places a required signature field for the signer.
  public static let signerSignature = ToolID("signer-signature")
  /// Places a required image field for the signer's initials.
  public static let signerInitials = ToolID("signer-initials")
  /// Places a read-only date field (`yyyy-mm-dd`) that's filled with the day of
  /// signing. It's the one signing field that isn't required.
  public static let signerDateSigned = ToolID("signer-date-signed")
  /// Places a required text field for the signer's name.
  public static let signerName = ToolID("signer-name")
  /// Places a required text field for the signer's email address.
  public static let signerEmail = ToolID("signer-email")
  /// Places a required text field for the signer's organization.
  public static let signerOrganization = ToolID("signer-organization")
  /// Places a required text field for the signer's title in their
  /// organization.
  public static let signerOrganizationTitle = ToolID("signer-organization-title")
  // The annotation plugin's.
  /// Draws a rectangle. A click places an 80 by 60 point one.
  public static let square = ToolID("square")
  /// Draws an ellipse. A click places an 80 by 60 point one.
  public static let circle = ToolID("circle")
  /// Draws a straight line. A click places an 80 point one.
  public static let line = ToolID("line")
  /// Draws a distance measurement: a dimension line with arrows at both ends
  /// and the length as its caption.
  public static let distance = ToolID("distance")
  /// Draws the known length that calibrates a page's measurement scale. The
  /// line is captured for the measurement plugin, not created as an annotation.
  public static let calibrate = ToolID("calibrate")
  /// Draws a closed polygon, one vertex per click.
  public static let polygon = ToolID("polygon")
  /// Draws an open polyline, one vertex per click.
  public static let polyline = ToolID("polyline")
  /// Draws a perimeter measurement: a polyline captioned with its length.
  public static let perimeter = ToolID("perimeter")
  /// Draws an area measurement: a polygon captioned with the area it encloses.
  public static let area = ToolID("area")
  /// Draws freehand. Strokes drawn within 800 ms of each other join one ink
  /// annotation. Change the window, or end joining, with
  /// ``AnnotationToolsCapability/setInkBehavior(_:for:)``.
  public static let ink = ToolID("ink")
  /// Draws a freehand highlighter stroke, multiplied over the page, that
  /// straightens a nearly straight stroke and joins strokes drawn within
  /// 800 ms of each other, as `ink` does. Turn either off with
  /// ``AnnotationToolsCapability/setInkBehavior(_:for:)``.
  public static let inkHighlight = ToolID("ink-highlight")
  /// Erases the part of an ink stroke it passes over, highlighter strokes
  /// included. Its width is its `strokeWidth` default, in page points. One
  /// gesture is one undo step.
  public static let inkEraser = ToolID("ink-eraser")
  /// Places a text box. A click places a 180 by 40 point one.
  public static let freeText = ToolID("free-text")
  /// Draws a text box with a callout line that points at something.
  public static let freeTextCallout = ToolID("free-text-callout")
  /// Highlights the text you select.
  public static let highlight = ToolID("highlight")
  /// Marks content for redaction: select text, or drag to mark an area. The
  /// mark removes nothing until a redaction is applied.
  public static let redact = ToolID("redact")
  /// Underlines the text you select.
  public static let underline = ToolID("underline")
  /// Strikes out the text you select.
  public static let strikeout = ToolID("strikeout")
  /// Puts a squiggly underline under the text you select.
  public static let squiggly = ToolID("squiggly")
  /// Marks where text should be inserted, with a caret at the selection.
  public static let insertText = ToolID("insert-text")
  /// Marks the selected text to be replaced: strikes it out and adds a caret
  /// for the replacement.
  public static let replaceText = ToolID("replace-text")
  /// Places a stamp. Arming a stamp switches to this tool, and each click
  /// places the armed stamp.
  public static let stamp = ToolID("stamp")
  /// Draws a link area.
  public static let link = ToolID("link")
  /// Places a sticky note that doesn't scale or rotate with the page.
  public static let note = ToolID("note")
  /// Places a file attachment, asking for the file. The icon doesn't scale or
  /// rotate with the page.
  public static let attachment = ToolID("attachment")

  /// The built-in constants above. It isn't every tool id: any string is a
  /// `ToolID`, and an app registers tools of its own under ids of its own.
  public static let builtIn: [ToolID] = [
    .pointer, .pan, .zoom, .snapshot, .formFill, .formEdit, .formText, .formCheckbox, .formRadio,
    .formCombobox, .formListbox, .formButton, .formSignature, .formImage, .signerSignature,
    .signerInitials, .signerDateSigned, .signerName, .signerEmail, .signerOrganization,
    .signerOrganizationTitle, .square, .circle, .line, .distance,
    .calibrate, .polygon, .polyline, .perimeter, .area, .ink, .inkHighlight, .inkEraser,
    .freeText, .freeTextCallout, .highlight, .redact, .underline, .strikeout, .squiggly, .insertText,
    .replaceText, .stamp, .link, .note, .attachment,
  ]
}

extension InteractionTool {
  /// `id` as a ``ToolID``.
  public var toolID: ToolID { ToolID(rawValue: id) }
}

extension AnnotationTool {
  /// `id` as a ``ToolID``.
  public var toolID: ToolID { ToolID(rawValue: id) }
}
