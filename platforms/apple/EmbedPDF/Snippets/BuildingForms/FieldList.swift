// List the document's fields by page, and take the designer to the one they tap.

import EmbedPDF
import EmbedPDFModels
import SwiftUI

// snippet.list
/// Beside the reader, in design mode. A field with boxes on two pages is listed on both.
struct FieldList: View {
  let session: PDFReaderModel.Session
  var body: some View {
    DocumentFields(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct DocumentFields: View {
  let session: PDFReaderModel.Session
  @State private var problem: String?
  @State private var requested: AnnotationRef?
  @State private var pages: [(number: Int, boxes: [Box])] = []

  struct Box: Identifiable {
    let name: String
    let widget: AnnotationRef
    var id: AnnotationRef { widget }
  }

  var body: some View {
    List {
      if let problem { Text(problem).foregroundStyle(.red) }
      ForEach(pages, id: \.number) { page in
        Section("Page \(page.number)") {
          ForEach(page.boxes) { box in
            Button(box.name) { requested = box.widget }
              .disabled(requested != nil || session.form?.mode != .design)
          }
        }
      }
    }
    .task(id: session.document.id) {
      do { try await follow() }
      catch {
        guard !Task.isCancelled else { return }
        pages = []
        problem = error.localizedDescription
      }
    }
    .task(id: requested) { [request = requested] in
      guard let widget = request, !Task.isCancelled else { return }
      problem = nil
      do { try await show(widget) }
      catch { if !Task.isCancelled { problem = error.localizedDescription } }
      if !Task.isCancelled { requested = nil }
    }
    .onDisappear { requested = nil }
  }

  private func follow() async throws {
    let form = try await session.viewer.form(for: session.document)
    let annotations = try await session.viewer.annotations(for: session.document)
    // Unlike the form's events, this also reports an undone delete.
    let changes = annotations.drafts.overlayChanges
    try await load(form)
    for await _ in changes { try await load(form) }
  }

  private func load(_ form: FormCapability) async throws {
    let boxes = try await form.fields().flatMap { field in
      field.widgets.map { (field.name, $0.page, $0.annotationRef) }
    }
    let current = try await session.viewer.pages(of: session.document)
    try Task.checkCancellation()
    pages = current.enumerated().compactMap { index, info in
      let here = boxes.compactMap { name, page, widget in
        page == info.page ? widget.map { Box(name: name, widget: $0) } : nil
      }
      return here.isEmpty ? nil : (index + 1, here)
    }
  }

  private func show(_ widget: AnnotationRef) async throws {
    let form = try await session.viewer.form(for: session.document)
    let annotations = try await session.viewer.annotations(for: session.document)
    guard try await form.isDesigning() else {
      throw PDFError(.invalidInput, detail: "Enter design mode first.")
    }
    try Task.checkCancellation()
    try await annotations.selection.select([widget])
    guard try await annotations.selected().contains(where: { $0.annotationRef == widget }),
      let anchor = try await form.widgetAnchor(widget)
    else { throw PDFError(.operationFailed, detail: "Couldn't select and locate the box.") }
    let stage = try await session.viewer.stage(for: session.document)
    try Task.checkCancellation()
    try await stage.reveal(anchor.page, options: StageRevealOptions(rect: anchor.bounds))
  }
}
// snippet.end
