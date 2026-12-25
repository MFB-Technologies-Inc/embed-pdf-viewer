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

  static var transferRepresentation: some TransferRepresentation {
    DataRepresentation(exportedContentType: .pdf) { pdf in
      // Text in an open form field isn't in the document yet.
      await pdf.form?.commitDrafts()
      return try await pdf.viewer.save(pdf.document)
    }
    .suggestedFileName { $0.fileName }
  }
}

struct SaveButtons: View {
  let session: PDFReaderModel.Session
  let fileName: String
  @State private var canDownload = false
  @State private var export: SavedFile?
  @State private var isExporting = false
  @State private var failure: String?

  var body: some View {
    HStack {
      ShareLink(
        item: EditedPDF(
          viewer: session.viewer, document: session.document, form: session.form, fileName: fileName),
        preview: SharePreview(fileName))
      Button("Export") { Task { await prepareExport() } }
      if let failure { Text(failure) }
    }
    .disabled(!canDownload)
    .task { canDownload = (try? await session.viewer.canDownload(session.document)) ?? false }
    .fileExporter(
      isPresented: $isExporting, document: export, contentType: .pdf, defaultFilename: fileName
    ) { result in
      if case let .failure(error) = result { failure = error.localizedDescription }
      export = nil
    }
  }

  private func prepareExport() async {
    do {
      await session.form?.commitDrafts()
      export = SavedFile(data: try await session.viewer.save(session.document))
      // A value that isn't in the document goes back in its box, or is dropped when its page has scrolled away.
      // `session.pages` lacks pages added since the open.
      let isInBox = try await session.viewer.pages(of: session.document).contains { page in
        session.form?.items(on: page.page).contains { session.form?.draft(for: $0) != nil } ?? false
      }
      let didFail = session.form?.lastRejection != nil || session.form?.error != nil
      failure = isInBox || didFail ? "An answer may be missing from the file. Check the form." : nil
      isExporting = true
    } catch {
      failure = error.detail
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
