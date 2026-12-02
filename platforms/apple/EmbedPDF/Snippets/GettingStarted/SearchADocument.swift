// Start a viewer with the search plugin, open a PDF and list the pages that mention a word.

// snippet.hide
import EmbedPDF
import Foundation

let url = URL(fileURLWithPath: "Sample.pdf")
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().search(SearchConfig()))
try await viewer.start()

let document = try await viewer.open(try Data(contentsOf: url), name: "Sample.pdf")
print("\(document.pageCount) pages")

// Each plugin you turned on is reached through a capability for one document.
let search = try await viewer.search(for: document)
for hit in try await search.findAll(SearchQuery(text: "invoice")) {
  print("page \(hit.pageIndex + 1): \(hit.snippet?.matched ?? "")")
}

try await viewer.destroy()
