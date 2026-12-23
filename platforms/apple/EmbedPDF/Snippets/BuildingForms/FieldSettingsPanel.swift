// Build a settings panel for the selected field from the form's own description of it.

import EmbedPDF
import Foundation
import SwiftUI

struct FieldSettingsPanel: View {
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
              set: { on in Task { await write(property.key, on) } }))
        case .text:
          TextField(
            property.label,
            text: Binding(
              get: { values[property.key] as? String ?? "" },
              set: { values[property.key] = $0 }))
            .onSubmit { Task { await write(property.key, values[property.key]) } }
        default:
          // `.number`, `.options`, `.choice`, `.choices`, `.assignment` and `.format`.
          LabeledContent(property.label, value: "Not shown here")
        }
      }
      if let problem { Text(problem).foregroundStyle(.red) }
    }
    .task(id: field) { await load() }
  }

  private func load() async {
    guard let settings = try? await form.fieldSettings(field) else { return }
    let json = try? JSONSerialization.jsonObject(with: Data(settings.valuesJson.utf8))
    values = json as? [String: Any] ?? [:]
    properties = settings.properties
  }

  private func write(_ key: String, _ value: Any?) async {
    // An empty text clears the setting; a name can't be cleared, so the form refuses that one.
    let member: Any = (value as? String)?.isEmpty == true ? NSNull() : value ?? NSNull()
    do {
      let patch = try JSONSerialization.data(withJSONObject: [key: member])
      _ = try await form.update(field, patchJSON: String(decoding: patch, as: UTF8.self))
      problem = nil
    } catch let error as PDFError {
      problem = error.detail
    } catch {
      problem = error.localizedDescription
    }
    await load()
  }
}
