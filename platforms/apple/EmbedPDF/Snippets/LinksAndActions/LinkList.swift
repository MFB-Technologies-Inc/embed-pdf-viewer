// A list of a document's links beside its pages, read page by page.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct LinkList: View {
  let session: PDFReaderModel.Session
  let onActivation: (LinkActivation) -> Void
  @State private var links: [(item: LinkItem, label: String)] = []

  var body: some View {
    List(links, id: \.item.id) { link in
      Button(link.label) { Task { await follow(link.item) } }
        .help(link.label)
    }
    .task { try? await load() }
  }

  private func load() async throws {
    links = []
    let link = try await session.viewer.link(for: session.document)
    // With the annotation plugin, which `.tools` installs, the links come from its list.
    let annotations = try? await session.viewer.annotations(for: session.document)
    try await annotations?.whenSynced()
    for page in session.pages {
      // Leaving the screen stops the loop here, between two pages.
      try Task.checkCancellation()
      try await link.ensureLoaded(page.page)
      for item in try await link.links(on: page.page) {
        links.append((item, try await link.label(for: item)))
      }
    }
  }

  private func follow(_ item: LinkItem) async {
    guard let activation = try? await session.viewer.link(for: session.document).activate(item) else { return }
    onActivation(activation)
  }
}
