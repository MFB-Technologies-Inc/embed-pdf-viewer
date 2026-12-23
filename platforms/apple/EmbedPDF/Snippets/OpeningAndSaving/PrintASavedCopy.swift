// Print the edited PDF through the system, after checking what it allows.

import EmbedPDF
import Foundation
#if canImport(UIKit)
  import UIKit
#else
  import AppKit
  import PDFKit
#endif

enum PrintFailure: Error { case notAllowed, notPrintable }

@MainActor
func printDocument(_ document: DocumentInfo, in viewer: PDFViewer, jobName: String) async throws {
  // Saved bytes print at full quality and are a copy, so both permissions apply.
  guard try await viewer.allows(.printHigh, in: document),
    try await viewer.canDownload(document)
  else { throw PrintFailure.notAllowed }
  let bytes = try await viewer.save(document)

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
