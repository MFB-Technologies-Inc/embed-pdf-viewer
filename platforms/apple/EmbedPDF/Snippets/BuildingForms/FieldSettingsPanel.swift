// Build a settings panel for the selected field from the form's own description of it.

import EmbedPDF
import Foundation
import SwiftUI

struct FieldSettingsPanel: View {
  let form: FormCapability
  let field: FormFieldRef

  var body: some View {
    // A new view for each field, so nothing typed for one can end up in another.
    FieldSettings(form: form, field: field).id(field)
  }
}

private struct FieldSettings: View {
  let form: FormCapability
  let field: FormFieldRef
  @State private var properties: [FormSettingProperty] = []
  @State private var values: [String: Any] = [:]
  @State private var problem: String?

  var body: some View {
    Form {
      ForEach(properties, id: \.key) { property in
        switch property.control {
        case .flag:
          Toggle(
            property.label,
            isOn: Binding(
              get: { values[property.key] as? Bool ?? false },
              set: { on in Task { problem = await write(property.key, on) } }))
        case .text:
          TextSetting(label: property.label, stored: values[property.key] as? String ?? "") { text in
            // An empty text clears the setting; a name can't be cleared, so the form refuses that one.
            await write(property.key, text.isEmpty ? NSNull() : text)
          }
        default:
          // `.number`, `.options`, `.choice`, `.choices`, `.assignment` and `.format`.
          LabeledContent(property.label, value: "Not shown here")
        }
      }
      if let problem { Text(problem).foregroundStyle(.red) }
    }
    .task { await load() }
  }

  private func load() async {
    guard let settings = try? await form.fieldSettings(field) else { return }
    let json = try? JSONSerialization.jsonObject(with: Data(settings.valuesJson.utf8))
    values = json as? [String: Any] ?? [:]
    properties = settings.properties
  }

  /// Why the form refused the value, or `nil` once it's written.
  private func write(_ key: String, _ value: Any) async -> String? {
    do {
      let patch = try JSONSerialization.data(withJSONObject: [key: value])
      _ = try await form.update(field, patchJSON: String(decoding: patch, as: UTF8.self))
      await load()
      return nil
    } catch {
      return (error as? PDFError)?.detail ?? error.localizedDescription
    }
  }
}

/// Writes what's typed when the cursor leaves the box, and when the panel closes or changes fields.
private struct TextSetting: View {
  let label: String
  let stored: String
  let write: (String) async -> String?
  /// What's typed and not written yet. Refused text stays here to be corrected, until the panel closes.
  @State private var typed: String?
  @State private var problem: String?
  @FocusState private var isFocused: Bool

  var body: some View {
    TextField(
      label,
      text: Binding(
        get: { typed ?? stored },
        // SwiftUI also sets the text it already shows, when the cursor enters the box.
        set: { if typed != nil || $0 != stored { typed = $0 } }))
      .focused($isFocused)
      .onSubmit(commit)
      .onChange(of: isFocused) { if !isFocused { commit() } }
      .onDisappear(perform: commit)
    if let problem { Text(problem).foregroundStyle(.red) }
  }

  private func commit() {
    guard let text = typed else { return }
    Task {
      problem = await write(text)
      if problem == nil, typed == text { typed = nil }
    }
  }
}
