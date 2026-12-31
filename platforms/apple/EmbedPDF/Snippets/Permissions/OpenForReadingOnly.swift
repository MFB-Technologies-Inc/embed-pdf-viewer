// Open documents that can be read, searched and copied from, and not changed.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show
let reading: [DocumentPermission] = [
  .open, .render, .textSelect, .textSearch, .textCopy, .annotateRead, .formsRead,
]
let viewer = try PDFViewer(
  ViewerConfigBuilder().scope(reading.map(\.rawValue)).interaction().selection()
    .search(SearchConfig()).annotation())
try await viewer.start()
let document = try await viewer.open(data)

print("can download: \(try await viewer.canDownload(document))")
print("can annotate: \(try await viewer.annotations(for: document).canCreate())")
enum ScopeCheck: Error { case unexpectedDownload }
do {
  _ = try await viewer.save(document)
  throw ScopeCheck.unexpectedDownload
} catch PDFError.Code.permissionDenied {
  print("the engine refused the save")
}
try await viewer.destroy()
