// Lay a button over each link, so VoiceOver and the keyboard can reach it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AccessibleLinksScreen: View {
  /// The parent opens the document and asks before replacing it.
  let model: PDFReaderModel
  @State private var links: [PageRef: [LinkItem]] = [:]
  @State private var labels: [String: String] = [:]
  let askToOpen: (URL) -> Void
  @State private var activation: Task<Void, Never>?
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
              Button {
                activation?.cancel()
                activation = Task { await follow(item, in: session) }
              } label: {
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
          .id(ObjectIdentifier(session.reader))
        }
      }
    )
    .safeAreaInset(edge: .bottom) { if !failure.isEmpty { Text(failure) } }
    .onDisappear { reset() }
    .onChange(of: currentReader.map(ObjectIdentifier.init)) { reset() }
  }

  private func reset() {
    activation?.cancel()
    links = [:]
    labels = [:]
    failure = ""
  }

  private var currentReader: StageReaderModel? {
    if case let .ready(session) = model.phase { return session.reader }
    return nil
  }

  private func load(_ page: PageRef, in session: PDFReaderModel.Session) async {
    guard !Task.isCancelled, currentReader === session.reader else { return }
    do {
      let annotations = try await session.viewer.annotations(for: session.document)
      try await annotations.whenSynced()
      guard try await annotations.status() == .ready else {
        throw PDFError(.operationFailed, detail: "The document's annotations are unavailable.")
      }
      let link = try await session.viewer.link(for: session.document)
      try await link.ensureLoaded(page)
      let items = try await link.links(on: page)
      var names: [String: String] = [:]
      for item in items {
        try Task.checkCancellation()
        names[item.id] = try await link.label(for: item)
      }
      try Task.checkCancellation()
      guard currentReader === session.reader else { return }
      labels.merge(names) { _, new in new }
      links[page] = items
    } catch {
      if !Task.isCancelled, currentReader === session.reader { failure = error.localizedDescription }
    }
  }

  private func follow(_ item: LinkItem, in session: PDFReaderModel.Session) async {
    guard !Task.isCancelled, currentReader === session.reader else { return }
    failure = ""
    do {
      let link = try await session.viewer.link(for: session.document)
      guard !Task.isCancelled, currentReader === session.reader else { return }
      let result = try await link.activate(item)
      guard !Task.isCancelled, currentReader === session.reader else { return }
      switch result {
      case let .uri(uri):
        guard let url = URL(string: uri), let scheme = url.scheme?.lowercased(),
          ["http", "https", "mailto", "tel"].contains(scheme)
        else { failure = "Address unavailable."; return }
        askToOpen(url)
      case .revealed, .openedUri, .dispatched: break
      default: failure = "This reader can't follow that link."
      }
    } catch { if !Task.isCancelled, currentReader === session.reader { failure = error.localizedDescription } }
  }
}
