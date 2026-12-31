// Attach a file the user picks, with its name and type.

import EmbedPDF
import SwiftUI
import UniformTypeIdentifiers

@MainActor @Observable
final class AttachmentWrite {
  let viewer: PDFViewer
  let document: DocumentInfo
  let attachments: AttachmentCapability
  var operation: Task<Void, Never>?
  var result: String?

  init(viewer: PDFViewer, document: DocumentInfo, attachments: AttachmentCapability) {
    self.viewer = viewer
    self.document = document
    self.attachments = attachments
  }
}

struct AttachButton: View {
  let edits: AttachmentWrite

  var body: some View {
    FilePickerButton(edits: edits).id(ObjectIdentifier(edits))
  }
}

private struct FilePickerButton: View {
  let edits: AttachmentWrite
  private var attachments: AttachmentCapability { edits.attachments }
  @State private var destination: AttachmentCapability?
  @State private var isPicking = false

  var body: some View {
    Button("Attach a file") {
      destination = attachments
      isPicking = true
    }
    .disabled(edits.operation != nil)
    .fileImporter(isPresented: $isPicking, allowedContentTypes: [.item]) { result in
      guard edits.operation == nil, let target = destination else { return }
      destination = nil
      switch result {
      case let .success(url):
        edits.result = nil
        edits.operation = Task { await attach(url, to: target) }
      case let .failure(error):
        if (error as? CocoaError)?.code != .userCancelled {
          edits.result = error.localizedDescription
        }
      }
    }
    .onDisappear {
      isPicking = false
      destination = nil
    }
    if let failure = edits.result { Text(failure) }
  }

  private func attach(_ url: URL, to target: AttachmentCapability) async {
    defer { edits.operation = nil }
    let hasAccess = url.startAccessingSecurityScopedResource()
    defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
    do {
      let file = AttachmentFileSource(
        data: try Data(contentsOf: url), name: url.lastPathComponent,
        mimeType: UTType(filenameExtension: url.pathExtension)?.preferredMIMEType)
      guard try await edits.viewer.hasDocument(id: edits.document.id) else { throw CancellationError() }
      let added = try await target.add([file])
      edits.result = added.count == 1 ? "Attachment added." : "Check the file list."
    } catch {
      edits.result = "Couldn't confirm the attachment. Check the file list before retrying."
    }
  }
}
