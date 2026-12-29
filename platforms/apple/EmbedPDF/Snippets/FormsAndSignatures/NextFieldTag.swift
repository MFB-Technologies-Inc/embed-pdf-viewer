// A tag on the next required field that's still empty. A tap puts the cursor in it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.next
struct ReaderWithNextTag: View {
  let data: Data
  @State private var reader = PDFReaderModel(features: [.all, .forms])
  @State private var next: FormFieldRef?

  var body: some View {
    // Captured, so that the tag is drawn again when `next` changes.
    PDFReaderView(model: reader) { [next] page, session in
      if let form = session.form, let info = session.pageInfo(for: page),
        let item = form.items(on: page.page).first(where: { $0.fieldRef == next })
      {
        let box = page.localRect(item.bounds, info: info)
        Button("Next") {
          Task { _ = try? await session.viewer.form(for: session.document).focus(item.fieldRef) }
        }
        .buttonStyle(.borderedProminent)
        .fixedSize()
        .position(x: box.minX - 32, y: box.midY)
      }
    }
    .task {
      await reader.open(data)
      guard case let .ready(session) = reader.phase,
        let form = try? await session.viewer.form(for: session.document)
      else { return }
      let events = form.events
      // Before the form is read, nothing is missing.
      try? await form.refresh()
      next = try? await form.validate().missing.first?.fieldRef
      for await event in events {
        switch event {
        case .valueChanged, .resynced: next = try? await form.validate().missing.first?.fieldRef
        default: break
        }
      }
    }
  }
}
// snippet.end
