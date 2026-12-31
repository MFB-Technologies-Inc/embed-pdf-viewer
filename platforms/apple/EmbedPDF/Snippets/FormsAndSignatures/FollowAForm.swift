// Request checkpoints and reveal the first missing field.

import EmbedPDF
import EmbedPDFModels

// snippet.autosave
@MainActor
func autosave(
  _ events: AsyncStream<FormEvent>,
  requestCheckpoint: () -> Void,
  requestReview: () -> Void
) async {
  for await event in events {
    guard !Task.isCancelled else { return }
    switch event {
    case .valueChanged, .fieldUpdated, .fieldCreated, .fieldDeleted:
      requestCheckpoint()
    case .resynced:
      requestReview()
    default: break
    }
  }
}
// snippet.end

// snippet.goToMissing
enum FollowError: Error { case unreadable, unavailable }

@MainActor
func goToFirstMissing(in session: PDFReaderModel.Session) async throws -> FormField? {
  let form = try await session.viewer.form(for: session.document)
  guard try await form.status() == .ready else { throw FollowError.unreadable }
  guard let field = try await form.validate().missing.first else { return nil }
  guard let widget = field.widgets.compactMap(\.annotationRef).first,
    let anchor = try await form.widgetAnchor(widget)
  else { throw FollowError.unavailable }

  let stage = try await session.viewer.stage(for: session.document)
  try Task.checkCancellation()
  try await stage.reveal(anchor.page, options: StageRevealOptions(rect: anchor.bounds))
  try Task.checkCancellation()
  if try await !form.focus(field.fieldRef, options: FormFocusOptions(widget: widget)) {
    print("Choose the field on the page:", field.name)
  }
  return field
}
// snippet.end
