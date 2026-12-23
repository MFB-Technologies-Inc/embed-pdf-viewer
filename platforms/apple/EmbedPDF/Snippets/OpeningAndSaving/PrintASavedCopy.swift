// Print the edited PDF through the system, after checking what it allows.

import EmbedPDF
import EmbedPDFModels
import CoreGraphics
import Foundation
#if canImport(UIKit)
  import UIKit
#else
  import AppKit
  import PDFKit
#endif

enum PrintFailure: Error { case notAllowed, notPrintable }

@MainActor
func printDocument(in session: PDFReaderModel.Session, jobName: String) async throws {
  let (viewer, document) = (session.viewer, session.document)
  // The bytes print at full quality and are a copy, so both permissions apply.
  guard try await viewer.allows(.printHigh, in: document),
    try await viewer.canDownload(document)
  else { throw PrintFailure.notAllowed }
  // Text in an open form field isn't in the document yet.
  await session.form?.commitDrafts()
  // Neither is a drawing that waits for its next stroke.
  try? await viewer.annotations(for: document).drafts.finishInkDraft()
  var bytes = try await viewer.save(document)
  if CGDataProvider(data: bytes as CFData).flatMap(CGPDFDocument.init)?.allowsPrinting == false {
    // A saved copy keeps the PDF's passwords and restrictions, so the system may refuse to print it. An
    // extract has none, but it shows layers the PDF hides. It takes `PDFReaderModel(configure: { $0.pageEdit() })`.
    let pages = try await viewer.pages(of: document).map(\.page)
    bytes = try await viewer.pageEdit(for: document).extract(pages)
  }

  #if canImport(UIKit)
    guard UIPrintInteractionController.canPrint(bytes) else { throw PrintFailure.notPrintable }
    let info = UIPrintInfo.printInfo()
    info.jobName = jobName
    let controller = UIPrintInteractionController.shared
    controller.printInfo = info
    controller.printingItem = bytes
    controller.present(animated: true)
  #else
    guard let pdf = PDFDocument(data: bytes),
      let operation = pdf.printOperation(for: .shared, scalingMode: .pageScaleToFit, autoRotate: true)
    else { throw PrintFailure.notPrintable }
    operation.jobTitle = jobName
    operation.run()
  #endif
}
