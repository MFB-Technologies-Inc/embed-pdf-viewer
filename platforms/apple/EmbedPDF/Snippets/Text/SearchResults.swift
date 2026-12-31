// List a search's hits beside a reader, and make a match on the page tappable.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

// snippet.list
struct SearchResults: View {
  let model: SearchModel

  var body: some View {
    List(Array(model.hits.enumerated()), id: \.offset) { index, hit in
      Button {
        Task { await model.goToHit(index) }
      } label: {
        VStack(alignment: .leading) {
          if let snippet = hit.snippet {
            Text(snippet.before) + Text(snippet.matched).bold() + Text(snippet.after)
          }
          Text("Page \(hit.pageIndex + 1)").font(.caption).foregroundStyle(.secondary)
        }
      }
    }
    .overlay(alignment: .bottom) {
      if model.status == .searching, model.progress.pageCount > 0 {
        ProgressView(value: model.progress.pagesSearched, total: model.progress.pageCount).padding()
      }
    }
  }
}
// snippet.end

// snippet.tap
struct TappableMatches: View {
  let search: SearchModel
  let page: StageVisiblePage
  let info: PageInfo

  var body: some View {
    ForEach(Array(search.hits.enumerated()), id: \.offset) { index, hit in
      if hit.page == page.page {
        ForEach(Array(hit.segments.enumerated()), id: \.offset) { _, segment in
          let frame = page.localRect(segment.rect, info: info)
          Color.clear
            .contentShape(.rect)
            .frame(width: frame.width, height: frame.height)
            .onTapGesture { Task { await search.goToHit(index) } }
            .position(x: frame.midX, y: frame.midY)
        }
      }
    }
  }
}
// snippet.end

// snippet.menu
/// A button above the active match. Lay it over the page from the reader's `pageOverlay`.
struct ActiveMatchButton: View {
  let search: SearchModel
  let page: StageVisiblePage
  let info: PageInfo
  let action: (SearchHit) -> Void

  var body: some View {
    if let hit = search.activeHit, hit.page == page.page, let bounds = hit.bounds {
      let frame = page.localRect(bounds, info: info)
      Button("Highlight") { action(hit) }
        .buttonStyle(.borderedProminent)
        .fixedSize()
        .position(x: frame.midX, y: frame.minY - 24)
    }
  }
}
// snippet.end

// snippet.bar
struct FindBar: View {
  let search: SearchCapability
  @State private var text = ""
  @State private var matchCase = false
  @State private var wholeWord = false
  @State private var failure = ""

  var body: some View {
    VStack {
      TextField("Find", text: $text)
        .onKeyPress(keys: [.return]) { press in
          let backwards = press.modifiers.contains(.shift)
          Task { await submit(backwards: backwards) }
          return .handled
        }
      Toggle("Match case", isOn: $matchCase)
      Toggle("Whole words", isOn: $wholeWord)
      Text(failure)
    }
  }

  private func submit(backwards: Bool) async {
    failure = ""
    do {
      let current = try await search.query()
      if current?.text != text || current?.matchCase != matchCase || current?.wholeWord != wholeWord {
        _ = try await search.search(SearchQuery(text: text, matchCase: matchCase, wholeWord: wholeWord))
      } else if backwards {
        _ = try await search.previousHit()
      } else {
        _ = try await search.nextHit()
      }
    } catch {
      failure = error.localizedDescription
    }
  }
}
// snippet.end
