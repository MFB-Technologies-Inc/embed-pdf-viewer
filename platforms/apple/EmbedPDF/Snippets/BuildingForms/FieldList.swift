// List the document's fields by page, and take the designer to the one they tap.

import EmbedPDF
import EmbedPDFModels
import SwiftUI

// snippet.list
private func requireReadableForm(_ form: FormCapability) async throws {
  guard try await form.canRead() else {
    throw PDFError(.permissionDenied, detail: "You can't read this form.")
  }
  if try await form.status() != .ready {
    try Task.checkCancellation()
    try await form.refresh()
  }
  try Task.checkCancellation()
  guard try await form.status() == .ready else {
    throw PDFError(.operationFailed, detail: "Couldn't read the form. Try again.")
  }
}

/// Beside the reader, in design mode. A field with boxes on two pages is listed on both.
struct FieldList: View {
  let session: PDFReaderModel.Session
  var body: some View {
    DocumentFields(session: session).id(ObjectIdentifier(session.reader))
  }
}

private struct DocumentFields: View {
  let session: PDFReaderModel.Session
  @State private var retry = UUID()
  @State private var readError: String?
  @State private var problem: String?

  private struct WidgetRequest: Identifiable {
    let id = UUID()
    let value: AnnotationRef
  }

  @State private var requested: WidgetRequest?
  @State private var pages: [(number: Int, boxes: [Box])] = []

  struct Box: Identifiable {
    let name: String
    let widget: AnnotationRef
    var id: AnnotationRef { widget }
  }

  var body: some View {
    List {
      if let readError {
        Text(readError).foregroundStyle(.red)
        Button("Retry") { retry = UUID() }
      }
      if let problem { Text(problem).foregroundStyle(.red) }
      ForEach(pages, id: \.number) { page in
        Section("Page \(page.number)") {
          ForEach(page.boxes) { box in
            Button(box.name) {
              guard requested == nil else { return }
              requested = WidgetRequest(value: box.widget)
            }
            .disabled(requested != nil || session.form?.mode != .design)
          }
        }
      }
    }
    .task(id: retry) {
      do { try await follow() }
      catch { failedRead(error) }
    }
    .task(id: requested?.id) { [request = requested] in
      guard let request else { return }
      defer {
        if requested?.id == request.id { requested = nil }
      }
      do {
        try Task.checkCancellation()
        problem = nil
        try await show(request.value)
      } catch {
        if !Task.isCancelled { problem = error.localizedDescription }
      }
    }
  }

  private func failedRead(_ error: Error) {
    guard !Task.isCancelled else { return }
    pages = []
    readError = error.localizedDescription
  }

  private func follow() async throws {
    let form = try await session.viewer.form(for: session.document)
    let annotations = try await session.viewer.annotations(for: session.document)
    // Unlike the form's events, this also reports an undone delete.
    let changes = annotations.drafts.overlayChanges
    try await requireReadableForm(form)
    await reload(form)
    for await _ in changes {
      guard !Task.isCancelled else { return }
      await reload(form)
    }
  }

  private func reload(_ form: FormCapability) async {
    do {
      try await load(form)
      try Task.checkCancellation()
      readError = nil
    } catch { failedRead(error) }
  }

  private func load(_ form: FormCapability) async throws {
    guard try await form.status() == .ready else {
      throw PDFError(.operationFailed, detail: "The form isn't ready. Retry the read.")
    }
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
