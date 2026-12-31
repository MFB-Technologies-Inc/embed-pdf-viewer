// Add and remove custom properties one at a time.

import EmbedPDF
import SwiftUI

struct CustomProperties: View {
  let metadata: MetadataCapability
  @State private var fields: CustomMetadata = [:]
  @State private var key = ""
  @State private var value = ""
  @State private var editable = false
  @State private var saving = false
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
    .disabled(!editable || saving)
    .task {
      editable = false
      do {
        try await metadata.ensureLoaded()
        guard try await metadata.customStatus() == .ready,
          let current = try await metadata.customSnapshot()
        else { failure = "Custom properties unavailable."; return }
        let allowed = try await metadata.canUpdate()
        guard !Task.isCancelled else { return }
        fields = current
        editable = allowed
        failure = nil
      } catch {
        if !Task.isCancelled { failure = error.localizedDescription }
      }
    }
  }

  private func write(_ name: String, _ text: String?) {
    saving = true
    Task {
      defer { saving = false }
      do {
        guard try await metadata.customStatus() == .ready, try await metadata.customSnapshot() == fields else {
          failure = "Properties changed. Reopen the form."
          return
        }
        guard !Task.isCancelled else { return }
        fields = try await metadata.updateCustom([name: text])
        if text != nil {
          key = ""
          value = ""
        }
        failure = nil
      } catch {
        failure = error.localizedDescription
      }
    }
  }
}
