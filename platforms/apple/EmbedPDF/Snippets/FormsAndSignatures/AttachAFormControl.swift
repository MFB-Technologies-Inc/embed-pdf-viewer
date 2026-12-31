// Lend one control a focus target until the view task ends.

import EmbedPDF

// snippet.target
final class ControlTarget: FormFocusTarget {
  let request: AsyncStream<Bool>.Continuation

  init(_ request: AsyncStream<Bool>.Continuation) { self.request = request }

  func focus(select: Bool) -> Bool {
    if case .terminated = request.yield(select) { return false }
    return true
  }
}

@MainActor
func mount(
  _ widget: AnnotationRef, in form: FormCapability, moveCursor: (Bool) -> Void
) async throws {
  let (moves, request) = AsyncStream<Bool>.makeStream(bufferingPolicy: .bufferingNewest(1))
  defer { request.finish() }
  try Task.checkCancellation()
  let registration = try await form.attachFocusTarget(widget, target: ControlTarget(request))
  defer { registration.unregister() }
  for await select in moves {
    try Task.checkCancellation()
    moveCursor(select)
  }
}
// snippet.end

enum CursorError: Error { case noWidget }

// snippet.cursor
func cursorMoved(
  from left: FormFillItem?, to entered: FormFillItem?, in form: FormCapability
) async throws {
  try Task.checkCancellation()
  if let left {
    guard let widget = left.annotationRef else { throw CursorError.noWidget }
    try await form.notifyWidgetEvent(left.fieldRef, widget: widget, event: .blur)
  }
  if let entered {
    guard let widget = entered.annotationRef else { throw CursorError.noWidget }
    try await form.notifyWidgetEvent(entered.fieldRef, widget: widget, event: .focus)
  }
}
// snippet.end
