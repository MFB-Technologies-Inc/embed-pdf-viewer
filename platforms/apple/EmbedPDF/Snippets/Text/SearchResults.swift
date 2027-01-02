// List a search's hits beside a reader, and make a match on the page tappable.

import EmbedPDF
import EmbedPDFUI
import Foundation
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
    .safeAreaInset(edge: .bottom) {
      if model.status == .error {
        Text("Search failed. The results may be incomplete. Try again.")
      } else if model.status == .cancelled {
        Text("Search stopped. The results may be incomplete.")
      } else if model.status == .complete && model.hitCount == 0 && model.hits.isEmpty {
        Text("No matches.")
      }
      if model.error != nil {
        Text("An earlier search update or jump to a match failed. Check the page before continuing.")
      }
      if model.status == .searching, model.progress.pageCount > 0 {
        ProgressView(value: model.progress.pagesSearched, total: model.progress.pageCount)
          .padding()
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
  var submitted: (String, Bool, Bool)?
  var work: Task<Void, Never>?
  var pendingClear: UUID?
}

struct FindBar: View {
  let search: SearchCapability
  let model: SearchModel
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
      if !failure.isEmpty {
        Text("Last failed request: \(failure)")
      }
    }
    .onAppear {
      if options.pendingClear != nil {
        failure = ""
        enqueueClear()
      }
    }
    .onChange(of: model.status) {
      if model.status == .searching && options.pendingClear == nil { failure = "" }
    }
    .onChange(of: options.text) { invalidateSearch() }
    .onChange(of: options.matchCase) { invalidateSearch() }
    .onChange(of: options.wholeWord) { invalidateSearch() }
    .onDisappear {
      invalidateSearch()
      options.work?.cancel()
    }
  }

  private func invalidateSearch() {
    guard let submitted = options.submitted,
      submitted != (options.text, options.matchCase, options.wholeWord)
    else { return }

    options.submitted = nil
    options.pendingClear = UUID()
    failure = ""
    options.work?.cancel()
    enqueueClear()
  }

  private func enqueueClear() {
    let previous = options.work
    options.work = Task {
      await previous?.value
      await clearIfNeeded()
    }
  }

  private func clearIfNeeded() async {
    guard let request = options.pendingClear else { return }
    await model.clearButtonTapped()
    guard options.pendingClear == request else { return }
    guard let error = model.error else {
      options.pendingClear = nil
      return
    }

    do {
      let current = try await search.query()
      guard options.pendingClear == request else { return }
      if current == nil && model.hits.isEmpty {
        options.pendingClear = nil
      }
    } catch {
      // Keep the request pending until clearance can be confirmed.
    }

    if options.pendingClear == request && !Task.isCancelled {
      failure = error.localizedDescription
    }
  }

  private func find(backwards: Bool) {
    let text = options.text
    let matchCase = options.matchCase
    let wholeWord = options.wholeWord
    invalidateSearch()
    let previous = options.work
    previous?.cancel()
    failure = ""
    options.submitted = (text, matchCase, wholeWord)

    options.work = Task {
      await previous?.value
      guard !Task.isCancelled else { return }
      await submit(
        text: text, matchCase: matchCase,
        wholeWord: wholeWord, backwards: backwards)
    }
  }

  private func submit(
    text: String, matchCase: Bool,
    wholeWord: Bool, backwards: Bool
  ) async {
    func currentInput() -> Bool {
      !Task.isCancelled && options.text == text
        && options.matchCase == matchCase
        && options.wholeWord == wholeWord
    }

    guard currentInput() else { return }
    failure = ""
    await clearIfNeeded()
    guard currentInput(), options.pendingClear == nil else { return }
    do {
      let current = try await search.query()
      guard currentInput() else { return }
      let sameQuery = current?.text == text
        && (current?.matchCase ?? false) == matchCase
        && (current?.wholeWord ?? false) == wholeWord
        && !(current?.regex ?? false)
        && !(current?.matchDiacritics ?? false)
        && !(current?.ignoreWhitespace ?? false)

      let status = try await search.status()
      guard currentInput() else { return }

      if !sameQuery || text.isEmpty || status == .cancelled || status == .error {
        if !sameQuery, current != nil {
          options.pendingClear = UUID()
          await clearIfNeeded()
          guard currentInput(), options.pendingClear == nil else { return }
        }
        let query = SearchQuery(
          text: text, matchCase: matchCase, wholeWord: wholeWord)
        do {
          _ = try await search.search(query)
        } catch {
          // The list already reports a failed scan. A refusal can leave the session idle.
          if (try? await search.status()) == .error { return }
          throw error
        }
        guard currentInput() else { return }
      } else {
        if backwards {
          _ = try await search.previousHit()
        } else {
          _ = try await search.nextHit()
        }
      }
    } catch {
      if currentInput() { failure = error.localizedDescription }
    }
  }
}
// snippet.end
