// Offer a day beside an empty delivery date. The document owner keeps the proposed value.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// snippet.overlay
struct DeliveryOverlay: View {
  let page: StageVisiblePage
  let session: PDFReaderModel.Session
  let delivery: FormField
  let zone: TimeZone
  @Binding var day: Date
  let propose: (DeliveryProposal) -> Void

  var body: some View {
    if let layer = session.form, layer.mode == .fill, let info = session.pageInfo(for: page) {
      ForEach(layer.items(on: page.page), id: \.annotObjectNumber) { item in
        let box = page.localRect(item.bounds, info: info)
        if item.required, item.empty, item.yours, item.purpose != "date-signed" {
          Text("Required")
            .font(.caption2).padding(.horizontal, 4)
            .background(.yellow, in: .capsule)
            .position(x: box.maxX, y: box.minY)
            .allowsHitTesting(false)
        }
        if item.fieldRef == delivery.fieldRef, item.format == .date(pattern: "dd/mm/yyyy"),
          case .text = item.control, item.purpose != "date-signed", item.empty, item.yours,
          let widget = item.annotationRef, layer.draft(for: item) == nil,
          layer.committedText(for: item) == nil
        {
          DayPicker(focused: layer.focusedWidget == widget, zone: zone, day: $day) { date in
            propose(DeliveryProposal(session: session, page: page.page, box: item,
              text: deliveryText(date, in: zone)))
          }
          .id(widget)
          .id(session.document.id)
          .id(ObjectIdentifier(session.viewer))
          .position(x: box.midX, y: box.maxY + 24)
        }
      }
    }
  }
}

private struct DayPicker: View {
  let focused: Bool
  let zone: TimeZone
  @Binding var day: Date
  let picked: (Date) -> Void
  @State private var open = false

  var body: some View {
    Group {
      if open {
        HStack {
          DatePicker("Delivery date", selection: $day, displayedComponents: .date)
            .environment(\.timeZone, zone)
            .environment(\.calendar, Calendar(identifier: .gregorian))
          Button("Set") {
            open = false
            picked(day)
          }
          .focusable(false)
          Button("Close") { open = false }
            .focusable(false)
        }
        .padding(4)
        .background(.regularMaterial, in: .rect(cornerRadius: 8))
        .fixedSize()
      } else {
        Color.clear.frame(width: 1, height: 1).allowsHitTesting(false)
      }
    }
    .onChange(of: focused, initial: true) { if focused { open = true } }
  }
}
// snippet.end

// snippet.pattern
func deliveryText(_ date: Date, in zone: TimeZone) -> String {
  let formatter = DateFormatter()
  formatter.locale = Locale(identifier: "en_US_POSIX")
  formatter.calendar = Calendar(identifier: .gregorian)
  formatter.timeZone = zone
  formatter.dateFormat = "dd/MM/yyyy"
  return formatter.string(from: date)
}
// snippet.end

// snippet.commit
enum DeliveryError: Error { case changed, review }

@MainActor
final class DeliveryProposal {
  let session: PDFReaderModel.Session
  let page: PageRef
  let box: FormFillItem
  let text: String
  private var started = false

  init(session: PDFReaderModel.Session, page: PageRef, box: FormFillItem, text: String) {
    self.session = session
    self.page = page
    self.box = box
    self.text = text
  }

  func apply() async throws {
    guard !started else { throw DeliveryError.review }
    started = true
    guard let layer = session.form else { throw DeliveryError.changed }
    let form = try await session.viewer.form(for: session.document)
    try await form.refresh()
    guard try await form.status() == .ready, try await form.layerMode() == .fill,
      try await form.widgets(on: page).contains(box), layer.items(on: page).contains(box),
      layer.mode == .fill, box.yours, box.empty, box.purpose != "date-signed",
      box.format == .date(pattern: "dd/mm/yyyy"), case .text = box.control,
      layer.draft(for: box) == nil, layer.committedText(for: box) == nil
    else { throw DeliveryError.changed }
    try Task.checkCancellation()
    await layer.commitText(text, for: box)
    try Task.checkCancellation()
    guard layer.error == nil, layer.lastRejection == nil, layer.draft(for: box) == nil,
      try await form.status() == .ready, try await form.value(of: box.fieldRef) == .value(value: text)
    else { throw DeliveryError.review }
  }
}
// snippet.end
