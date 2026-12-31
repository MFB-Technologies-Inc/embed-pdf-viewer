// Draw one text box and keep the draft with its document.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// snippet.write
enum EditError: Error { case changed, reviewAnswer }

@MainActor @Observable
final class TextEdit {
  let session: PDFReaderModel.Session
  let page: PageRef
  let item: FormFillItem
  private(set) var text: String
  private var accepted: String
  var hasChanges: Bool { text != accepted }
  private(set) var needsReview = false
  private(set) var writing = false

  init?(session: PDFReaderModel.Session, page: PageRef, item: FormFillItem) {
    guard case let .text(value, _, _, _, _) = item.control, item.yours,
      item.annotationRef != nil, item.purpose != "date-signed" else { return nil }
    self.session = session
    self.page = page
    self.item = item
    self.text = value
    self.accepted = value
  }

  func write() async throws {
    guard !writing else { throw EditError.changed }
    guard !needsReview else { throw EditError.reviewAnswer }
    guard hasChanges else { return }
    writing = true
    defer { writing = false }
    do {
      let answer = text
      let form = try await session.viewer.form(for: session.document)
      try await form.refresh()
      guard try await form.status() == .ready, try await form.layerMode() == .fill,
        try await form.widgets(on: page).contains(item), text == answer
      else { throw EditError.changed }
      try Task.checkCancellation()
      let result = try await form.setValue(
        .value(value: answer.isEmpty ? nil : answer), for: item.fieldRef)
      try Task.checkCancellation()
      guard result.status != .rejected, try await form.status() == .ready,
        let current = try await form.field(item.fieldRef),
        case let .text(stored, _, _, _, _, _) = current.detail,
        stored == answer, text == answer else { throw EditError.reviewAnswer }
      try Task.checkCancellation()
      accepted = answer
    } catch {
      needsReview = true
      throw error
    }
  }

  var binding: Binding<String> {
    Binding(get: { self.text }, set: { self.text = $0 })
  }
}
// snippet.end

// snippet.control
extension TextEdit {
  func control(
    on visible: StageVisiblePage, info: PageInfo, focused: FocusState<Bool>.Binding,
    reportFocus: @escaping (Bool) -> Void
  ) -> some View {
    OwnTextField(item: item, page: visible, info: info, focused: focused, text: binding)
      .onChange(of: focused.wrappedValue) { _, active in reportFocus(active) }
  }
}

struct OwnTextField: View {
  struct Look: Decodable {
    var fontSize: Double?
    var textAlign: String?
  }

  let item: FormFillItem
  let page: StageVisiblePage
  let info: PageInfo
  let focused: FocusState<Bool>.Binding
  @Binding var text: String

  @Environment(\.layoutDirection) private var direction

  private func alignment(_ value: String?) -> TextAlignment {
    switch value {
    case "center": return .center
    case "right": return direction == .rightToLeft ? .leading : .trailing
    default: return direction == .rightToLeft ? .trailing : .leading
    }
  }

  var body: some View {
    let box = page.localRect(item.bounds, info: info)
    let unit = Rect(x: 0, y: 0, width: 1, height: 1)
    let scale = page.localRect(unit, info: info).width
    let look = try? JSONDecoder().decode(Look.self, from: Data(item.lookJson.utf8))
    let size = look?.fontSize.flatMap { $0 > 0 ? $0 : nil } ?? 12
    let prompt = item.placeholder.map { Text($0) }
    if case let .text(_, multiline, password, _, _) = item.control {
      Group {
        if password {
          SecureField(item.label, text: $text, prompt: prompt)
        } else {
          TextField(item.label, text: $text, prompt: prompt, axis: multiline ? .vertical : .horizontal)
        }
      }
      .focused(focused)
      .onSubmit { if !multiline { focused.wrappedValue = false } }
      .textFieldStyle(.plain)
      .font(.system(size: size * scale))
      .multilineTextAlignment(alignment(look?.textAlign))
      .padding(.horizontal, 2 * scale)
      .frame(width: item.frame.width * scale, height: item.frame.height * scale)
      .foregroundStyle(.black)
      .background(.white)
      .border(focused.wrappedValue ? Color.accentColor : .clear)
      .disabled(!item.yours || item.purpose == "date-signed")
      .accessibilityHint([item.required ? "Required" : nil, item.hint].compactMap { $0 }.joined(separator: ". "))
      .rotationEffect(.degrees(item.rotation + page.transform.rotation))
      .position(x: box.midX, y: box.midY)
    }
  }
}
// snippet.end
