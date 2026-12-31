// Build a settings panel for the selected field from the form's own description of it.

import EmbedPDF
import Foundation
import SwiftUI

// snippet.owner
/// Keep one of these alongside the reader for each open session.
@MainActor @Observable
final class DocumentSettings {
  var edit: FieldEdit?

  func canClose() async -> Bool {
    await edit?.waitForSubmission()
    return edit == nil || edit?.completed == true
  }
}
// snippet.end

@MainActor @Observable
final class FieldEdit: Identifiable {
  let form: FormCapability
  let field: FormFieldRef
  var text: [String: String] = [:]
  var flags: [String: Bool] = [:]
  private(set) var properties: [FormSettingProperty] = []
  private(set) var values: [String: Any] = [:]
  private(set) var problem: String?
  private(set) var completed = false
  private var pending: [String: Any]?
  var needsVerification: Bool { pending != nil }

  init(form: FormCapability, field: FormFieldRef) {
    self.form = form
    self.field = field
  }

// snippet.submission
  private(set) var applying = false
  @ObservationIgnored private var submission: Task<Void, Never>?

  func submit(_ operation: @escaping @MainActor () async throws -> Void) {
    guard !applying, !completed else { return }
    applying = true
    problem = nil
    submission = Task { @MainActor in
      defer {
        applying = false
        submission = nil
      }
      do { try await operation() }
      catch { problem = error.localizedDescription }
    }
  }

  func waitForSubmission() async {
    await submission?.value
  }
// snippet.end

  func load() async throws {
    guard try await form.status() == .ready else {
      throw PDFError(.operationFailed, detail: "The form isn't ready. Try again.")
    }
    guard let settings = try await form.fieldSettings(field) else {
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

  var missingText: [String] {
    text.keys.filter { key in !properties.contains { $0.key == key && $0.control == .text } }.sorted()
  }

  var missingFlags: [String] {
    flags.keys.filter { key in !properties.contains { $0.key == key && $0.control == .flag } }.sorted()
  }

  private func makePatch() throws -> [String: Any] {
    var patch: [String: Any] = flags
    for property in properties {
      guard let text = text[property.key] else { continue }
      let value = property.trimmed == true
        ? text.trimmingCharacters(in: .whitespacesAndNewlines) : text
      if let limit = property.maxLength, value.utf16.count > Int(limit) {
        throw PDFError(.invalidInput, detail: "Use at most \(limit) UTF-16 code units for \(property.label).")
      }
      if property.key == "name", value.isEmpty {
        throw PDFError(.invalidInput, detail: "Enter a field name.")
      }
      patch[property.key] = value.isEmpty ? NSNull() : value
    }
    return patch
  }

  func apply() async throws {
    if pending == nil {
      try await load()
      guard missingText.isEmpty, missingFlags.isEmpty else { return }
      let patch = try makePatch()
      let data = try JSONSerialization.data(withJSONObject: patch)
      pending = patch
      do {
        _ = try await form.update(field, patchJSON: String(decoding: data, as: UTF8.self))
      } catch {
        if error.code == .operationCancelled {
          problem = "The update may have reached the PDF. Check the field before retrying."
          return
        }
        pending = nil
        if error.code == .notFound {
          properties = []
          values = [:]
        }
        throw error
      }
    }

    guard let pending else { return }
    do {
      try await form.refresh()
      try await load()
    } catch {
      problem = "Couldn't verify the update. \(error.localizedDescription)"
      return
    }
    guard missingText.isEmpty, missingFlags.isEmpty else { return }
    self.pending = nil
    for (key, expected) in pending {
      let actual = values[key] as? NSObject
      // Cleared tooltips and text defaults read back as empty strings.
      if expected is NSNull, actual?.isEqual("") == true { continue }
      guard actual?.isEqual(expected) == true else {
        problem = "Check \(key). The field returned a different value."
        return
      }
    }
    completed = true
  }
}

struct FieldSettingsPanel: View {
  let edit: FieldEdit
  let finish: () -> Void

// snippet.actions
  @Environment(\.dismiss) private var dismiss

  var body: some View {
    Form {
      controls
      unavailableSettings
      if let problem = edit.problem { Text(problem).foregroundStyle(.red) }

      HStack {
        Button("Cancel") {
          guard !edit.applying else { return }
          finish()
        }
        if !edit.needsVerification {
          Button("Reload") {
            edit.submit { [edit] in
              try await edit.form.refresh()
              try await edit.load()
            }
          }
        }
        Button(edit.needsVerification ? "Check again" : "Apply") {
          edit.submit { [edit] in try await edit.apply() }
        }
        .disabled(edit.text.isEmpty && edit.flags.isEmpty)
      }
      .buttonStyle(.borderless)
      .disabled(edit.applying)
      if edit.applying { Button("Hide") { dismiss() } }
    }
    .interactiveDismissDisabled()
    .onAppear {
      if edit.properties.isEmpty && edit.problem == nil && !edit.needsVerification {
        edit.submit { [edit] in try await edit.load() }
      }
    }
    .onChange(of: edit.completed, initial: true) { _, completed in
      if completed { finish() }
    }
  }
// snippet.end

// snippet.controls
  private var controls: some View {
    ForEach(edit.properties, id: \.key) { property in
      let key = property.key
      switch property.control {
      case .flag:
        Toggle(property.label, isOn: Binding(
          get: { edit.flags[key] ?? edit.values[key] as? Bool ?? false },
          set: { if !edit.applying && !edit.needsVerification { edit.flags[key] = $0 } }))
      case .text:
        TextField(property.label, text: Binding(
          get: { edit.text[key] ?? edit.values[key] as? String ?? "" },
          set: { text in
            guard !edit.applying, !edit.needsVerification else { return }
            edit.text[key] = text
          }))
      default:
        LabeledContent(property.label, value: "Not shown here")
      }
    }
    .disabled(edit.applying || edit.needsVerification)
  }
// snippet.end

  @ViewBuilder private var unavailableSettings: some View {
    if !edit.missingText.isEmpty || !edit.missingFlags.isEmpty {
      Text("These settings are unavailable. Restore them and try again, or copy your edits before cancelling.")
      ForEach(edit.missingText, id: \.self) { key in
        LabeledContent(key, value: edit.text[key] ?? "").textSelection(.enabled)
      }
      ForEach(edit.missingFlags, id: \.self) { key in
        LabeledContent(key, value: edit.flags[key] == true ? "On" : "Off")
      }
    }
  }
}
