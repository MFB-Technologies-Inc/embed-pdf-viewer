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

guard try await annotations.canRead() else {
  throw PDFError(.permissionDenied, detail: "Cannot read annotations.")
}
try await annotations.whenSynced()
guard try await annotations.status() == .ready else {
  throw PDFError(.notReady, detail: "Annotations unavailable.")
}
for info in try await annotations.list() {
  try Task.checkCancellation()
  guard info.subtype == .fileAttachment else { continue }
  guard let attachment = info.fileAttachment else {
    throw PDFError(.notReady, detail: "Unreadable attachment: \(info.annotationRef)")
  }
  guard let file = attachment.file else {
    print("Missing file:", info.annotationRef)
    continue
  }
  let bytes = try await annotations.drafts.readAttachment(info.annotationRef)
  print(file.name, bytes.count, "bytes")
}

try await viewer.destroy()
