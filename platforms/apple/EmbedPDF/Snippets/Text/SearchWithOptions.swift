// Search with a regular expression, follow the scan's progress, and catch a pattern that's wrong.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
let viewer = try PDFViewer(ViewerConfigBuilder().search(SearchConfig()))
try await viewer.start()
let document = try await viewer.open(data)
// snippet.show
// snippet.pattern
let search = try await viewer.search(for: document)

let events = search.events
let progress = Task {
  for await event in events {
    if case let .progressChanged(change) = event {
      print("\(Int(change.pagesSearched)) of \(Int(change.pageCount)) pages searched")
    }
  }
}

defer { progress.cancel() }

do {
  // A four-digit year, starting from the first page.
  let years = SearchQuery(text: #"\b(19|20)\d{2}\b"#, regex: true)
  let result = try await search.search(years, from: viewer.pages(of: document).first?.page)
  if result.status == .complete {
    print("\(result.hitCount) years on \(try await search.pagesWithHits().count) pages")
  } else {
    print(result.status)
  }
} catch where error.code == .invalidInput {
  print("Not a pattern search can run: \(error.detail)")
}
// snippet.end
// snippet.positions
let positions = try await search.findAll(SearchQuery(text: "total"), snippets: .never)
for hit in positions { print(hit.pageIndex, hit.start, hit.count) }
// snippet.end
// snippet.hide

try await viewer.destroy()
