// Mark a name and an area, check the marks, and make a copy without the content.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
enum RedactionProblem: Error { case notAllowed, marksChanged }

/// Applies `marks`, which can't be undone, and returns a new PDF without what was under them.
/// The viewer needs the redaction, page edit and metadata plugins.
func redact(_ marks: [AnnotationRef], in document: DocumentInfo, of viewer: PDFViewer) async throws -> Data {
  // Everything that could stop this comes before the step that can't be undone.
  let redaction = try await viewer.redaction(for: document)
  let annotations = try await viewer.annotations(for: document)
  let pageEdit = try await viewer.pageEdit(for: document)
  // `apply` doesn't check the permissions itself.
  guard try await redaction.canApply(), try await pageEdit.canExtract(),
    try await viewer.metadata(for: document).canUpdate()
  else { throw RedactionProblem.notAllowed }
  // `apply` skips a mark that's gone without saying so.
  func checkMarks() async throws {
    let pending = Set(try await redaction.pending().map(\.annotationRef))
    guard pending.isSuperset(of: marks) else { throw RedactionProblem.marksChanged }
  }
  try await checkMarks()

  // Applying leaves the text of a comment with a reply in the file, so delete what the marks touch.
  // The estimate counts only annotations that are loaded. Deleting one takes its replies too.
  try await annotations.refresh()
  while let ref = try await redaction.estimateCollateral(marks).refs.first {
    try await annotations.delete(ref)
  }
  // So does a reply to a mark, or a verdict on one, with the mark's own comment.
  while let reply = try await annotations.list().first(where: { annotation in
    annotation.inReplyTo.map(marks.contains) == true && !marks.contains(annotation.annotationRef)
  }) {
    try await annotations.delete(reply.annotationRef)
  }
  // A mark grouped with one of those went with it.
  try await checkMarks()
  _ = try await redaction.apply(marks)

  // Copying the pages out leaves behind what the rest of the file still held.
  let extracted = try await pageEdit.extract(viewer.pages(of: document).map(\.page))
  // Only the title comes along, and it often repeats a name.
  let copy = try await viewer.open(extracted, activate: false, sync: .off)
  do {
    _ = try await viewer.metadata(for: copy).update(MetadataPatch(clear: [.title]))
    let clean = try await viewer.save(copy, mode: .rewrite)
    try await viewer.close(copy)
    return clean
  } catch {
    try? await viewer.close(copy)
    throw error
  }
}
// snippet.hide
let data = try Data(contentsOf: URL(fileURLWithPath: "Tests/EmbedPDFTests/Fixtures/report.pdf"))
let name = "Andreas"
// snippet.show

let viewer = try PDFViewer(
  ViewerConfigBuilder().interaction().annotation().selection().search(SearchConfig()).pageEdit().metadata()
    .redaction(RedactionConfig(fill: "#000000", overlayText: RedactionOverlayText(color: "#ffffff"))))
try await viewer.start()
let document = try await viewer.open(data)
let page = try await viewer.pages(of: document)[0].page
let redaction = try await viewer.redaction(for: document)

let found = try await redaction.markMatches(SearchQuery(text: name, wholeWord: true))
let area = try await redaction.markArea(Rect(x: 72, y: 600, width: 200, height: 40), on: page)
try await redaction.updateLabel(area.annotationRef, RedactionLabelPatch(overlayText: "REDACTED"))
print("Marks:", try await redaction.pendingCount(), "of which found by search:", found.count)

// Ask the user before this. It's for good.
let marks = try await redaction.pending().map(\.annotationRef)
let clean = try await redact(marks, in: document, of: viewer)
print("Clean copy:", clean.count, "bytes")

try await viewer.destroy()
