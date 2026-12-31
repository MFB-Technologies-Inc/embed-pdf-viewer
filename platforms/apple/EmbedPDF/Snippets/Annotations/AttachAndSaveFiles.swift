// Attach a file the user picks, and save the file of an attachment.

import EmbedPDF
import EmbedPDFUI
import SwiftUI
import UniformTypeIdentifiers

@MainActor @Observable
final class AttachmentWriter {
  let session: PDFReaderModel.Session
  private(set) var busy = false
  private(set) var created: AnnotationRef?
  private(set) var failure: String?

  init(session: PDFReaderModel.Session) {
    self.session = session
  }

  func attach(_ url: URL, at point: Point, on page: PageRef) {
    guard !busy else { return }
    busy = true
    created = nil
    failure = nil

    Task {
      defer { busy = false }
      let scoped = url.startAccessingSecurityScopedResource()
      defer {
        if scoped { url.stopAccessingSecurityScopedResource() }
      }

      do {
        let file = AnnotationAttachmentFile(
          bytes: try Data(contentsOf: url),
          name: url.lastPathComponent,
          mimeType: UTType(
            filenameExtension: url.pathExtension
          )?.preferredMIMEType)

        let annotations = try await session.viewer.annotations(
          for: session.document)
        created = try await annotations.drafts.createAttachment(
          file, at: point, on: page)
      } catch {
        failure = "Attachment wasn't confirmed: \(error)"
      }
    }
  }
}

/// Keep the page and point with the session that supplied them.
struct Placement {
  let session: PDFReaderModel.Session
  let page: PageRef
  let point: Point
}

struct AttachButton: View {
  let writer: AttachmentWriter
  let target: Placement

  var body: some View {
    VStack {
      if target.session.reader === writer.session.reader {
        ImportButton(writer: writer, target: target)
          .id(ObjectIdentifier(writer.session.reader))
          .id(target.page)
          .id(target.point)
      }
      if writer.busy { ProgressView() }
      if let failure = writer.failure { Text(failure) }
      if let ref = writer.created { Text("Attached: \(String(describing: ref))") }
    }
  }
}

private struct ImportButton: View {
  let writer: AttachmentWriter
  let target: Placement
  @State private var isPicking = false
  @State private var pickerError: String?
  @State private var active = false

  var body: some View {
    Button("Attach a File") {
      pickerError = nil
      isPicking = true
    }
    .disabled(writer.busy)
    .fileImporter(isPresented: $isPicking, allowedContentTypes: [.data]) { result in
      guard active, writer.session.reader === target.session.reader else { return }
      do {
        writer.attach(try result.get(), at: target.point, on: target.page)
      } catch {
        pickerError = String(describing: error)
      }
    }
    .onAppear { active = true }
    .onDisappear {
      active = false
      isPicking = false
    }
    if let pickerError { Text(pickerError) }
  }
}

struct AttachmentTarget {
  let session: PDFReaderModel.Session
  let attachment: AnnotationInfo
}

struct SaveAttachmentButton: View {
  let session: PDFReaderModel.Session
  let target: AttachmentTarget

  var body: some View {
    if session.reader === target.session.reader {
      ExportButton(session: session, attachment: target.attachment)
        .id(ObjectIdentifier(session.reader))
        .id(target.attachment)
    }
  }
}

private struct ExportButton: View {
  let session: PDFReaderModel.Session
  let attachment: AnnotationInfo
  @State private var failure: String?
  @State private var file: ExportedFile?
  @State private var reading = false
  @State private var isExporting = false
  @State private var owner: ObjectIdentifier?

  var body: some View {
    if let failure { Text(failure) }
    Button("Save the File") {
      failure = nil
      reading = true
    }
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
          if !Task.isCancelled { failure = "Couldn't read it: \(error)" }
        }
        if !Task.isCancelled { self.reading = false }
      }
      .fileExporter(isPresented: $isExporting, document: file, contentType: .data, defaultFilename: name) { result in
        if case let .failure(error) = result { failure = "Couldn't save it: \(error)" }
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
