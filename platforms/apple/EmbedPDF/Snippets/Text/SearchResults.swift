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
@MainActor @Observable
final class FindOptions {
  var text = ""
  var matchCase = false
  var wholeWord = false
  var work: Task<Void, Never>?
}

struct FindBar: View {
  let search: SearchCapability
  @Bindable var options: FindOptions
  @State private var failure = ""

  var body: some View {
    VStack {
      TextField("Find", text: $options.text)
        .onKeyPress(keys: [.return]) { press in
          let backwards = press.modifiers.contains(.shift)
          find(backwards: backwards)
          return .handled
        }
      Button("Find") { find(backwards: false) }
      Toggle("Match case", isOn: $options.matchCase)
      Toggle("Whole words", isOn: $options.wholeWord)
      Text(failure)
    }
    .onDisappear { options.work?.cancel() }
  }

  private func find(backwards: Bool) {
    options.work?.cancel()
    let previous = options.work
    options.work = Task {
      await previous?.value
      if !Task.isCancelled { await submit(backwards: backwards) }
    }
  }

  private func submit(backwards: Bool) async {
    failure = ""
    do {
      let current = try await search.query()
      guard !Task.isCancelled else { return }
      let sameQuery = current?.text == options.text
        && (current?.matchCase ?? false) == options.matchCase
        && (current?.wholeWord ?? false) == options.wholeWord
        && !(current?.regex ?? false)
        && !(current?.matchDiacritics ?? false)
        && !(current?.ignoreWhitespace ?? false)
      let status = try await search.status()
      guard !Task.isCancelled else { return }
      if !sameQuery || options.text.isEmpty || status == .cancelled || status == .error {
        let query = SearchQuery(text: options.text, matchCase: options.matchCase, wholeWord: options.wholeWord)
        let result = try await search.search(query)
        guard !Task.isCancelled else { return }
        if result.status == .cancelled { failure = "Search stopped." }
        if result.status == .complete && result.hitCount == 0 && !options.text.isEmpty { failure = "No matches." }
      } else {
        let hit = backwards ? try await search.previousHit() : try await search.nextHit()
        if !Task.isCancelled, hit == nil { failure = "No match available." }
      }
    } catch {
      if !Task.isCancelled { failure = error.localizedDescription }
    }
  }
}
// snippet.end
