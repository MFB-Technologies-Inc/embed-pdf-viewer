// Attach a file the user picks, and save the file of an attachment.

import EmbedPDF
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

/// Puts the picked file at `point` on `page`.
struct AttachButton: View {
  let session: PDFReaderModel.Session
  let page: PageRef
  let point: Point
  @State private var isPicking = false

  var body: some View {
    Button("Attach a File") { isPicking = true }
      .fileImporter(isPresented: $isPicking, allowedContentTypes: [.data]) { result in
        guard case let .success(url) = result else { return }
        Task {
          do { try await attach(url) } catch { print("Couldn't attach it:", error) }
        }
      }
  }

  private func attach(_ url: URL) async throws {
    let isScoped = url.startAccessingSecurityScopedResource()
    defer { if isScoped { url.stopAccessingSecurityScopedResource() } }
    let file = AnnotationAttachmentFile(
      bytes: try Data(contentsOf: url), name: url.lastPathComponent,
      mimeType: UTType(filenameExtension: url.pathExtension)?.preferredMIMEType)
    _ = try await session.viewer.annotations(for: session.document).drafts
      .createAttachment(file, at: point, on: page)
  }
}

/// Saves the file of `attachment`, such as the one in `selected()`.
struct SaveAttachmentButton: View {
  let session: PDFReaderModel.Session
  let attachment: AnnotationInfo
  @State private var file: ExportedFile?
  @State private var isExporting = false

  var body: some View {
    Button("Save the File") { Task { await read() } }
      .disabled(attachment.fileAttachment?.file == nil)
      .fileExporter(isPresented: $isExporting, document: file, contentType: .data, defaultFilename: name) { result in
        if case let .failure(error) = result { print("Couldn't save it:", error) }
        file = nil
      }
  }

  /// The PDF wrote the name, so only its last part is used.
  private var name: String {
    ((attachment.fileAttachment?.file?.name ?? "") as NSString).lastPathComponent
  }

  private func read() async {
    do {
      let annotations = try await session.viewer.annotations(for: session.document)
      file = ExportedFile(data: try await annotations.drafts.readAttachment(attachment.annotationRef))
      isExporting = true
    } catch {
      print("Couldn't read it:", error)
    }
  }
}

struct ExportedFile: FileDocument {
  static let readableContentTypes = [UTType.data]
  var data: Data

  init(data: Data) { self.data = data }
  init(configuration: ReadConfiguration) throws { data = configuration.file.regularFileContents ?? Data() }
  func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
    FileWrapper(regularFileWithContents: data)
  }
}
