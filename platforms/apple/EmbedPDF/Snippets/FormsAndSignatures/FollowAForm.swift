// Save as people type, and take them to the first required field that is empty.

import EmbedPDF
import EmbedPDFModels
import Foundation

// snippet.autosave
func autosave(_ form: FormCapability, store: @Sendable (String) async -> Void) async {
  for await event in form.events {
    switch event {
    case .valueChanged, .resynced:
      // Doesn't say which box is checked in a checkbox field with several.
      if let values = try? await form.exportValues() { await store(values) }
    case let .validationRejected(field, messages):
      // For a log. With JavaScript on, these aren't reasons to show to people.
      print("refused:", field.name, messages)
    default: break
    }
  }
}
// snippet.end

// snippet.goToMissing
/// `false` when no box holds refused text and no required field is empty. That doesn't mean every answer
/// got in.
@MainActor
func goToFirstMissing(in session: PDFReaderModel.Session) async throws -> Bool {
  let form = try await session.viewer.form(for: session.document)
  if let layer = session.form {
    await layer.commitDrafts()
    // Text a rule refused, or that couldn't be written, goes back into its box while its page is loaded.
    // `session.pages` lacks pages added since the open.
    let boxes = try await session.viewer.pages(of: session.document).flatMap { layer.items(on: $0.page) }
    if let box = boxes.first(where: { layer.draft(for: $0) != nil }) {
      _ = try await form.focus(box.fieldRef)
      return true
    }
  }
  guard let field = try await form.validate().missing.first else { return false }
  // A checkbox or a list takes no cursor in the built-in layer, so bring the box into view first.
  if let widget = field.widgets.first?.annotationRef,
    let anchor = try await form.widgetAnchor(widget)
  {
    let stage = try await session.viewer.stage(for: session.document)
    try await stage.reveal(anchor.page, options: StageRevealOptions(rect: anchor.bounds))
  }
  _ = try await form.focus(field.fieldRef)
  return true
}
// snippet.end
