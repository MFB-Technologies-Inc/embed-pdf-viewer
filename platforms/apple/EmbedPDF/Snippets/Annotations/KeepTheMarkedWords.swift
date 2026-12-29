// Mark a selection made in code as one annotation per page, and keep its words in the comment.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation().selection())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
// snippet.show
let selection = try await viewer.selection(for: document)
try await selection.ensureLoaded(page)
try await selection.selectPage(page)

// Read the words first: `createFromSelection(tool:)` would clear the selection.
let words = try await selection.readText()
for page in try await selection.selectedPages() {
  _ = try await annotations.create(
    HighlightAnnotationDraft(
      quadPoints: try await selection.segments(on: page).map(\.quad), contents: .value(words)),
    on: page, tool: .highlight)
}
// snippet.hide
print(try await annotations.list(AnnotationFilter(subtype: "highlight")).map { $0.contents?.prefix(20) ?? "" })
try await viewer.destroy()
