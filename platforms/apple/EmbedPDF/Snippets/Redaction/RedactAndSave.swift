// Mark a name and an area, check the marks, apply them and make a copy of the pages.

// snippet.hide
import EmbedPDF
import Foundation

// snippet.show
enum RedactionProblem: Error {
  case notAllowed, reviewForm, noMatches, marksChanged, emptyMark, checkCopy
}

private func refresh(_ annotations: AnnotationCapability) async throws {
  try await annotations.refresh()
  guard try await annotations.status() == .ready else { throw RedactionProblem.notAllowed }
}

/// Another app can store a box with its corners the wrong way round.
private func box(_ rect: Rect) -> CGRect {
  CGRect(x: rect.x, y: rect.y, width: rect.width, height: rect.height).standardized
}

/// What a mark covers, as `apply` sees it: the lines of a mark over text, or the mark's box when there are
/// none or one of them is empty. A mark whose box is empty too covers nothing. For a slanted line this is
/// the upright box around it, as in the estimate, which is more than `apply` clears.
private func regions(of mark: AnnotationInfo) -> [CGRect] {
  let lines = (mark.redaction?.quadPoints ?? []).map { quad in
    let corners = [quad.upperLeft, quad.upperRight, quad.lowerLeft, quad.lowerRight]
    let (xs, ys) = (corners.map(\.x).sorted(), corners.map(\.y).sorted())
    return CGRect(x: xs[0], y: ys[0], width: xs[3] - xs[0], height: ys[3] - ys[0])
  }
  if !lines.isEmpty, !lines.contains(where: \.isEmpty) { return lines }
  return [box(mark.rect)].filter { !$0.isEmpty }
}

/// The annotations under `marks`, to count for the user and to delete before applying.
func annotationsUnder(
  _ marks: [AnnotationRef], in document: DocumentInfo, of viewer: PDFViewer
) async throws -> [AnnotationRef] {
  let redaction = try await viewer.redaction(for: document)
  let annotations = try await viewer.annotations(for: document)
  try await refresh(annotations)
  let estimated = try await redaction.estimateCollateral(marks).refs
  // The estimate misses some boxes that another app saved, so compare them here too.
  let all = try await annotations.list()
  let chosen = all.filter { marks.contains($0.annotationRef) }
  let missed = all.filter { annotation in
    guard annotation.subtype != .redact, !estimated.contains(annotation.annotationRef) else { return false }
    let other = box(annotation.rect)
    return chosen.filter { $0.page == annotation.page }.flatMap(regions).contains { region in
      // An empty box counts on every edge, where `CGRect.intersects` leaves out two.
      other.isEmpty
        ? region.minX <= other.maxX && other.minX <= region.maxX
          && region.minY <= other.maxY && other.minY <= region.maxY
        : region.intersects(other)
    }
  }
  return estimated + missed.map(\.annotationRef)
}

/// Applies all reviewed marks and returns a new PDF of the pages. In some files it still holds
/// redacted words or pictures that the pages don't show: share `picturesOnly` when a leak would do harm.
/// The viewer needs the redaction, form, page edit and metadata plugins.
func redact(_ marks: [AnnotationRef], in document: DocumentInfo, of viewer: PDFViewer) async throws -> Data {
  // Work on a private copy. Earlier deletions stand even if a later step fails.
  guard !marks.isEmpty else { throw RedactionProblem.emptyMark }
  let redaction = try await viewer.redaction(for: document)
  let annotations = try await viewer.annotations(for: document)
  let pageEdit = try await viewer.pageEdit(for: document)
  let form = try await viewer.form(for: document)
  try await form.refresh()
  guard try await form.status() == .ready, let snapshot = try await form.snapshot(),
    snapshot.formKind != .xfa
  else { throw RedactionProblem.reviewForm }
  guard try await redaction.canApply(), try await pageEdit.canExtract(),
    try await viewer.metadata(for: document).canUpdate()
  else { throw RedactionProblem.notAllowed }
  // This copy requires review of every pending mark.
  try await refresh(annotations)
  let reviewed = try await redaction.pending()
  guard Set(reviewed.map(\.annotationRef)) == Set(marks) else { throw RedactionProblem.marksChanged }
  guard try await annotations.list().allSatisfy({ !marks.contains($0.annotationRef) || !regions(of: $0).isEmpty })
  else { throw RedactionProblem.emptyMark }

  // Applying leaves the text of a comment with a reply in the file, so delete what the marks touch.
  // Deleting one takes its replies too.
  while let ref = try await annotationsUnder(marks, in: document, of: viewer).first {
    try Task.checkCancellation()
    try await annotations.delete(ref)
  }
  // So does a reply to a mark, or a verdict on one, with the mark's own comment.
  while let reply = try await annotations.list().first(where: { annotation in
    annotation.inReplyTo.map(marks.contains) == true && !marks.contains(annotation.annotationRef)
  }) {
    try Task.checkCancellation()
    try await annotations.delete(reply.annotationRef)
  }
  // A mark grouped with one of those went with it.
  guard try await redaction.pending() == reviewed else { throw RedactionProblem.marksChanged }
  try Task.checkCancellation()
  let result = try await redaction.apply(marks)
  guard case let .annotations(applied) = result.scope, Set(applied) == Set(marks),
    !result.results.isEmpty, result.results.allSatisfy({ $0.status == .applied })
  else { throw RedactionProblem.marksChanged }
  try Task.checkCancellation()
  try await refresh(annotations)
  guard try await redaction.pending().isEmpty else { throw RedactionProblem.marksChanged }

  // Copying the pages out leaves behind what the rest of the file still held.
  let extracted = try await pageEdit.extract(viewer.pages(of: document).map(\.page))
  // Of the metadata only the title comes along, and it often repeats a name.
  let copy = try await viewer.open(extracted, activate: false, sync: .off)
  do {
    let metadata = try await viewer.metadata(for: copy).update(MetadataPatch(clear: [.title]))
    guard metadata.title == nil else { throw RedactionProblem.checkCopy }
    let shared = try await viewer.save(copy, mode: .rewrite)
    try Task.checkCancellation()
    try await viewer.close(copy)
    return shared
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
  ViewerConfigBuilder().interaction().annotation().selection().search(SearchConfig())
    .form(FormConfig()).pageEdit().metadata()
    .redaction(RedactionConfig(fill: "#000000", overlayText: RedactionOverlayText(color: "#ffffff"))))
try await viewer.start()
let document = try await viewer.open(data, sync: .off)
guard let page = try await viewer.pages(of: document).first?.page else {
  throw CocoaError(.fileReadCorruptFile)
}
let redaction = try await viewer.redaction(for: document)

let found = try await redaction.markMatches(SearchQuery(text: name, wholeWord: true))
try Task.checkCancellation()
guard !found.isEmpty else { throw RedactionProblem.noMatches }
let area = try await redaction.markArea(Rect(x: 72, y: 600, width: 200, height: 40), on: page)
try await redaction.updateLabel(area.annotationRef, RedactionLabelPatch(overlayText: "REDACTED"))
print("Marks:", try await redaction.pendingCount(), "of which found by search:", found.count)

try await refresh(viewer.annotations(for: document))
let pending = try await redaction.pending()
let marks = pending.map(\.annotationRef)
guard Set(marks).isSuperset(of: found.map(\.annotationRef) + [area.annotationRef]) else {
  throw RedactionProblem.marksChanged
}
// Review all marks, including any already in the file, before calling redact.
let shared = try await redact(marks, in: document, of: viewer)
print("Copy:", shared.count, "bytes")

try await viewer.destroy()
