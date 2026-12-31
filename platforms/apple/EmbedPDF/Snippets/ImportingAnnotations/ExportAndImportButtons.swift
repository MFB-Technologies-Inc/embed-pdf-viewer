// Save an open document's comments to a file, and bring such a file into another version of the document.

import EmbedPDF
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

@MainActor @Observable
final class CommentFiles {
  let session: PDFReaderModel.Session
  var busy = false
  var message = ""
  var bundle: CommentsFile?
  var isExporting = false

  init(session: PDFReaderModel.Session) { self.session = session }

  func start(_ action: @escaping @MainActor () async -> Void) {
    guard !busy, !isExporting else { return }
    busy = true
    message = ""
    Task {
      defer { busy = false }
      await action()
    }
  }
}

struct CommentsMenu: View {
  @Bindable var files: CommentFiles
  private var session: PDFReaderModel.Session { files.session }
  /// Check writes tracked independently from the start of editing.
  /// Reject pending reads and throw on refusal, timeout or cancellation.
  let confirmEdits: @MainActor () async throws -> Void
  @State private var isImporting = false

  var body: some View {
    Menu("Comments") {
      Button("Export…") { files.start { await export() } }
      Button("Import…") { isImporting = true }
    }
    .disabled(files.busy || files.isExporting || isImporting)
    .fileExporter(
      isPresented: $files.isExporting, document: files.bundle, contentType: .json, defaultFilename: "Comments"
    ) { result in
      switch result {
      case .success: files.message = "Comments saved."
      case .failure: files.message = "Couldn't save the comments file."
      }
      files.bundle = nil
    }
    .background {
      Color.clear.fileImporter(isPresented: $isImporting, allowedContentTypes: [.json]) { result in
        files.start { await importFile(result) }
      }
    }
    Text(files.message)
  }

  private func export() async {
    do {
      let annotations = try await session.viewer.annotations(for: session.document)
      guard try await session.viewer.hasDocument(id: session.document.id) else { throw CancellationError() }
      try await annotations.drafts.finishInkDraft()
      let json = try await annotations.export()
      try await confirmEdits()
      guard try await session.viewer.hasDocument(id: session.document.id) else { throw CancellationError() }
      files.bundle = CommentsFile(json: json)
      files.isExporting = true
    } catch {
      files.message = "Check the outstanding edits before exporting."
    }
  }

  private func importFile(_ picked: Result<URL, any Error>) async {
    do {
      let url = try picked.get()
      let isScoped = url.startAccessingSecurityScopedResource()
      defer { if isScoped { url.stopAccessingSecurityScopedResource() } }
      let json = try String(contentsOf: url, encoding: .utf8)
      let annotations = try await session.viewer.annotations(for: session.document)
      guard try await session.viewer.hasDocument(id: session.document.id) else { throw CancellationError() }
      // `restore`, the default, would write other people's names from a file nobody checked.
      let result = try await annotations.import(
        json, optionsJSON: #"{"pages": "by-position", "attribution": "stamp"}"#)
      let left = result.droppedJson == "[]" ? "" : ". Some parts were left out."
      files.message = "\(result.annotationInfos.count) imported\(left)"
    } catch {
      files.message = "Import interrupted. Check the document before trying again."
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
