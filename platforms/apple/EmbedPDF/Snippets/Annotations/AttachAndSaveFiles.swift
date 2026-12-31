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

  var body: some View {
    ImportButton(session: session, page: page, point: point)
      .id(ObjectIdentifier(session.reader))
      .id(page)
      .id(point)
  }
}

private struct ImportButton: View {
  let session: PDFReaderModel.Session
  let page: PageRef
  let point: Point
  @State private var isPicking = false
  @State private var url: URL?
  @State private var active = false

  var body: some View {
    Button("Attach a File") { isPicking = true }
      .disabled(url != nil)
      .fileImporter(isPresented: $isPicking, allowedContentTypes: [.data]) { result in
        guard active else { return }
        do { url = try result.get() } catch { print("Couldn't open it:", error) }
      }
      .task(id: url) { [url] in
        guard let url else { return }
        do { try await attach(url) } catch {
          if !Task.isCancelled { print("Couldn't attach it:", error) }
        }
        if !Task.isCancelled { self.url = nil }
      }
      .onAppear { active = true }
      .onDisappear {
        active = false
        isPicking = false
        url = nil
      }
  }

  private func attach(_ url: URL) async throws {
    let isScoped = url.startAccessingSecurityScopedResource()
    defer { if isScoped { url.stopAccessingSecurityScopedResource() } }
    let file = AnnotationAttachmentFile(
      bytes: try Data(contentsOf: url), name: url.lastPathComponent,
      mimeType: UTType(filenameExtension: url.pathExtension)?.preferredMIMEType)
    let annotations = try await session.viewer.annotations(for: session.document)
    try Task.checkCancellation()
    _ = try await annotations.drafts.createAttachment(file, at: point, on: page)
  }
}

struct SaveAttachmentButton: View {
  let session: PDFReaderModel.Session
  let attachment: AnnotationInfo

  var body: some View {
    ExportButton(session: session, attachment: attachment)
      .id(ObjectIdentifier(session.reader))
      .id(attachment)
  }
}

private struct ExportButton: View {
  let session: PDFReaderModel.Session
  let attachment: AnnotationInfo
  @State private var file: ExportedFile?
  @State private var reading = false
  @State private var isExporting = false
  @State private var owner: ObjectIdentifier?

  var body: some View {
    Button("Save the File") { reading = true }
      .disabled(reading || attachment.fileAttachment?.file == nil)
      .onAppear { owner = ObjectIdentifier(session.reader) }
      .onDisappear {
        owner = nil
        reading = false
        isExporting = false
        file = nil
      }
      .task(id: reading) { [reading] in
        guard reading else { return }
        let id = ObjectIdentifier(session.reader)
        do {
          let annotations = try await session.viewer.annotations(for: session.document)
          try Task.checkCancellation()
          let data = try await annotations.drafts.readAttachment(attachment.annotationRef)
          try Task.checkCancellation()
          guard owner == id else { return }
          file = ExportedFile(data: data)
          isExporting = true
        } catch {
          if !Task.isCancelled { print("Couldn't read it:", error) }
        }
        if !Task.isCancelled { self.reading = false }
      }
      .fileExporter(isPresented: $isExporting, document: file, contentType: .data, defaultFilename: name) { result in
        if case let .failure(error) = result { print("Couldn't save it:", error) }
        file = nil
      }
  }

  /// The PDF wrote the name, so only its last part is used.
  private var name: String {
    ((attachment.fileAttachment?.file?.name ?? "") as NSString).lastPathComponent
  }
}

struct ExportedFile: FileDocument {
  static let readableContentTypes = [UTType.data]
  var data: Data

  init(data: Data) { self.data = data }
  init(configuration: ReadConfiguration) throws {
    guard let bytes = configuration.file.regularFileContents else { throw CocoaError(.fileReadCorruptFile) }
    data = bytes
  }
  func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
    FileWrapper(regularFileWithContents: data)
  }
}
