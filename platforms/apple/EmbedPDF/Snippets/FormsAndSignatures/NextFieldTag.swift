// Put a small button beside the first missing text field on its page.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// snippet.next
struct NextFieldTag: View {
  let page: StageVisiblePage
  let session: PDFReaderModel.Session
  let missing: FormField
  @State private var requested: FormFillItem?
  @State private var failed = false

  var body: some View {
    if let layer = session.form, layer.mode == .fill, let info = session.pageInfo(for: page),
      let item = layer.items(on: page.page).first(where: matches)
    {
      let box = page.localRect(item.bounds, info: info)
      Button(failed ? "Retry" : "Next") { requested = item }
        .focusable(false)
        .disabled(requested != nil)
        .buttonStyle(.borderedProminent)
        .fixedSize()
        .position(x: box.minX - 32, y: box.midY)
        .task(id: requested) {
          guard let request = requested else { return }
          defer { requested = nil }
          do {
            let form = try await session.viewer.form(for: session.document)
            guard try await form.status() == .ready,
              try await form.validate().missing.first == missing,
              layer.items(on: page.page).contains(request), layer.mode == .fill
            else { failed = true; return }
            try Task.checkCancellation()
            let accepted = await layer.focus(request)
            if !Task.isCancelled { failed = !accepted }
          } catch {
            if !Task.isCancelled { failed = true }
          }
        }
    }
  }

  private func matches(_ item: FormFillItem) -> Bool {
    guard case .text = item.control else { return false }
    return item.fieldRef == missing.fieldRef && item.yours && item.empty && item.annotationRef != nil
      && item.purpose != "date-signed"
  }
}
// snippet.end
