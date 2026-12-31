// Mark one page selected in code, and keep its words in the comment.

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
guard try await selection.canSelect(), try await selection.canCopy(), try await selection.isLoaded(page)
else { throw PDFError(.notReady, detail: "Page text is unavailable.") }
try await selection.selectPage(page)
let quads = try await selection.segments(on: page).map(\.quad)
guard try await selection.selectedPages() == [page], !quads.isEmpty else {
  throw PDFError(.notReady, detail: "Select text on this page only.")
}

// Read the words first: `createFromSelection(tool:)` would clear the selection.
let words = try await selection.readText()
try Task.checkCancellation()
_ = try await annotations.create(
  HighlightAnnotationDraft(quadPoints: quads, contents: .value(words)), on: page, tool: .highlight)
// snippet.hide
guard try await annotations.canRead() else {
  throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
}
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations unavailable.")
}
print(try await annotations.list(AnnotationFilter(subtype: "highlight")).map { $0.contents?.prefix(20) ?? "" })
try await viewer.destroy()
