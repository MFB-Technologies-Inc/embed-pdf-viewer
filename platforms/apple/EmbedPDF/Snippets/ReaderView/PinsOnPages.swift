// Draw pins of your own at fixed places on the pages.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct Pin: Identifiable {
  let id: UUID
  let page: PageRef
  /// In page points, from the top left of the page before its turn.
  let point: Point
}

struct PinnedReader: View {
  let model: PDFReaderModel
  let pins: [Pin]

  var body: some View {
    PDFReaderView(model: model) { page, session in
      ZStack(alignment: .topLeading) {
        Color.clear
        if let info = session.pageInfo(for: page) {
          ForEach(pins.filter { $0.page == page.page }) { pin in
            let spot = page.localRect(Rect(x: pin.point.x, y: pin.point.y, width: 0, height: 0), info: info)
            Image(systemName: "mappin")
              .foregroundStyle(.red)
              // The same size at every zoom, and upright on a turned page.
              .position(x: spot.minX, y: spot.minY)
          }
        }
      }
      .allowsHitTesting(false)
    }
  }
}
