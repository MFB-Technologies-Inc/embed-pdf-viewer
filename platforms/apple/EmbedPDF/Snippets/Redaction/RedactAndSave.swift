// Mark a name and an area, check the marks, apply them and make a copy of the pages.

import EmbedPDF
import Foundation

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
  guard let detail = mark.redaction else { return [] }
  let lines = detail.quadPoints.map { quad in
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

/// Makes a searchable copy for review. Earlier deletions stand if a later step fails.
@MainActor
func makeReviewCopy(
  of document: DocumentInfo, in viewer: PDFViewer,
  approve: @MainActor ([RedactionMark], Set<AnnotationInfo>) async throws -> Bool
) async throws -> Data {
  try Task.checkCancellation()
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
  try await refresh(annotations)
  let reviewed = try await redaction.pending()
  let marks = reviewed.map(\.annotationRef)
  let refs = Set(marks)
  func records() async throws -> Set<AnnotationInfo> {
    Set(try await annotations.list().filter { refs.contains($0.annotationRef) })
  }
  let chosen = try await records()
  guard !marks.isEmpty, Set(chosen.map(\.annotationRef)) == refs,
    chosen.allSatisfy({ !regions(of: $0).isEmpty })
  else { throw RedactionProblem.emptyMark }

  func checkReview() async throws {
    try await refresh(annotations)
    guard try await redaction.pending() == reviewed, try await records() == chosen else {
      throw RedactionProblem.marksChanged
    }
    try Task.checkCancellation()
  }

  try Task.checkCancellation()
  guard try await approve(reviewed, chosen) else { throw CancellationError() }
  try await checkReview()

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
  try await checkReview()
  let result = try await redaction.apply(marks)
  guard case let .annotations(applied) = result.scope, Set(applied) == refs,
    result.results.allSatisfy({ $0.status == .applied }),
    Set(result.results.map(\.page)) == Set(reviewed.map(\.page))
  else { throw RedactionProblem.marksChanged }
  try Task.checkCancellation()
  try await refresh(annotations)
  guard try await redaction.pending().isEmpty else { throw RedactionProblem.marksChanged }
  try Task.checkCancellation()

  // Page resources can still hold hidden content.
  let extracted = try await pageEdit.extract(viewer.pages(of: document).map(\.page))
  // Of the metadata only the title comes along, and it often repeats a name.
  try Task.checkCancellation()
  let copy = try await viewer.open(extracted, activate: false, sync: .off)
  let reviewCopy: Data
  do {
    let metadata = try await viewer.metadata(for: copy).update(MetadataPatch(clear: [.title]))
    guard metadata.title == nil else { throw RedactionProblem.checkCopy }
    try Task.checkCancellation()
    reviewCopy = try await viewer.save(copy, mode: .rewrite)
  } catch {
    try? await viewer.close(copy)
    throw error
  }
  try await viewer.close(copy)
  try Task.checkCancellation()
  return reviewCopy
}

@MainActor
func markAndReview(
  data: Data, name: String,
  approve: @MainActor (PDFViewer, DocumentInfo, [RedactionMark], Set<AnnotationInfo>) async throws -> Bool
) async throws -> Data {
  let viewer = try PDFViewer(
    ViewerConfigBuilder().interaction().annotation().selection().search(SearchConfig())
      .form(FormConfig()).pageEdit().metadata()
      .redaction(RedactionConfig(fill: "#000000", overlayText: RedactionOverlayText(color: "#ffffff"))))
  let copy: Data
  do {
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
    try Task.checkCancellation()
    _ = try await redaction.updateLabel(area.annotationRef, RedactionLabelPatch(overlayText: "REDACTED"))
    print("Marks:", try await redaction.pendingCount(), "of which found by search:", found.count)

    let expected = Set(found.map(\.annotationRef) + [area.annotationRef])
    copy = try await makeReviewCopy(of: document, in: viewer) { marks, records in
      guard Set(marks.map(\.annotationRef)).isSuperset(of: expected) else {
        throw RedactionProblem.marksChanged
      }
      return try await approve(viewer, document, marks, records)
    }
  } catch {
    try? await viewer.destroy()
    throw error
  }
  try await viewer.destroy()
  try Task.checkCancellation()
  return copy
}
