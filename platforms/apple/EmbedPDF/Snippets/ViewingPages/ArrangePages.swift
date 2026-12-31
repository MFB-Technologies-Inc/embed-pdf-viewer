// Offer scrolling, single page, two-up, book and grid arrangements, tighter on a narrow view.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.arrangements
enum PageArrangement: String, CaseIterable, Identifiable {
  case scrolling = "Scrolling"
  case singlePage = "Single page"
  case twoUp = "Two pages"
  case book = "Book"
  case grid = "Grid"

  var id: Self { self }

  // Each names the same settings, so picking one undoes the last.
  var settings: StageSettingsPatch {
    let automatic = ZoomSpec.mode(mode: .automatic)
    let fitPage = ZoomSpec.mode(mode: .fitPage)
    return switch self {
    case .scrolling:
      StageSettingsPatch(flow: .continuous, layout: .vertical, spread: StageSpreadMode.none, zoom: automatic)
    case .singlePage:
      StageSettingsPatch(flow: .paged, layout: .vertical, spread: StageSpreadMode.none, zoom: fitPage)
    case .twoUp:
      StageSettingsPatch(flow: .continuous, layout: .vertical, spread: .odd, zoom: automatic)
    case .book:
      StageSettingsPatch(flow: .paged, layout: .vertical, spread: .even, zoom: fitPage)
    case .grid:
      StageSettingsPatch(
        flow: .continuous, layout: .grid, spread: StageSpreadMode.none, columns: .auto,
        zoom: .pageWidth(pageWidth: 150))
    }
  }
}
// snippet.end

// snippet.reader
struct ArrangedReader: View {
  let url: URL

  var body: some View {
    ArrangedReaderContent(url: url).id(url)
  }
}

private struct ArrangedReaderContent: View {
  let url: URL
  @State private var arrangement = PageArrangement.scrolling
  @State private var model = PDFReaderModel { builder in
    builder.stage(
      StageConfig(
        settings: StageSettingsPatch(padding: 32, gap: .px(px: 20)),
        responsive: [
          StageResponsiveRule(
            name: "narrow", when: StageBoxQuery(maxWidth: 600),
            settings: StageSettingsPatch(padding: 8, gap: .px(px: 8)))
        ]))
  }

  var body: some View {
    PDFReaderView(model: model)
      .toolbar {
        Picker("Layout", selection: $arrangement) {
          ForEach(PageArrangement.allCases) { Text($0.rawValue).tag($0) }
        }
        .disabled(!isReady)
      }
      .task(id: arrangement) {
        guard case let .ready(session) = model.phase else { return }
        try? await session.reader.stage.updateSettings(arrangement.settings)
      }
      .task { await model.open(url) }
  }

  private var isReady: Bool {
    if case .ready = model.phase { true } else { false }
  }
}
// snippet.end

// snippet.presentation
/// One page at a time, whole and centered, as slides.
let presentation = StageSettingsPatch(
  flow: .paged, spread: StageSpreadMode.none,
  arrivalAlign: StageArrivalAlignment(
    x: .align(value: .named(align: .center)), y: .align(value: .named(align: .center))),
  zoomAlign: centered, anchorAlign: centered, zoom: .mode(mode: .fitPage))
private let centered = StageAlignmentValue(x: .named(align: .center), y: .named(align: .center))
// snippet.end
