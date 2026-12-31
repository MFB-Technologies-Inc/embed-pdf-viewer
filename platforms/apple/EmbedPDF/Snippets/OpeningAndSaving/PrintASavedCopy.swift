// Print the edited PDF through the system, after checking what it allows.

// snippet.pdf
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

// snippet.end

// snippet.images
import SwiftUI

struct PrintPages: View {
  let session: PDFReaderModel.Session
  @State private var work: Task<Void, Never>?
  @State private var finished = 0
  @State private var total = 1
  @State private var failure = ""

  var body: some View {
    VStack {
      if let work {
        ProgressView(value: Double(finished), total: Double(total))
        Button("Cancel") { work.cancel() }
      } else {
        Button("Print") {
          failure = ""
          finished = 0
          work = Task {
            defer { work = nil }
            do {
              try await printImages(in: session) { finished = $0; total = $1 }
            } catch {
              failure = Task.isCancelled ? "Printing cancelled" : error.localizedDescription
            }
          }
        }
      }
      if !failure.isEmpty { Text(failure) }
    }
    .onDisappear { work?.cancel() }
  }
}

@MainActor
func printImages(
  in session: PDFReaderModel.Session, progress: (Int, Int) -> Void
) async throws {
  let (viewer, document) = (session.viewer, session.document)
  let high = try await viewer.allows(.printHigh, in: document)
  let standard = try await viewer.allows(.print, in: document)
  guard high || standard, try await viewer.allows(.render, in: document) else {
    throw PrintFailure.notAllowed
  }
  await session.form?.commitDrafts()
  let pages = try await viewer.pages(of: document)
  guard !pages.isEmpty else { throw PrintFailure.notPrintable }
  let render = try await viewer.render(for: document)
  let scale = (high ? 300.0 : 150.0) / 72
  #if canImport(UIKit)
    var images: [UIImage] = []
  #else
    let pdf = PDFDocument()
  #endif
  for (index, info) in pages.enumerated() {
    try Task.checkCancellation()
    let page = try await render.renderPage(
      info.page, options: RenderPageOptions(rotation: info.geometry.turn, scale: scale))
    #if canImport(UIKit)
      images.append(UIImage(cgImage: page.image, scale: scale, orientation: .up))
    #else
      let size = NSSize(width: Double(page.width) / scale, height: Double(page.height) / scale)
      guard let sheet = PDFPage(image: NSImage(cgImage: page.image, size: size)) else {
        throw PrintFailure.notPrintable
      }
      pdf.insert(sheet, at: index)
    #endif
    progress(index + 1, pages.count)
  }
  try Task.checkCancellation()
  #if canImport(UIKit)
    let controller = UIPrintInteractionController.shared
    controller.printingItems = images
    controller.present(animated: true)
  #else
    guard let job = pdf.printOperation(for: .shared, scalingMode: .pageScaleToFit, autoRotate: true)
    else { throw PrintFailure.notPrintable }
    job.run()
  #endif
}
// snippet.end
