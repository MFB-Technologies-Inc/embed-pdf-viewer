// A list of a document's links beside its pages, read page by page.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct LinkList: View {
  let session: PDFReaderModel.Session
  @State private var activation: Task<Void, Never>?
  @State private var failure = ""
  @State private var links: [(item: LinkItem, label: String)] = []

  var body: some View {
    List(links, id: \.item.id) { link in
      Button(link.label) {
        activation?.cancel()
        activation = Task { await follow(link.item) }
      }
      .help(link.label)
    }
    .onDisappear { activation?.cancel() }
    .safeAreaInset(edge: .bottom) { if !failure.isEmpty { Text(failure) } }
    .task(id: ObjectIdentifier(session.reader)) {
      activation?.cancel()
      failure = ""
      do { try await load() } catch {
        if !Task.isCancelled { failure = error.localizedDescription }
      }
    }
  }

  private func load() async throws {
    links = []
    let link = try await session.viewer.link(for: session.document)
    // This reader uses .tools, so the annotation plugin owns the links.
    let annotations = try await session.viewer.annotations(for: session.document)
    try await annotations.whenSynced()
    guard try await annotations.status() == .ready else {
      throw PDFError(.operationFailed, detail: "The document's annotations are unavailable.")
    }

    for page in try await session.viewer.pages(of: session.document) {
      // Leaving the screen stops the loop here, between two pages.
      try Task.checkCancellation()
      try await link.ensureLoaded(page.page)
      for item in try await link.links(on: page.page) {
        let label = try await link.label(for: item)
        try Task.checkCancellation()
        links.append((item, label))
      }
    }
  }

  private func follow(_ item: LinkItem) async {
    do {
      // The reader's onLinkActivation handles the same result, including addresses.
      try Task.checkCancellation()
      let link = try await session.viewer.link(for: session.document)
      try Task.checkCancellation()
      _ = try await link.activate(item)
    } catch { if !Task.isCancelled { failure = error.localizedDescription } }
  }
}
