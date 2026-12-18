import Foundation

/// How an ink tool joins strokes and whether it straightens them. Read it
/// with ``AnnotationToolsCapability/inkBehavior(for:)`` and change it with
/// ``AnnotationToolsCapability/setInkBehavior(_:for:)``.
///
/// Out of the box `ToolID.ink` joins strokes drawn within 800 ms into one
/// annotation and doesn't straighten, and `ToolID.inkHighlight` does the same
/// and straightens a nearly straight stroke.
public struct InkToolBehavior: Sendable, Hashable {
  /// How long a finished stroke waits for the next one to join it. While it
  /// waits the drawing isn't committed. `.zero` makes each stroke its own
  /// annotation, committed when the stroke ends.
  public var joinWindow: Duration

  /// Whether a nearly straight stroke becomes a straight line. When it does,
  /// the stroke's deviation from a line must stay under 15% of its length, and
  /// a line within 15 degrees of horizontal or vertical snaps to it.
  public var straightens: Bool

  public init(joinWindow: Duration, straightens: Bool) {
    self.joinWindow = joinWindow
    self.straightens = straightens
  }

  /// The engine's default options when straightening is turned on.
  static var defaultStraighten: [String: Any] { ["deviationThreshold": 0.15, "axisSnapDegrees": 15] }

  init?(inkJSON: String) {
    guard let object = try? JSONSerialization.jsonObject(with: Data(inkJSON.utf8)) as? [String: Any]
    else { return nil }
    let ms = (object["groupStrokesMs"] as? NSNumber)?.doubleValue ?? 0
    joinWindow = .milliseconds(ms)
    straightens = object["straighten"] is [String: Any]
  }

  /// The tool entry that sets this behavior: `straighten: null` turns
  /// straightening off. When the tool already straightens with options of its
  /// own, turning it on leaves them alone.
  func registrationJSON(for toolID: ToolID, keepingStraightening alreadyOn: Bool) throws(PDFError) -> String {
    let parts = joinWindow.components
    let ms = Double(parts.seconds) * 1000 + Double(parts.attoseconds) / 1e15
    guard ms >= 0, ms.isFinite else {
      throw PDFError(
        name: "RangeError", code: .invalidInput,
        detail: "the join window of \(toolID.rawValue) must be zero or more: \(joinWindow)")
    }
    var ink: [String: Any] = ["groupStrokesMs": ms]
    if !straightens {
      ink["straighten"] = NSNull()
    } else if !alreadyOn {
      ink["straighten"] = Self.defaultStraighten
    }
    let entry: [String: Any] = ["id": toolID.rawValue, "ink": ink]
    do {
      let data = try JSONSerialization.data(withJSONObject: entry, options: [.sortedKeys])
      return String(decoding: data, as: UTF8.self)
    } catch {
      throw PDFError(name: "EncodingError", code: .invalidInput, detail: "\(error)")
    }
  }
}
