// Suggest an insertion and a replacement at places you name, without a text selection.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
let oldText = Quad(
  upperLeft: Point(x: 72, y: 72), upperRight: Point(x: 150, y: 72),
  lowerLeft: Point(x: 72, y: 86), lowerRight: Point(x: 150, y: 86))
// snippet.show
// An insertion: a caret a few points wide, between two letters at the bottom of the line.
_ = try await annotations.create(
  CaretAnnotationDraft(box: Rect(x: 208, y: 82, width: 8, height: 8), contents: "not "), on: page)

// A replacement: a caret with the new text at the end of the old text, and the old text struck out.
// For this left-to-right line, put the caret at `lowerRight`. Use `lowerLeft` for a right-to-left line.
let end = oldText.lowerRight
let caret = try await annotations.create(
  CaretAnnotationDraft(
    box: Rect(x: end.x - 4, y: end.y - 8, width: 8, height: 8), intent: .value(.replace),
    contents: "invoice"),
  on: page)
var partOfCaret = AnnotationCommonFields()
partOfCaret.reply = .value(AnnotationReply(to: caret, type: .group))
_ = try await annotations.create(
  StrikeoutAnnotationDraft(
    quadPoints: [oldText], intent: .value(.strikeoutTextEdit), common: partOfCaret),
  on: page)
// snippet.hide
guard try await annotations.canRead() else {
  throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
}
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations unavailable.")
}
let subtypes = try await annotations.list().map(\.subtype)
print("Annotations:", subtypes.count)
try await viewer.destroy()
