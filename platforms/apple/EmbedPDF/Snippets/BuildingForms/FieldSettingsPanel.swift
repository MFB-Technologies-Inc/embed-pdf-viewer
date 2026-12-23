// Build a settings panel for the selected field from the form's own description of it.

import EmbedPDF
import Foundation
import SwiftUI

struct FieldSettingsPanel: View {
  let form: FormCapability
  let field: FormFieldRef
  @State private var properties: [FormSettingProperty] = []
  @State private var values: [String: Any] = [:]
  /// The settings with typed text that isn't written yet, or was refused.
  @State private var edited: Set<String> = []
  /// The field `values` belongs to.
  @State private var shown: FormFieldRef?
  @State private var problem: String?
  @FocusState private var focused: String?

  var body: some View {
    Form {
      ForEach(properties, id: \.key) { property in
        switch property.control {
        case .flag:
          Toggle(
            property.label,
            isOn: Binding(
              get: { values[property.key] as? Bool ?? false },
              set: { on in Task { await write(property.key, on, to: field) } }))
        case .text:
          TextField(
            property.label,
            text: Binding(
              get: { values[property.key] as? String ?? "" },
              set: {
                values[property.key] = $0
                edited.insert(property.key)
              }))
            .focused($focused, equals: property.key)
            .onSubmit { writeEdited(to: field) }
        default:
          // `.number`, `.options`, `.choice`, `.choices`, `.assignment` and `.format`.
          LabeledContent(property.label, value: "Not shown here")
        }
      }
      if let problem { Text(problem).foregroundStyle(.red) }
    }
    // Typed text is written when the cursor leaves its box, and when the panel moves on or closes.
    .onChange(of: focused) { writeEdited(to: field) }
    .onChange(of: field) { old, _ in writeEdited(to: old) }
    .onDisappear { writeEdited(to: field) }
    .task(id: field) {
      shown = field
      await load(field)
    }
  }

  private func load(_ field: FormFieldRef) async {
    guard let settings = try? await form.fieldSettings(field), shown == field else { return }
    let json = try? JSONSerialization.jsonObject(with: Data(settings.valuesJson.utf8))
    // Text the person is still working on stays.
    let typed = values.filter { edited.contains($0.key) }
    values = (json as? [String: Any] ?? [:]).merging(typed) { _, typed in typed }
    properties = settings.properties
  }

  private func writeEdited(to field: FormFieldRef) {
    let changes = values.filter { edited.contains($0.key) }
    edited = []
    guard !changes.isEmpty else { return }
    Task { for (key, value) in changes { await write(key, value, to: field) } }
  }

  private func write(_ key: String, _ value: Any?, to field: FormFieldRef) async {
    // An empty text clears the setting; a name can't be cleared, so the form refuses that one.
    let member: Any = (value as? String)?.isEmpty == true ? NSNull() : value ?? NSNull()
    do {
      let patch = try JSONSerialization.data(withJSONObject: [key: member])
      _ = try await form.update(field, patchJSON: String(decoding: patch, as: UTF8.self))
      problem = nil
    } catch {
      problem = (error as? PDFError)?.detail ?? error.localizedDescription
      // Refused text stays in its box, to be corrected.
      if value is String, shown == field { edited.insert(key) }
    }
    await load(field)
  }
}
