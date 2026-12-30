// Let the form's Tab order reach a text control the app draws itself.

import EmbedPDF

// snippet.target
/// Moves the app's cursor when the form asks. The form calls it on its own thread.
final class ControlTarget: FormFocusTarget {
  private let moveCursor: @MainActor @Sendable () -> Void

  init(moveCursor: @escaping @MainActor @Sendable () -> Void) {
    self.moveCursor = moveCursor
  }

  func focus(select: Bool) -> Bool {
    let moveCursor = moveCursor
    Task { @MainActor in moveCursor() }
    return true
  }
}

func mount(
  _ item: FormFillItem, in form: FormCapability, moveCursor: @escaping @MainActor @Sendable () -> Void
) async throws -> Registration? {
  guard let widget = item.annotationRef else { return nil }
  // Keep the registration while the control is on screen, then call its `unregister()`.
  return try await form.attachFocusTarget(widget, target: ControlTarget(moveCursor: moveCursor))
}

/// Call it once for each move of the cursor, so `focusNext(_:)` knows where to go on from. The control
/// it left comes first, and `nil` stands for no control. Wait for one call before you make the next.
func cursorMoved(
  from left: FormFillItem?, to entered: FormFillItem?, in form: FormCapability
) async throws {
  if let left, let widget = left.annotationRef {
    try await form.notifyWidgetEvent(left.fieldRef, widget: widget, event: .blur)
  }
  if let entered, let widget = entered.annotationRef {
    try await form.notifyWidgetEvent(entered.fieldRef, widget: widget, event: .focus)
  }
}
// snippet.end
