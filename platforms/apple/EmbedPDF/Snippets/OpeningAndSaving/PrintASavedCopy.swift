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

enum PrintFailure: Error { case notAllowed, notPrintable, cancelledOrFailed }

@MainActor
private func commitPrintableForm(in session: PDFReaderModel.Session) async throws {
  let (viewer, document, form) = (session.viewer, session.document, session.form)
  if let form {
    guard try await viewer.hasDocument(id: document.id) else { throw PrintFailure.notPrintable }
    await form.commitDrafts()
    let pages = try await viewer.pages(of: document)
    let drafts = pages.flatMap { form.items(on: $0.page) }.compactMap { form.draft(for: $0) }
    guard form.lastRejection == nil, form.error == nil, drafts.isEmpty else {
      throw PDFError(.operationFailed, detail: "Check the form for missing answers.")
    }
  }
  try Task.checkCancellation()
}

@MainActor
func preparePrint(in session: PDFReaderModel.Session) async throws -> Data {
  let (viewer, document) = (session.viewer, session.document)
  // The bytes print at full quality and are a copy, so both permissions apply.
  guard try await viewer.allows(.printHigh, in: document),
    try await viewer.canDownload(document)
  else { throw PrintFailure.notAllowed }
  // Text in an open form field isn't in the document yet.
  try await commitPrintableForm(in: session)
  guard try await viewer.hasDocument(id: document.id) else { throw PrintFailure.notPrintable }
  var bytes = try await viewer.save(document)
  guard let pdf = CGDataProvider(data: bytes as CFData).flatMap(CGPDFDocument.init) else {
    throw PrintFailure.notPrintable
  }
  if !pdf.allowsPrinting {
    // A saved copy keeps the PDF's passwords and restrictions, so the system may refuse to print it. An
    // extract has none, but it shows layers the PDF hides. It takes `PDFReaderModel(configure: { $0.pageEdit() })`.
    let pages = try await viewer.pages(of: document).map(\.page)
    bytes = try await viewer.pageEdit(for: document).extract(pages)
  }

  try Task.checkCancellation()
  return bytes
}

@MainActor
func presentPDF(_ bytes: Data, jobName: String) throws {
  try Task.checkCancellation()
  #if canImport(UIKit)
    guard UIPrintInteractionController.canPrint(bytes) else { throw PrintFailure.notPrintable }
    let info = UIPrintInfo.printInfo()
    info.jobName = jobName
    let controller = UIPrintInteractionController.shared
    controller.printInfo = info
    controller.printingItem = bytes
    guard controller.present(animated: true) else { throw PrintFailure.notPrintable }
  #else
    guard let pdf = PDFDocument(data: bytes),
      let operation = pdf.printOperation(for: .shared, scalingMode: .pageScaleToFit, autoRotate: true)
    else { throw PrintFailure.notPrintable }
    operation.jobTitle = jobName
    guard operation.run() else { throw PrintFailure.cancelledOrFailed }
  #endif
}

// snippet.end

// snippet.images
import SwiftUI

@MainActor @Observable
final class PagePrintJob {
  let session: PDFReaderModel.Session
  var work: Task<Void, Never>?
  var finished = 0
  var total = 1
  var failure = ""

  init(session: PDFReaderModel.Session) { self.session = session }
}

struct PrintPages: View {
  let job: PagePrintJob

  var body: some View {
    VStack {
      if let work = job.work {
        ProgressView(value: Double(job.finished), total: Double(job.total))
        Button("Cancel") { work.cancel() }
      } else {
        Button("Print") {
          guard job.work == nil else { return }
          job.failure = ""
          job.finished = 0
          job.work = Task {
            defer { job.work = nil }
            do {
              try await printImages(in: job.session) { job.finished = $0; job.total = $1 }
            } catch {
              job.failure = Task.isCancelled ? "Printing cancelled" : error.localizedDescription
            }
          }
        }
      }
      if !job.failure.isEmpty { Text(job.failure) }
    }
    .onDisappear { job.work?.cancel() }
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
  try Task.checkCancellation()
  try await Task { try await commitPrintableForm(in: session) }.value
  try Task.checkCancellation()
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
  guard try await viewer.hasDocument(id: document.id) else { throw PrintFailure.notPrintable }
  try Task.checkCancellation()
  #if canImport(UIKit)
    let controller = UIPrintInteractionController.shared
    controller.printingItems = images
    guard controller.present(animated: true) else { throw PrintFailure.notPrintable }
  #else
    guard let job = pdf.printOperation(for: .shared, scalingMode: .pageScaleToFit, autoRotate: true)
    else { throw PrintFailure.notPrintable }
    guard job.run() else { throw PrintFailure.cancelledOrFailed }
  #endif
}
// snippet.end
