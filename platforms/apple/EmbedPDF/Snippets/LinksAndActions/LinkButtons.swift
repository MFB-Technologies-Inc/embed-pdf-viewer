// Lay a button over each link, so VoiceOver and the keyboard can reach it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AccessibleLinksScreen: View {
  let url: URL
  // Without `.links` the reader doesn't follow taps on links itself, so each link is followed once.
  @State private var model = PDFReaderModel(
    features: [.search, .selection, .tools], configure: { $0.link() })
  @State private var links: [PageRef: [LinkItem]] = [:]
  @State private var labels: [String: String] = [:]
  let askToOpen: (URL) -> Void
  @State private var failure = ""

  var body: some View {
    PDFReaderView(
      model: model,
      pageOverlay: { page, session in
        if let info = session.pageInfo(for: page) {
          ZStack(alignment: .topLeading) {
            Color.clear.allowsHitTesting(false)
            ForEach(links[page.page] ?? [], id: \.id) { item in
              let frame = page.localRect(item.bounds, info: info)
              Button { Task { await follow(item, in: session) } } label: {
                Rectangle().fill(.blue.opacity(0.08)).border(.blue.opacity(0.4))
              }
              .buttonStyle(.plain)
              .accessibilityLabel(labels[item.id] ?? "Link")
              .help(labels[item.id] ?? "")
              .accessibilityAddTraits(.isLink)
              .frame(width: frame.width, height: frame.height)
              .offset(x: frame.minX, y: frame.minY)
            }
          }
          .task(id: page.page) { await load(page.page, in: session) }
        }
      }
    )
    .safeAreaInset(edge: .bottom) { if !failure.isEmpty { Text(failure) } }
    .task(id: url) {
      links = [:]
      labels = [:]
      failure = ""
      await model.open(url)
    }
  }

  private func load(_ page: PageRef, in session: PDFReaderModel.Session) async {
    // The reader's annotation plugin holds the links, and they aren't there until it has read the file.
    do {
      try await session.viewer.annotations(for: session.document).whenSynced()
      let link = try await session.viewer.link(for: session.document)
      try await link.ensureLoaded(page)
      let items = try await link.links(on: page)
      for item in items {
        let label = try await link.label(for: item)
        try Task.checkCancellation()
        labels[item.id] = label
      }
      try Task.checkCancellation()
      links[page] = items
    } catch {
      if !Task.isCancelled { failure = error.localizedDescription }
    }
  }

  private func follow(_ item: LinkItem, in session: PDFReaderModel.Session) async {
    failure = ""
    do {
      switch try await session.viewer.link(for: session.document).activate(item) {
      case let .uri(uri):
        guard let url = URL(string: uri), let scheme = url.scheme?.lowercased(),
          ["http", "https", "mailto", "tel"].contains(scheme)
        else { failure = "Address unavailable."; return }
        askToOpen(url)
      case .revealed, .openedUri, .dispatched: break
      default: failure = "This reader can't follow that link."
      }
    } catch { failure = error.localizedDescription }
  }
}
