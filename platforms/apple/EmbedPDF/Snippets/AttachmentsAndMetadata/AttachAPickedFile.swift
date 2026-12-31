// Attach a file the user picks, with its name and type.

import EmbedPDF
import SwiftUI
import UniformTypeIdentifiers

struct AttachButton: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  let attachments: AttachmentCapability

  var body: some View {
    FilePickerButton(attachments: attachments)
      .id(document.id)
      .id(ObjectIdentifier(viewer))
  }
}

private struct FilePickerButton: View {
  let attachments: AttachmentCapability
  @State private var destination: AttachmentCapability?
  @State private var operation: Task<Void, Never>?
  @State private var isPicking = false
  @State private var failure: String?

  var body: some View {
    Button("Attach a file") {
      destination = attachments
      isPicking = true
    }
    .disabled(operation != nil)
    .fileImporter(isPresented: $isPicking, allowedContentTypes: [.item]) { result in
      guard let target = destination else { return }
      destination = nil
      switch result {
      case let .success(url):
        operation = Task { await attach(url, to: target) }
      case let .failure(error):
        if (error as? CocoaError)?.code != .userCancelled {
          failure = error.localizedDescription
        }
      }
    }
    .onDisappear {
      isPicking = false
      destination = nil
      operation?.cancel()
      operation = nil
    }
    if let failure { Text(failure) }
  }

  private func attach(_ url: URL, to target: AttachmentCapability) async {
    guard !Task.isCancelled else { return }
    defer { if !Task.isCancelled { operation = nil } }
    let hasAccess = url.startAccessingSecurityScopedResource()
    defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
    do {
      let file = AttachmentFileSource(
        data: try Data(contentsOf: url), name: url.lastPathComponent,
        mimeType: UTType(filenameExtension: url.pathExtension)?.preferredMIMEType)
      try Task.checkCancellation()
      _ = try await target.add([file])
      try Task.checkCancellation()
      failure = nil
    } catch {
      guard !Task.isCancelled else { return }
      failure = "Couldn't confirm the attachment. Check the file list before retrying."
    }
  }
}
