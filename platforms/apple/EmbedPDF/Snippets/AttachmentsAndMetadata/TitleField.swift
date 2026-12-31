// Review edits to the standard fields before applying them together.

import EmbedPDF
import SwiftUI

@MainActor @Observable
final class PropertyEdits {
  let viewer: PDFViewer
  let document: DocumentInfo
  let metadata: MetadataCapability
  var operation: Task<Void, Never>?
  var result: String?
  var original: DocumentMetadata?
  var title = ""
  var author = ""
  var subject = ""
  var keywords = ""
  var modified: String?
  var editable = false

  init(viewer: PDFViewer, document: DocumentInfo, metadata: MetadataCapability) {
    self.viewer = viewer
    self.document = document
    self.metadata = metadata
  }
}

struct DocumentProperties: View {
  let edits: PropertyEdits

  var body: some View {
    PropertiesForm(edits: edits).id(ObjectIdentifier(edits))
  }
}

private struct PropertiesForm: View {
  @Bindable var edits: PropertyEdits
  private var metadata: MetadataCapability { edits.metadata }
  @Environment(\.locale) private var locale
  @State private var failure: String?

  var body: some View {
    Form {
      if let message = failure ?? edits.result { Text(message) }
      if let old = edits.original {
        Section("Properties") {
          TextField("Title", text: $edits.title, prompt: Text(old.title == nil ? "Not set" : "Empty"))
          TextField("Author", text: $edits.author, prompt: Text(old.author == nil ? "Not set" : "Empty"))
          TextField("Subject", text: $edits.subject, prompt: Text(old.subject == nil ? "Not set" : "Empty"))
          TextField("Keywords", text: $edits.keywords, prompt: Text(old.keywords == nil ? "Not set" : "Empty"))
          LabeledContent("Creator", value: old.creator ?? "Not set")
          LabeledContent("Producer", value: old.producer ?? "Not set")
          LabeledContent("Trapped", value: String(describing: old.trapped))
          LabeledContent("Created", value: display(old.createdAt))
          LabeledContent("Modified", value: display(edits.modified ?? old.modifiedAt))
          Button("Set modified date to now") { edits.modified = Date.now.formatted(.iso8601) }
        }
        let changes = pendingChanges(from: old)
        if !changes.isEmpty {
          Section("Changes") {
            ForEach(changes, id: \.self) { Text($0) }
            Button("Apply") {
              guard edits.operation == nil else { return }
              apply(to: old, in: metadata)
            }
          }
        }
      }
    }
    .disabled(!edits.editable || edits.operation != nil)
    .task {
      await edits.operation?.value
      guard !Task.isCancelled else { return }
      guard edits.original == nil else { return }
      do {
        try await metadata.ensureLoaded()
        guard try await metadata.status() == .ready, let fields = try await metadata.snapshot()
        else {
          guard !Task.isCancelled else { return }
          failure = "Properties unavailable."
          return
        }
        let allowed = try await metadata.canUpdate()
        guard !Task.isCancelled else { return }
        guard edits.original == nil else { return }
        load(fields)
        edits.editable = allowed
      } catch {
        if !Task.isCancelled { failure = error.localizedDescription }
      }
    }
  }

  private func display(_ text: String?) -> String {
    guard let text else { return "Not set" }
    guard let date = try? Date(text, strategy: .iso8601) else { return text }
    return date.formatted(Date.FormatStyle(date: .abbreviated, time: .shortened).locale(locale))
  }

  private func load(_ fields: DocumentMetadata) {
    edits.original = fields
    edits.title = fields.title ?? ""
    edits.author = fields.author ?? ""
    edits.subject = fields.subject ?? ""
    edits.keywords = fields.keywords ?? ""
    edits.modified = nil
    failure = nil
  }

  private func pendingChanges(from old: DocumentMetadata) -> [String] {
    var result: [String] = []
    func record(_ label: String, _ value: String, _ previous: String?) {
      if value != (previous ?? "") { result.append(value.isEmpty ? "Clear \(label)" : "Set \(label)") }
    }
    record("title", edits.title, old.title)
    record("author", edits.author, old.author)
    record("subject", edits.subject, old.subject)
    record("keywords", edits.keywords, old.keywords)
    if edits.modified != nil { result.append("Set modified date") }
    return result
  }

  private func apply(to old: DocumentMetadata, in metadata: MetadataCapability) {
    var clear: [MetadataField] = []
    func value(_ field: MetadataField, _ text: String, _ previous: String?) -> String? {
      guard text != (previous ?? "") else { return nil }
      if text.isEmpty {
        clear.append(field)
        return nil
      }
      return text
    }
    let patch = MetadataPatch(
      title: value(.title, edits.title, old.title), author: value(.author, edits.author, old.author),
      subject: value(.subject, edits.subject, old.subject),
      keywords: value(.keywords, edits.keywords, old.keywords), modifiedAt: edits.modified, clear: clear)
    failure = nil
    edits.result = nil
    edits.operation = Task { await write(patch, to: old, in: metadata) }
  }

  private func write(_ patch: MetadataPatch, to old: DocumentMetadata, in metadata: MetadataCapability) async {
    defer { edits.operation = nil }
    do {
      guard try await metadata.status() == .ready, try await metadata.snapshot() == old else {
        guard !Task.isCancelled else { return }
        edits.result = "Properties changed. Copy your edits before reloading the form."
        return
      }
      guard try await edits.viewer.hasDocument(id: edits.document.id) else { throw CancellationError() }
      let updated = try await metadata.update(patch)
      try Task.checkCancellation()
      load(updated)
      edits.result = "Properties updated."
    } catch {
      guard !Task.isCancelled else { return }
      edits.result = "Check the document before retrying. \(error.localizedDescription)"
    }
  }
}
