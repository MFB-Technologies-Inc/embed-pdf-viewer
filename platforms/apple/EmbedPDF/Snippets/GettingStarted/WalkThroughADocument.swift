// Open a PDF, draw a page, read its text, highlight a word, and save a copy, all without a view.

// snippet.hide
import EmbedPDF
import Foundation

let url = URL(fileURLWithPath: CommandLine.arguments[1])
let output = URL.temporaryDirectory.appending(path: "Highlighted.pdf")
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().render(RenderConfig()).search(SearchConfig())
    .interaction().selection().annotation())
try await viewer.start()
let document = try await viewer.open(try Data(contentsOf: url), name: url.lastPathComponent)

// Page 1 as a `CGImage`, 1,200 pixels wide.
if let first = try await viewer.page(at: 0, in: document) {
  let render = try await viewer.render(for: document)
  let picture = try await render.renderPage(first.page, options: RenderPageOptions(width: 1200))
  print("Drew \(picture.width) by \(picture.height) pixels")

  // Its text. An index past the last character stops at the end of the page.
  let text = try await viewer.selection(for: document).readText(
    in: SelectionTextRange(
      start: SelectionTextPosition(page: first.page, index: 0),
      end: SelectionTextPosition(page: first.page, index: .max)))
  print("Characters:", text.count)
}

// Find a word, and highlight the first match in the document itself.
let hits = try await viewer.search(for: document).findAll(SearchQuery(text: "page"))
if let hit = hits.first {
  let highlight = HighlightAnnotationDraft(quadPoints: hit.segments.map(\.quad), color: "#ffd500")
  let mark = try await viewer.annotations(for: document).create(highlight, on: hit.page)
  print("Created highlight", mark)
} else {
  print("No match to highlight")
}

// Save a copy with any edits. The file you opened isn't touched.
try await viewer.save(document).write(to: output, options: .withoutOverwriting)
print("Saved")
try await viewer.close(document)
try await viewer.destroy()
