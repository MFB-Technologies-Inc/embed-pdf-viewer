// Share the edited PDF, or export it to a file the user picks.

import CoreTransferable
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

/// The document as a PDF, saved only when the user picks where it goes.
@MainActor @Observable
final class EditedPDF: Transferable {
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  let fileName: String

  private(set) var busy = false
  var failure: String?

  init(model: PDFReaderModel, session: PDFReaderModel.Session, fileName: String) {
    self.model = model
    self.session = session
    self.fileName = fileName
  }

  var current: Bool {
    guard case let .ready(now) = model.phase else { return false }
    return now.reader === session.reader
  }

  private func bytes() async throws -> Data {
    let (viewer, document, form) = (session.viewer, session.document, session.form)
    guard current, try await viewer.canDownload(document), current else {
      throw PDFError(.permissionDenied, detail: "Can't export this document.")
    }
    if let form {
      await form.commitDrafts()
      let pages = try await viewer.pages(of: document)
      let drafts = pages.flatMap { form.items(on: $0.page) }.compactMap { form.draft(for: $0) }
      guard form.lastRejection == nil, form.error == nil, drafts.isEmpty else {
        throw PDFError(.operationFailed, detail: "Check the form for missing answers.")
      }
    }
    guard current else { throw CancellationError() }
    return try await viewer.save(document)
  }

  private func save() async throws -> Data {
    try Task.checkCancellation()
    guard current, !busy else {
      throw PDFError(.invalidState, detail: "Check the open document and pending export.")
    }
    busy = true
    failure = nil
    defer { busy = false }
    do {
      let data = try await Task { try await self.bytes() }.value
      try Task.checkCancellation()
      guard current else { throw CancellationError() }
      return data
    } catch {
      failure = error.localizedDescription
      throw error
    }
  }

  nonisolated static var transferRepresentation: some TransferRepresentation {
    DataRepresentation(exportedContentType: .pdf) { pdf in
      try await pdf.save()
    }
    .suggestedFileName { $0.fileName }
  }
}

struct SaveButtons: View {
  let copy: EditedPDF
  @State private var isExporting = false
  @State private var canDownload = false

  var body: some View {
    HStack {
      ShareLink(item: copy, preview: SharePreview(copy.fileName))
      Button("Export") { isExporting = true }
      if let failure = copy.failure { Text(failure) }
    }
    .disabled(!canDownload || !copy.current || copy.busy || isExporting)
    .task(id: ObjectIdentifier(copy.session.reader)) {
      canDownload = false
      let session = copy.session
      do {
        let allowed = try await session.viewer.canDownload(session.document)
        if !Task.isCancelled { canDownload = allowed }
      } catch {
        if !Task.isCancelled { copy.failure = error.localizedDescription }
      }
    }
    .fileExporter(
      isPresented: $isExporting, item: copy, contentTypes: [.pdf], defaultFilename: copy.fileName
    ) { result in
      if case let .failure(error) = result { copy.failure = error.localizedDescription }
    }
  }
}
