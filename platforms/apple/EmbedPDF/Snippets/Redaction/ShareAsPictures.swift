// Make a copy for review with a picture of each page.

import EmbedPDF
import CoreGraphics
import Foundation

enum PictureProblem: Error { case notAllowed, reviewMarks }

private func refreshForPictures(_ annotations: AnnotationCapability) async throws {
  try await annotations.refresh()
  guard try await annotations.status() == .ready else { throw PictureProblem.notAllowed }
}

// snippet.hide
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

// snippet.show
@MainActor
func makePicturesForReview(
  pixelsPerPoint: Double = 2,
  of document: DocumentInfo, in viewer: PDFViewer,
  approve: @MainActor ([RedactionMark], Set<AnnotationInfo>) async throws -> Bool
) async throws -> Data {
  try Task.checkCancellation()
  let render = try await viewer.render(for: document)
  let redaction = try await viewer.redaction(for: document)
  let annotations = try await viewer.annotations(for: document)
  guard try await render.canRender(), try await redaction.canApply() else {
    throw PictureProblem.notAllowed
  }
  try await refreshForPictures(annotations)
  let reviewed = try await redaction.pending()
  let marks = reviewed.map(\.annotationRef)
  let refs = Set(marks)
  func records() async throws -> Set<AnnotationInfo> {
    Set(try await annotations.list().filter { refs.contains($0.annotationRef) })
  }
  let chosen = try await records()
  guard !marks.isEmpty, Set(chosen.map(\.annotationRef)) == refs,
    chosen.allSatisfy({ !regions(of: $0).isEmpty })
  else { throw PictureProblem.reviewMarks }

  try Task.checkCancellation()
  guard try await approve(reviewed, chosen) else { throw CancellationError() }
  try await refreshForPictures(annotations)
  guard try await redaction.pending() == reviewed, try await records() == chosen else {
    throw PictureProblem.reviewMarks
  }
  try Task.checkCancellation()
  let result = try await redaction.apply(marks)
  guard case let .annotations(applied) = result.scope, Set(applied) == refs,
    result.results.allSatisfy({ $0.status == .applied }),
    Set(result.results.map(\.page)) == Set(reviewed.map(\.page))
  else { throw PictureProblem.reviewMarks }
  try Task.checkCancellation()
  try await refreshForPictures(annotations)
  guard try await redaction.pending().isEmpty else { throw PictureProblem.reviewMarks }
  try Task.checkCancellation()

  let data = NSMutableData()
  guard let consumer = CGDataConsumer(data: data), let pdf = CGContext(consumer: consumer, mediaBox: nil, nil)
  else { throw CocoaError(.fileWriteUnknown) }
  for info in try await viewer.pages(of: document) {
    try Task.checkCancellation()
    // The image comes turned the way the page shows, so the new page needs no rotation.
    let picture = try await render.renderPage(
      info.page, options: RenderPageOptions(rotation: info.geometry.turn, scale: pixelsPerPoint))
    var box = CGRect(
      x: 0, y: 0, width: Double(picture.width) / pixelsPerPoint, height: Double(picture.height) / pixelsPerPoint)
    pdf.beginPage(mediaBox: &box)
    pdf.draw(picture.image, in: box)
    pdf.endPage()
  }
  pdf.closePDF()
  try Task.checkCancellation()
  return data as Data
}
