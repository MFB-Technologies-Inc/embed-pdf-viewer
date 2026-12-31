// Draw one text box and keep the draft with its document.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

enum EditError: Error { case changed, reviewAnswer }

@MainActor @Observable
final class TextEdit {
  let session: PDFReaderModel.Session
  let page: PageRef
  let item: FormFillItem
  private(set) var text: String
  private(set) var writing = false

  init?(session: PDFReaderModel.Session, page: PageRef, item: FormFillItem) {
    guard case let .text(value, _, _, _, _) = item.control, item.yours,
      item.annotationRef != nil, item.purpose != "date-signed" else { return nil }
    self.session = session
    self.page = page
    self.item = item
    self.text = value
  }

  // snippet.write
  func write() async throws {
    guard !writing else { throw EditError.changed }
    writing = true
    defer { writing = false }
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
  }
  // snippet.end

  func control(on visible: StageVisiblePage, info: PageInfo, focused: FocusState<Bool>.Binding)
    -> some View
  {
    OwnTextField(item: item, page: visible, info: info, focused: focused,
      text: Binding(get: { self.text }, set: { self.text = $0 }))
  }
}

// snippet.control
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
      .textFieldStyle(.plain)
      .font(.system(size: size * scale))
      .multilineTextAlignment(look?.textAlign == "center" ? .center : look?.textAlign == "right" ? .trailing : .leading)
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
