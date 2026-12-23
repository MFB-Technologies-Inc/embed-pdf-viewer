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
for match in try await search.findAll(SearchQuery(text: phrase)) {
  // One quad for each line the match covers.
  _ = try await annotations.create(
    UnderlineAnnotationDraft(
      quadPoints: match.segments.map(\.quad), color: "#1d4ed8", contents: .value(phrase)),
    on: match.page)
}

let marks = try await annotations.list(AnnotationFilter(subtype: "underline"))
print("\(marks.count) underlined")

try await viewer.destroy()
