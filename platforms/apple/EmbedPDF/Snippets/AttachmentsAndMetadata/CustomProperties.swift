// Add and remove custom properties one at a time.

import EmbedPDF
import SwiftUI

struct CustomProperties: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  let metadata: MetadataCapability

  var body: some View {
    CustomFieldsForm(metadata: metadata)
      .id(document.id)
      .id(ObjectIdentifier(viewer))
  }
}

private struct CustomFieldsForm: View {
  let metadata: MetadataCapability
  @State private var fields: CustomMetadata = [:]
  @State private var key = ""
  @State private var value = ""
  @State private var editable = false
  @State private var source: MetadataCapability?
  @State private var save: Task<Void, Never>?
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
      if let failure { Text(failure) }
    }
    .disabled(!editable || save != nil)
    .onDisappear {
      save?.cancel()
      save = nil
    }
    .task {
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
    guard let metadata = source, save == nil else { return }
    save = Task {
      defer { if !Task.isCancelled { save = nil } }
      do {
        guard try await metadata.customStatus() == .ready, try await metadata.customSnapshot() == fields else {
          guard !Task.isCancelled else { return }
          failure = "Properties changed. Reopen the form."
          return
        }
        guard !Task.isCancelled else { return }
        let updated = try await metadata.updateCustom([name: text])
        try Task.checkCancellation()
        fields = updated
        if text != nil {
          key = ""
          value = ""
        }
        failure = nil
      } catch {
        guard !Task.isCancelled else { return }
        failure = error.localizedDescription
      }
    }
  }
}
