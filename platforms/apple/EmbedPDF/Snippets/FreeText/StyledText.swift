// Write a text box with one bold red word, then read its runs back.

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

let text = AnnotationRichText(paragraphs: [
  .init(runs: [
    .init(text: "Total is "),
    .init(text: "wrong", style: ["weight": .number(700), "color": .string("#cc0000")]),
    .init(text: ", see page 4."),
  ])
])
let box = try await annotations.create(
  FreeTextAnnotationDraft(
    box: Rect(x: 72, y: 132, width: 300, height: 60), fontSize: 14, richText: text),
  on: page)

guard let info = try await annotations.get(box), let richText = info.freeText?.richText else {
  throw PDFError(.notReady, detail: "Styled text unavailable.")
}
print("Paragraphs:", richText.paragraphs.count)
for paragraph in richText.paragraphs {
  for run in paragraph.runs {
    // Only what the run changes from the body style.
    print(run.style?.keys.sorted() ?? [])
  }
}

try await viewer.destroy()
