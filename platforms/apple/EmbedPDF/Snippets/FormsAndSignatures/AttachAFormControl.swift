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

/// Call it as the control gains and loses the cursor, so `focusNext(_:)` knows where to go on from.
func cursorMoved(_ item: FormFillItem, focused: Bool, in form: FormCapability) async throws {
  guard let widget = item.annotationRef else { return }
  try await form.notifyWidgetEvent(item.fieldRef, widget: widget, event: focused ? .focus : .blur)
}
// snippet.end
