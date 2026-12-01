import CoreGraphics
import EmbedPDF
import Foundation
import SwiftUI

/// How a form field's box shows over the page: its tint, its edge and what
/// it says while it is empty.
///
/// The rules are the web layer's (`fieldTintOf`, `requiredEdgeOf`,
/// `widgetBoxStyleOf` and `fieldPlaceholderStyleOf` in
/// `packages/framework/web`). A box with an `accent` fills with the accent's
/// color at its `strength` and has an edge in the color itself. A box that
/// is the user's (`yours`) with no accent and no border of its own has an
/// edge in the form's `fields.border`. A box that is the user's, `required`
/// and still `empty` has its edge in `fields.required` while that setting
/// gives a color, over either of those edges and over a border of its own.
/// An edge is one view point wide, at any zoom.
///
/// `package` so the UI tests reach it without `@testable`.
package struct FormFieldChrome: Equatable, Sendable {
  /// The box's fill; `nil` for none.
  package var fill: Color?
  /// The box's edge, drawn inside it; `nil` for none.
  package var edge: Color?
  /// How wide `edge` is in view points: 1 with an edge, 0 without.
  package var edgeWidth: CGFloat
  /// What the box says while it is empty and the user's; `nil` for nothing.
  package var placeholder: String?
  /// The color of `placeholder`: the form's `fields.placeholder`.
  package var placeholderColor: Color?
  /// The size of `placeholder` in view points.
  package var placeholderSize: CGFloat
  /// Where `placeholder` sits across the box.
  package var placeholderAlign: FormPlaceholderAlign

  /// The chrome of `item`, drawn at `viewScale` view points per page point.
  ///
  /// `boxHeight` is the height of `item.frame` in view points: the unturned
  /// box the contents are laid out in, before the widget's `rotation`. It is
  /// not the height of `item.bounds`, which on a widget turned 90 or 270
  /// degrees is the frame's width. The web caps the placeholder by the same
  /// unturned frame, which CSS then rotates.
  ///
  /// The placeholder is the field's own text size (`fontSize` in its look),
  /// 12 points for a field with none, times `viewScale`, and never more than
  /// 0.7 of `boxHeight`. As on the web, the cap applies after the scale and
  /// `boxHeight` is the box's height on screen, not on the page.
  package nonisolated static func of(
    _ item: FormFillItem, settings: FormFieldSettings, boxHeight: CGFloat, viewScale: CGFloat
  ) -> FormFieldChrome {
    let look = Look.of(item.lookJson)
    let tint = item.accent.flatMap { accent in
      css(accent.color).map { (fill: $0.opacity(accent.strength), edge: $0) }
    }
    let required = item.yours && item.required && item.empty ? settings.required.flatMap(css) : nil
    let border = item.yours && look.border == nil ? settings.border.flatMap(css) : nil
    let edge = required ?? tint?.edge ?? border
    let fontSize = look.fontSize.flatMap { $0 > 0 ? CGFloat($0) : nil } ?? 12
    return FormFieldChrome(
      fill: tint?.fill,
      edge: edge,
      edgeWidth: edge == nil ? 0 : 1,
      placeholder: item.placeholder,
      placeholderColor: css(settings.placeholder),
      placeholderSize: min(fontSize * viewScale, boxHeight * 0.7),
      placeholderAlign: item.placeholderAlign)
  }

  private nonisolated static func css(_ text: String) -> Color? {
    SearchHighlightOverlay.cssColor(text)?.color
  }

  /// The two members of the widget's look (`FormWidgetLook`) the chrome
  /// reads. A look that does not decode is no look: no border, no size.
  private struct Look: Decodable {
    var border: String?
    var fontSize: Double?

    nonisolated static func of(_ json: String) -> Look {
      (try? JSONDecoder().decode(Look.self, from: Data(json.utf8))) ?? Look()
    }
  }
}
