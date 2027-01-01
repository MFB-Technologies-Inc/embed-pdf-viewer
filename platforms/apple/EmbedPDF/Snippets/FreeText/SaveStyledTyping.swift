// Set up a text view like the box on the page, and write what was styled in it when the typing ends.

import EmbedPDF
import Foundation

#if canImport(UIKit)
  import UIKit
  typealias EditorFont = UIFont
  typealias EditorColor = UIColor
#else
  import AppKit
  typealias EditorFont = NSFont
  typealias EditorColor = NSColor
#endif

extension AnnotationInfo.FreeText {
  /// The attributes for a `UITextView` or `NSTextView` over the box. `scale` is the width the box has
  /// on screen divided by its width in points.
  func editorAttributes(scale: CGFloat) -> [NSAttributedString.Key: Any] {
    let family =
      if fontFamily.hasPrefix("times") { "Times New Roman" } else if fontFamily.hasPrefix("courier") { "Courier New" }
      else { "Helvetica" }
    var traits: CTFontSymbolicTraits = []
    if fontFamily.contains("bold") { traits.insert(.traitBold) }
    if fontFamily.contains("oblique") || fontFamily.contains("italic") { traits.insert(.traitItalic) }
    let regular = CTFontCreateWithName(family as CFString, fontSize * scale, nil)
    let font = CTFontCreateCopyWithSymbolicTraits(regular, 0, nil, traits, [.traitBold, .traitItalic]) ?? regular
    let paragraph = NSMutableParagraphStyle()
    switch textAlign {
    case .left: paragraph.alignment = .left
    case .center: paragraph.alignment = .center
    case .right: paragraph.alignment = .right
    case .justify: paragraph.alignment = .justified
    @unknown default: paragraph.alignment = .natural
    }
    return [
      .font: font as EditorFont, .foregroundColor: EditorColor(cgColor: fontColor.cgColor) as Any,
      .paragraphStyle: paragraph,
    ]
  }
}

extension AnnotationRichText {
  /// One paragraph for each line, with the styles that differ from the box's own.
  init(_ text: NSAttributedString, in box: AnnotationInfo.FreeText) {
    let original = text.string as NSString
    let normalized = NSMutableAttributedString(attributedString: text)

    for index in (0..<original.length).reversed() {
      guard original.character(at: index) == 13 else { continue }
      let hasLF = index + 1 < original.length
        && original.character(at: index + 1) == 10
      let range = NSRange(location: index, length: hasLF ? 2 : 1)
      normalized.replaceCharacters(in: range, with: "\n")
    }

    let text = NSAttributedString(attributedString: normalized)

    let whole = text.string as NSString
    var paragraphs: [Paragraph] = []
    var start = 0
    for line in text.string.components(separatedBy: "\n") {
      let range = NSRange(location: start, length: (line as NSString).length)
      var runs: [Run] = []
      text.enumerateAttributes(in: range) { attributes, range, _ in
        runs.append(Run(text: whole.substring(with: range), style: Self.style(attributes, in: box)))
      }
      paragraphs.append(Paragraph(runs: runs))
      start = NSMaxRange(range) + 1
    }
    self.init(paragraphs: paragraphs)
  }

  private static func style(
    _ attributes: [NSAttributedString.Key: Any], in box: AnnotationInfo.FreeText
  ) -> [String: JSONValue]? {
    var style: [String: JSONValue] = [:]
    if let font = attributes[.font] as? EditorFont {
      let traits = CTFontGetSymbolicTraits(font as CTFont)
      let isItalic = box.fontFamily.contains("oblique") || box.fontFamily.contains("italic")
      if traits.contains(.traitBold) != box.fontFamily.contains("bold") {
        style["weight"] = .number(traits.contains(.traitBold) ? 700 : 400)
      }
      if traits.contains(.traitItalic) != isItalic { style["italic"] = .bool(!isItalic) }
    }
    if let line = attributes[.underlineStyle] as? Int, line != 0 {
      style["decoration"] = .array([.string("underline")])
    }
    if let color = (attributes[.foregroundColor] as? EditorColor)?.cgColor
      .converted(to: CGColorSpace(name: CGColorSpace.sRGB)!, intent: .defaultIntent, options: nil),
      let parts = color.components, parts.count >= 3
    {
      let bytes = parts.prefix(3).map { UInt8((min(max($0, 0), 1) * 255).rounded()) }
      let hex = AnnotationColor(red: bytes[0], green: bytes[1], blue: bytes[2])
      if hex != box.fontColor { style["color"] = .string(hex.hex) }
    }
    return style.isEmpty ? nil : style
  }
}

enum StyledEditError: Error {
  case boxChanged, unconfirmedWrite, saveInProgress
}

/// Read the box through the same document capability that will save it.
@MainActor
final class StyledBox {
  let box: AnnotationInfo
  private let annotations: AnnotationCapability
  private(set) var busy = false

  init(_ ref: AnnotationRef, in annotations: AnnotationCapability) async throws {
    guard let box = try await annotations.get(ref), box.freeText != nil else {
      throw StyledEditError.boxChanged
    }
    self.box = box
    self.annotations = annotations
  }

  /// Keep the attributed draft in the caller until you've checked the returned styles.
  func save(_ text: NSAttributedString) async throws -> AnnotationRichText {
    guard !busy else { throw StyledEditError.saveInProgress }
    busy = true
    defer { busy = false }
    guard let original = box.freeText else { throw StyledEditError.boxChanged }
    let draft = AnnotationRichText(text, in: original)
    let ref = box.annotationRef
    try Task.checkCancellation()
    if let editing = try await annotations.drafts.editingRef() {
      guard editing == ref else { throw StyledEditError.boxChanged }
      try await annotations.drafts.endTextEdit()
    }
    try Task.checkCancellation()
    guard try await annotations.status() == .ready, try await annotations.isPending(ref) == false,
      let current = try await annotations.get(ref), current.canUpdate, current.freeText == original,
      try JSONDecoder().decode(AnnotationCommonFields.self, from: Data(current.fieldsJSON.utf8)).lockedContents != true
    else { throw StyledEditError.boxChanged }

    try Task.checkCancellation()
    try await annotations.update(ref, FreeTextAnnotationPatch(richText: draft))
    try Task.checkCancellation()
    guard try await annotations.status() == .ready, try await annotations.isPending(ref) == false,
      let saved = try await annotations.get(ref)?.freeText?.richText,
      saved.plainText == draft.plainText
    else { throw StyledEditError.unconfirmedWrite }
    try Task.checkCancellation()
    return saved
  }
}
// snippet.hide

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()
for family in ["times-bold", "helvetica-oblique", "courier-bold-oblique", "helvetica"] {
  let ref = try await annotations.create(
    FreeTextAnnotationDraft(box: Rect(x: 72, y: 72, width: 200, height: 60), contents: "x", fontFamily: family),
    on: viewer.pages(of: document)[0].page)
  let target = try await StyledBox(ref, in: annotations)
  guard let freeText = target.box.freeText
  else { throw StyledEditError.boxChanged }
  let attributes = freeText.editorAttributes(scale: 2)
  let text = NSMutableAttributedString(string: "One wrong word\n\nLast", attributes: attributes)
  text.addAttribute(.foregroundColor, value: EditorColor.red, range: NSRange(location: 4, length: 5))
  text.addAttribute(.underlineStyle, value: 1, range: NSRange(location: 4, length: 5))
  let saved = try await target.save(text)
  print("Saved paragraphs:", saved.paragraphs.count)
}
try await viewer.destroy()
