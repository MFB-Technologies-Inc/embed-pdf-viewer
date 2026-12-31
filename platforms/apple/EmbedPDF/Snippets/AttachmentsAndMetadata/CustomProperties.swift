// Add and remove custom properties one at a time.

import EmbedPDF
import SwiftUI

@MainActor @Observable
final class CustomEdits {
  let viewer: PDFViewer
  let document: DocumentInfo
  let metadata: MetadataCapability
  var operation: Task<Void, Never>?
  var result: String?

  init(viewer: PDFViewer, document: DocumentInfo, metadata: MetadataCapability) {
    self.viewer = viewer
    self.document = document
    self.metadata = metadata
  }
}

struct CustomProperties: View {
  let edits: CustomEdits

  var body: some View {
    CustomFieldsForm(edits: edits).id(ObjectIdentifier(edits))
  }
}

private struct CustomFieldsForm: View {
  let edits: CustomEdits
  private var metadata: MetadataCapability { edits.metadata }
  @State private var fields: CustomMetadata = [:]
  @State private var key = ""
  @State private var value = ""
  @State private var editable = false
  @State private var source: MetadataCapability?
  @State private var failure: String?

  var body: some View {
    Form {
      ForEach(fields.keys.sorted(), id: \.self) { name in
        HStack {
          LabeledContent(name, value: fields[name] ?? "")
          Button("Remove", role: .destructive) { write(name, nil) }
        }
      }
      TextField("Key", text: $key)
      TextField("Value", text: $value)
      Button("Add") { write(key, value) }
        .disabled(key.isEmpty || fields[key] != nil)
      if let message = failure ?? edits.result { Text(message) }
    }
    .disabled(!editable || edits.operation != nil)
    .task {
      await edits.operation?.value
      guard !Task.isCancelled else { return }
      editable = false
      do {
        try await metadata.ensureLoaded()
        guard try await metadata.customStatus() == .ready,
          let current = try await metadata.customSnapshot()
        else {
          guard !Task.isCancelled else { return }
          failure = "Custom properties unavailable."
          return
        }
        let allowed = try await metadata.canUpdate()
        guard !Task.isCancelled else { return }
        fields = current
        source = metadata
        editable = allowed
        failure = nil
      } catch {
        if !Task.isCancelled { failure = error.localizedDescription }
      }
    }
  }

  private func write(_ name: String, _ text: String?) {
    guard let metadata = source, edits.operation == nil else { return }
    let expected = fields
    failure = nil
    edits.result = nil
    edits.operation = Task {
      defer { edits.operation = nil }
      do {
        guard try await metadata.customStatus() == .ready, try await metadata.customSnapshot() == expected else {
          guard !Task.isCancelled else { return }
          edits.result = "Properties changed. Reopen the form."
          return
        }
        guard try await edits.viewer.hasDocument(id: edits.document.id) else { throw CancellationError() }
        let updated = try await metadata.updateCustom([name: text])
        try Task.checkCancellation()
        fields = updated
        if text != nil {
          key = ""
          value = ""
        }
        edits.result = "Properties updated."
      } catch {
        edits.result = error.localizedDescription
      }
    }
  }
}
