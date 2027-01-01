// Search a document, select the first hit and read the selected text.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

// Selection needs the interaction plugin as well.
let viewer = try PDFViewer(
  ViewerConfigBuilder().search(SearchConfig()).interaction().selection())
try await viewer.start()
let document = try await viewer.open(data)

let search = try await viewer.search(for: document)
let result = try await search.search(SearchQuery(text: "total", matchCase: false))
if result.status == .complete {
  print("\(result.hitCount) hits")
} else {
  print(result.status)
}

let selection = try await viewer.selection(for: document)
if let hit = try await search.activeHit() {
  try await selection.select(hit)
  let selectedText = try await selection.readText()
  print("Characters:", selectedText.count)
}

try await viewer.destroy()
