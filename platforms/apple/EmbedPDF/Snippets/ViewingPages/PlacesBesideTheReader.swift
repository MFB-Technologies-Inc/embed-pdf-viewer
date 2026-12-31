// A list of places beside the pages that marks the chosen one, and a contents list.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.places
struct Place: Identifiable {
  let id: Int
  let title: String
  let page: PageRef
  /// In page points, from the top left of the page.
  let rect: Rect
}

struct ReaderWithPlaces: View {
  let model: PDFReaderModel
  let places: [Place]

  var body: some View {
    if case let .ready(session) = model.phase {
      PlacesContent(model: model, stage: session.reader.stage, places: places)
        .id(ObjectIdentifier(session.reader))
    } else {
      PDFReaderView(model: model)
    }
  }
}

private struct PlacesContent: View {
  let model: PDFReaderModel
  let stage: StageCapability
  let places: [Place]
  @State private var chosen: Place.ID?

  var body: some View {
    HStack(spacing: 0) {
      List(places) { place in
        Button(place.title) {
          chosen = place.id
          Task { try? await stage.reveal(place.page, options: StageRevealOptions(rect: place.rect)) }
        }
      }
      .frame(width: 220)
      PDFReaderView(model: model) { page, session in
        if let place, place.page == page.page, let info = session.pageInfo(for: page) {
          let frame = page.localRect(place.rect, info: info)
          Rectangle().stroke(.orange, lineWidth: 2)
            .frame(width: frame.width, height: frame.height)
            .position(x: frame.midX, y: frame.midY)
            .allowsHitTesting(false)
        }
      }
    }
  }

  private var place: Place? { places.first { $0.id == chosen } }
}
// snippet.end

// snippet.contents
/// The contents of one known document, which has three pages or more.
struct ContentsList: View {
  let reader: StageReaderModel
  let pages: [PageInfo]

  var body: some View {
    List {
      row("Introduction", .fit(page: pages[0].page))
      // Halfway down the page, at the zoom the reader has.
      row("Method", .xyz(page: pages[1].page, x: 0, y: pages[1].height / 2, zoom: nil))
      row("Figure 1", .fitR(page: pages[2].page, x: 72, y: 120, width: 300, height: 200))
    }
  }

  private func row(_ title: String, _ destination: StagePageDestination) -> some View {
    Button(title) {
      Task { try? await reader.stage.goToDestination(destination) }
    }
  }
}
// snippet.end
