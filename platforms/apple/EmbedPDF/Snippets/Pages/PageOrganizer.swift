// A small page organizer: select pages, drag them to a new place, and drop a PDF between them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PageOrganizer: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  @State private var pages: [PageInfo] = []
  @State private var selected: [PageRef] = []
  @State private var thumbnails: ThumbnailModel?
  @State private var failure: String?

  var body: some View {
    ScrollView {
      if let failure { Text(failure) }
      if let thumbnails {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 110))], spacing: 16) {
          ForEach(pages, id: \.page) { page in
            ThumbnailCell(
              model: thumbnails, page: page, isCurrent: selected.contains(page.page), axis: .vertical
            ) { toggle(page.page) }
            // It moves the selected pages, so the drag carries only a mark.
            .draggable(Dropped.mark)
            // A drop on a page puts the pages before it.
            .dropDestination(for: Dropped.self) { items, _ in
              guard let item = items.first else { return false }
              return drop(item, before: page.page)
            }
          }
        }
      }
    }
    .toolbar {
      Button("Delete", systemImage: "trash") { edit { _ = try await $0.deletePages(selected) } }
        .disabled(selected.isEmpty || selected.count == pages.count)
    }
    .task(id: document.id) { await follow() }
  }

  /// The pages as they are now, and again after every page edit.
  private func follow() async {
    let events = viewer.documentEvents
    await read()
    for await event in events {
      if case .pagesChanged(document.id) = event { await read() }
    }
  }

  private func read() async {
    guard let render = try? await viewer.render(for: document),
      let current = try? await viewer.pages(of: document)
    else { return }
    pages = current
    // A thumbnail model has the pages it was made with.
    thumbnails = ThumbnailModel(render: render, pages: current)
    selected = (try? await viewer.pageEdit(for: document).selectedPages()) ?? []
  }

  private func toggle(_ page: PageRef) {
    if selected.contains(page) { selected.removeAll { $0 == page } } else { selected.append(page) }
    let selected = selected
    Task { try? await viewer.pageEdit(for: document).select(selected) }
  }

  private func drop(_ item: Dropped, before page: PageRef) -> Bool {
    switch item {
    case let .file(url):
      edit { pageEdit in
        let hasAccess = url.startAccessingSecurityScopedResource()
        defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
        _ = try await pageEdit.insert(
          contentsOf: Data(contentsOf: url), options: PageEditBytesOptions(placement: .before(page: page)))
      }
    case let .text(text):
      // The page a move goes next to can't be one that moves.
      guard text == Dropped.mark, !selected.isEmpty, !selected.contains(page) else { return false }
      let moving = inOrder(selected)
      edit { _ = try await $0.movePages(moving, to: .before(page: page)) }
    }
    return true
  }

  private func inOrder(_ refs: [PageRef]) -> [PageRef] { pages.map(\.page).filter(refs.contains) }

  private func edit(_ work: @escaping (PageEditCapability) async throws -> Void) {
    Task {
      do {
        try await work(viewer.pageEdit(for: document))
        failure = nil
      } catch {
        failure = "The pages weren't changed."
      }
    }
  }
}

/// What can land on a page: a PDF from outside, or the mark of a drag that began in this grid.
enum Dropped: Transferable {
  case file(URL)
  case text(String)

  static let mark = "organizer-pages"

  static var transferRepresentation: some TransferRepresentation {
    ProxyRepresentation { (url: URL) in Dropped.file(url) }
    ProxyRepresentation { (text: String) in Dropped.text(text) }
  }
}
