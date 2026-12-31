// Attach a file the user picks, with its name and type.

import EmbedPDF
import SwiftUI
import UniformTypeIdentifiers

struct AttachButton: View {
  let attachments: AttachmentCapability
  @State private var isPicking = false
  @State private var failure: String?

  var body: some View {
    Button("Attach a file") { isPicking = true }
      .fileImporter(isPresented: $isPicking, allowedContentTypes: [.item]) { result in
        guard case let .success(url) = result else { return }
        Task { await attach(url) }
      }
    if let failure { Text(failure) }
  }

  private func attach(_ url: URL) async {
    let hasAccess = url.startAccessingSecurityScopedResource()
    defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
    do {
      let file = AttachmentFileSource(
        data: try Data(contentsOf: url), name: url.lastPathComponent,
        mimeType: UTType(filenameExtension: url.pathExtension)?.preferredMIMEType)
      _ = try await attachments.add([file])
      failure = nil
    } catch {
      failure = "Couldn't confirm the attachment. Check the file list before retrying."
    }
  }
}
