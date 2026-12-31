// Add a text box and a callout, then turn the callout back into a box.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

_ = try await annotations.create(
  FreeTextAnnotationDraft(
    box: Rect(x: 72, y: 212, width: 200, height: 60), contents: "Approved",
    fontFamily: "helvetica-bold", fontSize: 18,
    fontColor: "#000000",  // the text
    textAlign: .center,
    color: "#006400",  // the border
    interiorColor: "#e6ffe6"),  // the fill
  on: page)

let callout = try await annotations.create(
  FreeTextAnnotationDraft(
    box: Rect(x: 300, y: 132, width: 180, height: 60), contents: "This total is wrong",
    calloutLine: .value(
      .kneed(
        from: Point(x: 200, y: 272),  // what it points at
        knee: Point(x: 250, y: 162),
        to: Point(x: 300, y: 162))),  // where the line meets the box
    lineEnding: .value(.openArrow)),
  on: page)
guard let original = try await annotations.get(callout)?.freeText else {
  throw PDFError(.notReady, detail: "Callout unavailable.")
}
print(original.intent.rawValue)

// A plain box again. The intent and the line go together.
try await annotations.update(
  callout,
  FreeTextAnnotationPatch(intent: .value(.freeText), calloutLine: .null, lineEnding: .null))
guard let box = try await annotations.get(callout)?.freeText,
  box.intent == .freeText, box.calloutLine == nil
else { throw PDFError(.notReady, detail: "Conversion unconfirmed.") }
print("box")

try await viewer.destroy()
