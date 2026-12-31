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
  @State private var switching = false
  @State private var problem: String?
  @State private var arrangement: PageArrangement? = .scrolling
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
        if let problem { Text(problem) }
        Picker("Layout", selection: Binding(
          get: { arrangement },
          set: { if let choice = $0 { choose(choice) } }
        )) {
          Text("Check layout").tag(PageArrangement?.none)
          ForEach(PageArrangement.allCases) {
            Text($0.rawValue).tag(Optional($0))
          }
        }
        .disabled(!isReady || switching)
      }
      .task {
        guard case .idle = model.phase else { return }
        await model.open(url)
      }
  }

  private func choose(_ choice: PageArrangement) {
    guard !switching, case let .ready(session) = model.phase else { return }
    switching = true
    Task {
      defer { switching = false }
      do {
        let stage = session.reader.stage
        let patch = choice.settings
        try await stage.updateSettings(patch)
        let actual = try await stage.settings()
        guard actual.flow == patch.flow, actual.layout == patch.layout,
          actual.spread == patch.spread,
          patch.columns == nil || actual.columns == patch.columns
        else {
          arrangement = nil
          problem = "Check the current layout."
          return
        }
        arrangement = choice
        problem = nil
      } catch {
        arrangement = nil
        problem = error.localizedDescription
      }
    }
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
