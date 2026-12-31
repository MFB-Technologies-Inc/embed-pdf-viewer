// Build a settings panel for the selected field from the form's own description of it.

import EmbedPDF
import Foundation
import SwiftUI

/// The document owner keeps this edit until Apply succeeds or the user cancels.
@MainActor @Observable
final class FieldEdit: Identifiable {
  let form: FormCapability
  let field: FormFieldRef
  var text: [String: String] = [:]
  var flags: [String: Bool] = [:]
  var applying = false
  var needsVerification = false

  init(form: FormCapability, field: FormFieldRef) {
    self.form = form
    self.field = field
  }
}

struct FieldSettingsPanel: View {
  let edit: FieldEdit
  @Environment(\.dismiss) private var dismiss
  @State private var properties: [FormSettingProperty] = []
  @State private var values: [String: Any] = [:]
  @State private var requested = false
  @State private var problem: String?

  var body: some View {
    let busy = requested || edit.applying
    Form {
      ForEach(properties, id: \.key) { property in
        let key = property.key
        switch property.control {
        case .flag:
          Toggle(property.label, isOn: Binding(
            get: { edit.flags[key] ?? values[key] as? Bool ?? false },
            set: { if !busy && !edit.needsVerification { edit.flags[key] = $0 } }))
        case .text:
          TextField(property.label, text: Binding(
            get: { edit.text[key] ?? values[key] as? String ?? "" },
            set: { text in
              guard !busy, !edit.needsVerification else { return }
              edit.text[key] = text == (values[key] as? String ?? "") ? nil : text
            }))
        default:
          LabeledContent(property.label, value: "Not shown here")
        }
      }
      .disabled(busy || edit.needsVerification)
      if let problem { Text(problem).foregroundStyle(.red) }
      if properties.isEmpty {
        ForEach(edit.text.keys.sorted(), id: \.self) { key in
          LabeledContent(key, value: edit.text[key] ?? "").textSelection(.enabled)
        }
      }
      HStack {
        Button("Cancel") { dismiss() }
        Button(edit.needsVerification ? "Check again" : "Apply") { requested = true }
          .disabled(properties.isEmpty || (edit.text.isEmpty && edit.flags.isEmpty))
      }
      .disabled(busy)
    }
    .interactiveDismissDisabled()
    .task(id: edit.id) {
      do { try await load() }
      catch { if !Task.isCancelled { problem = error.localizedDescription } }
    }
    .onDisappear { requested = false }
    .task(id: requested) { [submit = requested] in
      guard submit, !edit.applying, !Task.isCancelled else { return }
      edit.applying = true
      await apply()
      edit.applying = false
      if !Task.isCancelled { requested = false }
    }
  }

  private func load() async throws {
    let settings = try await edit.form.fieldSettings(edit.field)
    try Task.checkCancellation()
    guard let settings else {
      properties = []
      values = [:]
      throw PDFError(.notFound, detail: "The field no longer exists.")
    }
    let json = try JSONSerialization.jsonObject(with: Data(settings.valuesJson.utf8))
    guard let loaded = json as? [String: Any] else {
      throw PDFError(.invalidInput, detail: "Couldn't read the field settings.")
    }
    values = loaded
    properties = settings.properties
  }

  private func apply() async {
    var patch: [String: Any] = edit.flags
    for property in properties {
      guard let text = edit.text[property.key] else { continue }
      let value = property.trimmed == true
        ? text.trimmingCharacters(in: .whitespacesAndNewlines) : text
      if let limit = property.maxLength, value.utf16.count > Int(limit) {
        problem = "Use at most \(limit) UTF-16 code units for \(property.label)."
        return
      }
      if property.key == "name", value.isEmpty {
        problem = "Enter a field name."
        return
      }
      patch[property.key] = value.isEmpty ? NSNull() : value
    }

    if !edit.needsVerification {
      do {
        let data = try JSONSerialization.data(withJSONObject: patch)
        try Task.checkCancellation()
        edit.needsVerification = true
        _ = try await edit.form.update(edit.field, patchJSON: String(decoding: data, as: UTF8.self))
      } catch {
        guard !Task.isCancelled else { return }
        if let failure = error as? PDFError, failure.code == .notFound {
          properties = []
          values = [:]
        }
        edit.needsVerification = (error as? PDFError)?.code == .operationCancelled
        problem = error.localizedDescription
        return
      }
    }

    do {
      try Task.checkCancellation()
      try await load()
      edit.needsVerification = false
      for (key, expected) in patch {
        let actual = values[key] as? NSObject
        // Cleared tooltips and text defaults read back as empty strings.
        if expected is NSNull, actual?.isEqual("") == true { continue }
        guard actual?.isEqual(expected) == true else {
          problem = "Check \(key). The field returned a different value."
          return
        }
      }
      dismiss()
    } catch {
      guard !Task.isCancelled else { return }
      problem = "Update returned, but the settings couldn't be checked. \(error.localizedDescription)"
    }
  }
}
