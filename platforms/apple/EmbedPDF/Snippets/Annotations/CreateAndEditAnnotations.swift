// Draw a square on the first page, recolor it and list every annotation.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page

let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

// Draft rects are in page points, origin at the top left of the unrotated page.
let square = try await annotations.create(
  SquareAnnotationDraft(box: Rect(x: 72, y: 72, width: 144, height: 72), color: "#1f6feb"),
  on: page)

// A patch changes only the members you set.
try await annotations.update(square, SquareAnnotationPatch(color: "#e5484d", strokeWidth: 2))

guard try await annotations.canRead() else {
  throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
}
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations unavailable.")
}
let subtypes = try await annotations.list().map(\.subtype)
print("Annotations:", subtypes.count)

try await viewer.destroy()
