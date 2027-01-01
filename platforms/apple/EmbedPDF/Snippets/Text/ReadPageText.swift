// Read a document's text page by page without touching the selection, and highlight a match for good.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(
  ViewerConfigBuilder().search(SearchConfig()).interaction().selection().history().annotation())
try await viewer.start()
let document = try await viewer.open(data)
// snippet.show
// snippet.extract
let selection = try await viewer.selection(for: document)
let pages = try await viewer.pages(of: document)

var text: [String] = []
for info in pages {
  // An index past the page's last character stops at the end of the page.
  let wholePage = SelectionTextRange(
    start: SelectionTextPosition(page: info.page, index: 0),
    end: SelectionTextPosition(page: info.page, index: .max))
  text.append(try await selection.readText(in: wholePage))
  print("Read \(text.count) of \(pages.count) pages")
}
// snippet.end

// snippet.highlight
let search = try await viewer.search(for: document)
let annotations = try await viewer.annotations(for: document)
for hit in try await search.findAll(SearchQuery(text: "page")) {
  // One quad per line of the match.
  let highlight = HighlightAnnotationDraft(quadPoints: hit.segments.map(\.quad), color: "#ffd500")
  _ = try await annotations.create(highlight, on: hit.page)
}
// snippet.end

// snippet.hit
func text(of hit: SearchHit) async throws -> String {
  try await selection.readText(
    in: SelectionTextRange(
      start: SelectionTextPosition(page: hit.page, index: Int64(hit.start)),
      end: SelectionTextPosition(page: hit.page, index: Int64(hit.start + hit.count))))
}
// snippet.end
// snippet.hide

for hit in try await search.findAll(SearchQuery(text: "page")).prefix(1) { print("Characters:", try await text(of: hit).count) }
print("Annotations: \(try await annotations.list().count)")
try await viewer.destroy()
