// Draw a form's text fields with a control of your own, and leave the other fields as the page shows them.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// snippet.control
struct ReaderWithOwnFields: View {
  let data: Data
  // The form plugin without `.forms`, which would add the built-in `FormLayer`.
  @State private var reader = PDFReaderModel(configure: { $0.form(FormConfig()) })
  @State private var cursor = CursorMoves()

  var body: some View {
    PDFReaderView(model: reader) { page, session in
      OwnTextFields(page: page, session: session, cursor: cursor)
    }
      .task { await reader.open(data) }
  }
}

/// Tells the form where the cursor is, one move at a time. Every page's fields share it, because the
/// form has to hear that a field was left before it hears which one was entered.
@MainActor
final class CursorMoves {
  private var current: (widget: AnnotationRef, leave: () async -> Void)?
  private var last: Task<Void, Never>?

  func entered(_ widget: AnnotationRef, tell: @escaping () async -> Void, leave: @escaping () async -> Void) {
    // SwiftUI can report the field that was entered first.
    if let current, current.widget != widget { left(current.widget) }
    current = (widget, leave)
    inOrder(tell)
  }

  func left(_ widget: AnnotationRef) {
    guard let current, current.widget == widget else { return }
    self.current = nil
    inOrder(current.leave)
  }

  private func inOrder(_ work: @escaping () async -> Void) {
    last = Task { [last] in
      await last?.value
      await work()
    }
  }
}

/// The text fields of one page.
struct OwnTextFields: View {
  let page: StageVisiblePage
  let session: PDFReaderModel.Session
  let cursor: CursorMoves
  @State private var form: FormCapability?
  @State private var items: [FormFillItem] = []
  @State private var mode: FormLayerMode = .fill

  var body: some View {
    ZStack {
      if let form, let info = session.pageInfo(for: page), mode != .design {
        let scale = page.localRect(Rect(x: 0, y: 0, width: 1, height: 1), info: info).width
        ForEach(items.filter(isText), id: \.annotObjectNumber) { item in
          let box = page.localRect(item.bounds, info: info)
          OwnTextField(item: item, form: form, cursor: cursor, scale: scale)
            // Laid out as the box is before its turn, then turned with it and with the page.
            .frame(width: item.frame.width * scale, height: item.frame.height * scale)
            .rotationEffect(.degrees(item.rotation + page.transform.rotation))
            .position(x: box.midX, y: box.midY)
        }
      }
    }
    // Under `.show`, a pen has to reach the page through the fields.
    .allowsHitTesting(mode == .fill)
    .task(id: page.page) { await follow() }
    .task(id: session.tools?.activeToolID) {
      guard let form = try? await session.viewer.form(for: session.document) else { return }
      mode = (try? await form.layerMode()) ?? .show
    }
  }

  private func follow() async {
    guard let form = try? await session.viewer.form(for: session.document) else { return }
    self.form = form
    let events = form.events
    items = (try? await form.widgets(on: page.page)) ?? []
    for await event in events {
      switch event {
      case .valueChanged, .resynced, .fieldCreated, .fieldUpdated, .fieldDeleted, .groupsChanged:
        items = (try? await form.widgets(on: page.page)) ?? []
      default: break
      }
    }
  }

  private func isText(_ item: FormFillItem) -> Bool {
    if case .text = item.control { true } else { false }
  }
}

private struct OwnTextField: View {
  /// The members of `lookJson` this control uses.
  private struct Look: Decodable {
    var fontSize: Double?
    var textAlign: String?
  }

  let item: FormFillItem
  let form: FormCapability
  let cursor: CursorMoves
  let scale: CGFloat
  @State private var typed = ""
  /// The value the form has.
  @State private var written = ""
  @State private var isRefused = false
  @FocusState private var isFocused: Bool

  var body: some View {
    let look = (try? JSONDecoder().decode(Look.self, from: Data(item.lookJson.utf8))) ?? Look()
    let prompt = item.placeholder.map { Text($0) }
    Group {
      if case .text(_, _, true, _, _) = item.control {
        SecureField(item.label, text: $typed, prompt: prompt)
      } else if case .text(_, true, _, _, _) = item.control {
        TextField(item.label, text: $typed, prompt: prompt, axis: .vertical)
      } else {
        TextField(item.label, text: $typed, prompt: prompt)
      }
    }
    .textFieldStyle(.plain)
    // A size of 0 means the text fits itself to the box.
    .font(.system(size: (look.fontSize.flatMap { $0 > 0 ? $0 : nil } ?? 12) * scale))
    .multilineTextAlignment(look.textAlign == "center" ? .center : look.textAlign == "right" ? .trailing : .leading)
    .padding(.horizontal, 2 * scale)
    .frame(maxWidth: .infinity, maxHeight: .infinity)
    // Opaque, since the page image shows the field too, and white in dark mode, as the paper is.
    .foregroundStyle(.black)
    .background(.white)
    .border(isRefused ? Color.red : .accentColor)
    .disabled(item.disabled)
    .accessibilityHint([item.required ? "Required" : nil, item.hint].compactMap { $0 }.joined(separator: ". "))
    .focused($isFocused)
    .onSubmit { Task { await write() } }
    .onChange(of: isFocused) { _, entered in
      guard let widget = item.annotationRef else { return }
      guard entered else { return cursor.left(widget) }
      cursor.entered(
        widget, tell: { try? await form.notifyWidgetEvent(item.fieldRef, widget: widget, event: .focus) },
        leave: {
          // Write first, so an action on leaving the field sees the new value.
          await write()
          try? await form.notifyWidgetEvent(item.fieldRef, widget: widget, event: .blur)
        })
    }
    // Another box of the field, a script or an undo can change the value.
    .onChange(of: stored, initial: true) {
      written = stored
      if !isFocused { typed = stored }
    }
    .task(id: item.annotationRef) { await joinTabOrder() }
  }

  private var stored: String {
    if case let .text(value, _, _, _, _) = item.control { value } else { "" }
  }

  private func write() async {
    guard typed != written else { return }
    do {
      let result = try await form.setValue(.value(value: typed.isEmpty ? nil : typed), for: item.fieldRef)
      isRefused = result.status == .rejected
      // The form may have cut or changed the text. A refused one stays, to be corrected.
      if !isRefused, case let .text(value, _, _, _, _, _) = result.field.detail {
        typed = value
        // Now, and not once `items` is read again: leaving the box would write the same text a second time.
        written = value
      }
    } catch {
      isRefused = true
    }
  }

  /// Lets `focusNext(_:)` put the cursor here for as long as the control is on screen.
  private func joinTabOrder() async {
    guard let widget = item.annotationRef else { return }
    let focus = $isFocused
    let target = CursorTarget { focus.wrappedValue = true }
    guard let registration = try? await form.attachFocusTarget(widget, target: target) else { return }
    // SwiftUI cancels the task when the control goes away.
    while !Task.isCancelled { try? await Task.sleep(for: .seconds(3600)) }
    registration.unregister()
  }
}

/// The form calls it on its own thread.
private final class CursorTarget: FormFocusTarget {
  private let moveCursor: @MainActor @Sendable () -> Void

  init(moveCursor: @escaping @MainActor @Sendable () -> Void) { self.moveCursor = moveCursor }

  func focus(select: Bool) -> Bool {
    let moveCursor = moveCursor
    Task { @MainActor in moveCursor() }
    return true
  }
}
// snippet.end
