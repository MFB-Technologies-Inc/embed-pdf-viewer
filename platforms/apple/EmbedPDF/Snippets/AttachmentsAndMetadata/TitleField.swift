// Edit a document's title in a text field, disabled where the user may not change it.

import EmbedPDF
import SwiftUI

struct TitleField: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  @State private var title = ""
  @State private var canUpdate = false
  @State private var failure: String?

  var body: some View {
    LabeledContent("Title") {
      TextField("Title", text: $title)
        .disabled(!canUpdate)
        .onSubmit { Task { await save() } }
      if let failure { Text(failure) }
    }
    .task(id: document.id) { await load() }
  }

  private func load() async {
    do {
      let metadata = try await viewer.metadata(for: document)
      try await metadata.ensureLoaded()
      title = try await metadata.snapshot()?.title ?? ""
      canUpdate = try await metadata.canUpdate()
    } catch {
      failure = "The title couldn't be read."
    }
  }

  private func save() async {
    do {
      let patch = title.isEmpty ? MetadataPatch(clear: [.title]) : MetadataPatch(title: title)
      _ = try await viewer.metadata(for: document).update(patch)
      failure = nil
    } catch {
      failure = "The title wasn't changed."
    }
  }
}
