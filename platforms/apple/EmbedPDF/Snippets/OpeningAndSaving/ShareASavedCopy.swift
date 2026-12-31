// Share the edited PDF, or export it to a file the user picks.

import CoreTransferable
import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

/// The document as a PDF, saved only when the user picks where it goes.
struct EditedPDF: Transferable {
  let viewer: PDFViewer
  let document: DocumentInfo
  let form: FormLayerModel?
  let fileName: String

  @MainActor
  func bytes() async throws -> Data {
    if let form {
      await form.commitDrafts()
      let pages = try await viewer.pages(of: document)
      let drafts = pages.flatMap { form.items(on: $0.page) }.compactMap { form.draft(for: $0) }
      guard form.lastRejection == nil, form.error == nil, drafts.isEmpty else {
        throw PDFError(.operationFailed, detail: "Check the form for missing answers.")
      }
    }
    try Task.checkCancellation()
    return try await viewer.save(document)
  }

  static var transferRepresentation: some TransferRepresentation {
    DataRepresentation(exportedContentType: .pdf) { pdf in
      try await pdf.bytes()
    }
    .suggestedFileName { $0.fileName }
  }
}

struct SaveButtons: View {
  let session: PDFReaderModel.Session
  let fileName: String
  @State private var canDownload = false
  @State private var preparation: Task<Void, Never>?
  @State private var export: SavedFile?
  @State private var isExporting = false
  @State private var failure: String?

  private var copy: EditedPDF {
    EditedPDF(viewer: session.viewer, document: session.document, form: session.form, fileName: fileName)
  }

  var body: some View {
    HStack {
      ShareLink(item: copy, preview: SharePreview(fileName))
      Button("Export") {
        preparation?.cancel()
        preparation = Task { await prepareExport() }
      }
      .disabled(preparation != nil || isExporting)
      if let failure { Text(failure) }
    }
    .disabled(!canDownload)
    .task(id: session.document.id) {
      preparation?.cancel()
      preparation = nil
      isExporting = false
      export = nil
      canDownload = false
      failure = nil
      do {
        let allowed = try await session.viewer.canDownload(session.document)
        if !Task.isCancelled { canDownload = allowed }
      } catch {
        if !Task.isCancelled { failure = error.localizedDescription }
      }
    }
    .onDisappear { preparation?.cancel() }
    .fileExporter(
      isPresented: $isExporting, document: export, contentType: .pdf, defaultFilename: fileName
    ) { result in
      if case let .failure(error) = result { failure = error.localizedDescription }
      export = nil
    }
  }

  private func prepareExport() async {
    defer { if !Task.isCancelled { preparation = nil } }
    do {
      failure = nil
      let bytes = try await copy.bytes()
      try Task.checkCancellation()
      export = SavedFile(data: bytes)
      isExporting = true
    } catch {
      if !Task.isCancelled { failure = error.localizedDescription }
    }
  }
}

struct SavedFile: FileDocument {
  static let readableContentTypes: [UTType] = [.pdf]
  let data: Data

  init(data: Data) { self.data = data }
  init(configuration: ReadConfiguration) throws {
    guard let data = configuration.file.regularFileContents else {
      throw CocoaError(.fileReadCorruptFile)
    }
    self.data = data
  }
  func fileWrapper(configuration: WriteConfiguration) -> FileWrapper {
    FileWrapper(regularFileWithContents: data)
  }
}
