// Save an open document's comments to a file, and bring such a file into another version of the document.

import EmbedPDF
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

struct CommentsMenu: View {
  let session: PDFReaderModel.Session
  /// Check writes tracked independently from the start of editing.
  /// Reject pending reads and throw on refusal, timeout or cancellation.
  let confirmEdits: @MainActor () async throws -> Void
  @State private var bundle: CommentsFile?
  @State private var isExporting = false
  @State private var isImporting = false
  @State private var message = ""

  var body: some View {
    Menu("Comments") {
      Button("Export…") { Task { await export() } }
      Button("Import…") { isImporting = true }
    }
    .fileExporter(
      isPresented: $isExporting, document: bundle, contentType: .json, defaultFilename: "Comments"
    ) { result in
      if case .failure = result { message = "Couldn't save the comments file." }
      bundle = nil
    }
    .background {
      Color.clear.fileImporter(isPresented: $isImporting, allowedContentTypes: [.json]) { result in
        Task { await importFile(result) }
      }
    }
    Text(message)
  }

  private func export() async {
    do {
      let annotations = try await session.viewer.annotations(for: session.document)
      try await annotations.drafts.finishInkDraft()
      let json = try await annotations.export()
      try await confirmEdits()
      try Task.checkCancellation()
      bundle = CommentsFile(json: json)
      isExporting = true
    } catch {
      message = "Check the outstanding edits before exporting."
    }
  }

  private func importFile(_ picked: Result<URL, any Error>) async {
    do {
      let url = try picked.get()
      let isScoped = url.startAccessingSecurityScopedResource()
      defer { if isScoped { url.stopAccessingSecurityScopedResource() } }
      let json = try String(contentsOf: url, encoding: .utf8)
      let annotations = try await session.viewer.annotations(for: session.document)
      // `restore`, the default, would write other people's names from a file nobody checked.
      let result = try await annotations.import(
        json, optionsJSON: #"{"pages": "by-position", "attribution": "stamp"}"#)
      let left = result.droppedJson == "[]" ? "" : ". Some parts were left out."
      message = "\(result.annotationInfos.count) imported\(left)"
    } catch {
      message = "Import interrupted. Check the document before trying again."
    }
  }
}

struct CommentsFile: FileDocument {
  static let readableContentTypes: [UTType] = [.json]
  var json: String

  init(json: String) { self.json = json }

  init(configuration: ReadConfiguration) throws {
    json = String(decoding: configuration.file.regularFileContents ?? Data(), as: UTF8.self)
  }

  func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
    FileWrapper(regularFileWithContents: Data(json.utf8))
  }
}
