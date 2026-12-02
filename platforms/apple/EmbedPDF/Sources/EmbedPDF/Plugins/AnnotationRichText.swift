import Foundation

/// Styled text: a free text's text, or another annotation's comment (`/RC`).
/// It is the engine's rich-text document
/// (`crates/epdf-engine/src/features/annotation/rich_text.rs`), the same
/// type on reads, drafts and patches, so what a read hands out can be
/// written back as it is.
///
/// The engine fixes only the outline: paragraphs of runs of text. The body
/// style, each run's style and each paragraph's properties are open maps it
/// passes through, held here as `JSONValue` with every key kept.
///
/// `contents` is always the rich text's plain text: `plainText`, with a
/// `\r\n` or `\r` inside a run's text spelled `\n`.
///
/// - A draft or patch that gives `richText` gets `contents` from it. Giving
///   both is allowed only when they agree, line breaks however spelled;
///   otherwise the call throws `invalid-input`.
/// - A free text always has rich text. One created or patched with only
///   `contents` reads back one unstyled run per line, in the body style.
/// - Any other annotation has rich text only when its comment is styled, and
///   reads `nil` for a plain comment. On a patch, `.null` makes a styled
///   comment plain and keeps `contents`; new `contents` on a styled comment
///   becomes one unstyled run per line over the same body; `contents: .null`
///   removes both.
public struct AnnotationRichText: Codable, Sendable, Hashable {
  /// The body style every run starts from: `family`, `weight`, `italic`,
  /// `size`, `color`, `decoration`, `script`, `letterSpacing`,
  /// `horizontalScale`, `align`, `dir`, and whatever else the engine
  /// reports. A read always has one.
  ///
  /// Left `nil` on a write, the annotation keeps its body. One that is given
  /// replaces the body whole: a key it leaves out takes the engine's
  /// default, not the current value. On a free text, the draft's or patch's
  /// own `fontFamily`, `fontSize`, `fontColor` and `textAlign` are then
  /// applied over it.
  public var body: [String: JSONValue]?
  /// The text, top to bottom. Each paragraph is one line of ``plainText``,
  /// so an empty array is empty text.
  public var paragraphs: [Paragraph]

  /// Rich text from its parts, to write in a draft or patch.
  ///
  /// - Parameters:
  ///   - body: The body style to write whole, or `nil` to keep the
  ///     annotation's current body. See ``body`` for what a partial body
  ///     does.
  ///   - paragraphs: The text, one paragraph per line.
  public init(body: [String: JSONValue]? = nil, paragraphs: [Paragraph]) {
    self.body = body
    self.paragraphs = paragraphs
  }

  /// Unstyled text: one paragraph per line of `text`, one run each. A line
  /// ends at `\r\n`, `\r` or `\n`.
  public init(plain text: String) {
    let lines = text.replacingOccurrences(of: "\r\n", with: "\n")
      .replacingOccurrences(of: "\r", with: "\n")
      .split(separator: "\n", omittingEmptySubsequences: false)
    self.init(paragraphs: lines.map { Paragraph(runs: [Run(text: String($0))]) })
  }

  /// The text without its styles: each paragraph's runs joined, one
  /// paragraph per line. The engine writes the same to `contents`, after
  /// spelling a `\r\n` or `\r` inside a run's text as `\n`.
  public var plainText: String {
    paragraphs.map { $0.runs.map(\.text).joined() }.joined(separator: "\n")
  }

  /// One paragraph: its runs, and the paragraph properties it overrides.
  public struct Paragraph: Codable, Sendable, Hashable {
    /// The paragraph's text in order, one ``Run`` per change of style.
    /// Their texts join with nothing between them.
    public var runs: [Run]
    /// Every member of the paragraph's JSON object but `runs`.
    public var properties: [String: JSONValue]

    /// A paragraph of `runs`, overriding the body's paragraph properties
    /// (`align`, `lineHeight`, and so on) with `properties`. A property
    /// named `runs` is never written.
    public init(runs: [Run], properties: [String: JSONValue] = [:]) {
      self.runs = runs
      self.properties = properties
    }

    private struct Key: CodingKey {
      static let runs = Key(stringValue: "runs")

      let stringValue: String
      var intValue: Int? { nil }

      init(stringValue: String) { self.stringValue = stringValue }
      init?(intValue: Int) { nil }
    }

    /// Reads `runs`, which must be present, and keeps every other member of
    /// the object in ``properties``.
    public init(from decoder: any Decoder) throws {
      let container = try decoder.container(keyedBy: Key.self)
      runs = try container.decode([Run].self, forKey: .runs)
      properties = [:]
      // Performance: `allKeys` builds a key array for every paragraph, most
      // of which hold only `runs`, and `AnnotationInfo` decodes the whole
      // rich text for every annotation it reads, whether or not the caller
      // reads `richText`. It bites on a list of many annotations with long
      // styled text. Keeping the rich text's JSON and decoding it on first
      // read defers the cost to the annotations that are shown.
      for key in container.allKeys where key.stringValue != Key.runs.stringValue {
        properties[key.stringValue] = try container.decode(JSONValue.self, forKey: key)
      }
    }

    /// Writes `properties` beside `runs`. A property named `runs` is left
    /// out: the runs are `runs`.
    public func encode(to encoder: any Encoder) throws {
      var container = encoder.container(keyedBy: Key.self)
      for (name, value) in properties where name != Key.runs.stringValue {
        try container.encode(value, forKey: Key(stringValue: name))
      }
      try container.encode(runs, forKey: .runs)
    }
  }

  /// A stretch of text in one style.
  public struct Run: Codable, Sendable, Hashable {
    /// May hold `\n`: a line break inside the paragraph.
    public var text: String
    /// What the run overrides of the body style, or `nil` for nothing.
    public var style: [String: JSONValue]?

    /// A run of `text`, overriding the body style with `style`: for
    /// example `["weight": .number(700)]` for bold. `nil` takes the body style
    /// unchanged.
    public init(text: String, style: [String: JSONValue]? = nil) {
      self.text = text
      self.style = style
    }
  }
}
