// Read part of a page by its character indices, and select from one page into the next.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().interaction().selection())
try await viewer.start()
let document = try await viewer.open(data)
let selection = try await viewer.selection(for: document)
let pages = try await viewer.pages(of: document)
// snippet.show
// snippet.part
guard let first = pages.first?.page else {
  throw PDFError(.notReady, detail: "No page available.")
}
// Characters 0 to 99: the one at index 100 isn't included.
let opening = SelectionTextRange(
  start: SelectionTextPosition(page: first, index: 0),
  end: SelectionTextPosition(page: first, index: 100))
let openingText = try await selection.readText(in: opening)
print("Characters:", openingText.count)
// snippet.end

// snippet.select
if pages.count > 1 {
  // From character 250 of the first page up to character 40 of the second.
  let range = SelectionTextRange(
    start: SelectionTextPosition(page: pages[0].page, index: 250),
    end: SelectionTextPosition(page: pages[1].page, index: 40))
  try await selection.select(.range(range: range))
  let selectedText = try await selection.readText()
  print("Characters:", selectedText.count)
}
// snippet.end
// snippet.hide

try await viewer.destroy()
