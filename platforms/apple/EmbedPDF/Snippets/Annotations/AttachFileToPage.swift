// Attach a file to a spot on the page, then read every attached file back.

// snippet.hide
import EmbedPDF
import Foundation

let data = try Data(contentsOf: URL(fileURLWithPath: CommandLine.arguments.dropFirst().first ?? "Sample.pdf"))
// snippet.show

let viewer = try PDFViewer(ViewerConfigBuilder().interaction().annotation())
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let annotations = try await viewer.annotations(for: document)
try await annotations.refresh()

let file = AnnotationAttachmentFile(
  bytes: Data("item,total\nPaper,12\n".utf8), name: "totals.csv", mimeType: "text/csv")
let attached = try await annotations.drafts.createAttachment(
  file, at: Point(x: 72, y: 72), on: page)
try await annotations.update(attached, FileAttachmentAnnotationPatch(icon: .graph))

for info in try await annotations.list() {
  // Another app can save an attachment without its file, and reading that one throws.
  guard let file = info.fileAttachment?.file,
    let bytes = try? await annotations.drafts.readAttachment(info.annotationRef)
  else { continue }
  print(file.name, bytes.count, "bytes")
}

try await viewer.destroy()
