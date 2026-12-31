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
  let edits: PropertyEdits
  private var metadata: MetadataCapability { edits.metadata }
  @Environment(\.locale) private var locale
  @State private var original: DocumentMetadata?
  @State private var title = ""
  @State private var author = ""
  @State private var subject = ""
  @State private var keywords = ""
  @State private var modified: String?
  @State private var editable = false
  @State private var source: MetadataCapability?
  @State private var failure: String?

  var body: some View {
    Form {
      if let message = failure ?? edits.result { Text(message) }
      if let old = original {
        Section("Properties") {
          TextField("Title", text: $title, prompt: Text(old.title == nil ? "Not set" : "Empty"))
          TextField("Author", text: $author, prompt: Text(old.author == nil ? "Not set" : "Empty"))
          TextField("Subject", text: $subject, prompt: Text(old.subject == nil ? "Not set" : "Empty"))
          TextField("Keywords", text: $keywords, prompt: Text(old.keywords == nil ? "Not set" : "Empty"))
          LabeledContent("Creator", value: old.creator ?? "Not set")
          LabeledContent("Producer", value: old.producer ?? "Not set")
          LabeledContent("Trapped", value: String(describing: old.trapped))
          LabeledContent("Created", value: display(old.createdAt))
          LabeledContent("Modified", value: display(modified ?? old.modifiedAt))
          Button("Set modified date to now") { modified = Date.now.formatted(.iso8601) }
        }
        let changes = pendingChanges(from: old)
        if !changes.isEmpty {
          Section("Changes") {
            ForEach(changes, id: \.self) { Text($0) }
            Button("Apply") {
              guard let source, edits.operation == nil else { return }
              apply(to: old, in: source)
            }
          }
        }
      }
    }
    .disabled(!editable || edits.operation != nil)
    .task {
      await edits.operation?.value
      guard !Task.isCancelled else { return }
      guard original == nil else { return }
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
        load(fields)
        source = metadata
        editable = allowed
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
    original = fields
    title = fields.title ?? ""
    author = fields.author ?? ""
    subject = fields.subject ?? ""
    keywords = fields.keywords ?? ""
    modified = nil
    failure = nil
  }

  private func pendingChanges(from old: DocumentMetadata) -> [String] {
    var result: [String] = []
    func record(_ label: String, _ value: String, _ previous: String?) {
      if value != (previous ?? "") { result.append(value.isEmpty ? "Clear \(label)" : "Set \(label)") }
    }
    record("title", title, old.title)
    record("author", author, old.author)
    record("subject", subject, old.subject)
    record("keywords", keywords, old.keywords)
    if modified != nil { result.append("Set modified date") }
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
      title: value(.title, title, old.title), author: value(.author, author, old.author),
      subject: value(.subject, subject, old.subject),
      keywords: value(.keywords, keywords, old.keywords), modifiedAt: modified, clear: clear)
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
