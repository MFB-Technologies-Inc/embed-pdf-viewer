// Follow a responsive rule with your own layout, and count the pages people look at.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.rule
/// The search results over the right edge of the pages, or in a sheet while the stage's `compact` rule matches.
struct ReaderWithResults<Results: View>: View {
  let session: PDFReaderModel.Session
  @ViewBuilder let results: Results
  @State private var isCompact = false
  @State private var showsResults = true

  var body: some View {
    // Over the pages, not next to them: the rule measures the stage, so a panel that narrows it would switch itself off.
    StageReaderView(model: session.reader)
      .overlay(alignment: .trailing) {
        if showsResults, !isCompact { results.frame(width: 260).background(.background) }
      }
    .sheet(isPresented: Binding(get: { showsResults && isCompact }, set: { showsResults = $0 })) { results }
    .task {
      let stage = session.reader.stage
      let events = stage.events
      isCompact = (try? await stage.matchesRule("compact")) ?? false
      for await event in events {
        if case .viewportChanged = event {
          isCompact = (try? await stage.matchesRule("compact")) ?? false
        }
      }
    }
  }
}
// snippet.end

// snippet.count
extension View {
  /// Calls `viewed` with a page's index once it has been the current page for two seconds.
  func countsPageViews(of reader: StageReaderModel, viewed: @escaping (Int) -> Void) -> some View {
    // A new page cancels the wait for the last one, so a page that scrolls past doesn't count.
    task(id: reader.pageIndex) {
      try? await Task.sleep(for: .seconds(2))
      if !Task.isCancelled { viewed(reader.pageIndex) }
    }
  }
}
// snippet.end
