// Underline every match of a search, and keep the words it marks.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().search(SearchConfig()))
try await viewer.start()
let document = try await viewer.open(data)
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

let phrase = "language"
let search = try await viewer.search(for: document)
var created = 0
for match in try await search.findAll(SearchQuery(text: phrase)) {
  // One quad for each line the match covers.
  _ = try await annotations.create(
    UnderlineAnnotationDraft(
      quadPoints: match.segments.map(\.quad), color: "#1d4ed8", contents: .value(match.snippet?.matched ?? phrase)),
    on: match.page)
  created += 1
}

print("\(created) underlined")

try await viewer.destroy()
