// A small page organizer: select pages, drag them to a new place, and drop a PDF among them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PageOrganizer: View {
  let viewer: PDFViewer
  let document: DocumentInfo
  @State private var pages: [PageInfo] = []
  @State private var selected: [PageRef] = []
  @State private var thumbnails: ThumbnailModel?
  @State private var editing = false
  @State private var failure: String?

  var body: some View {
    ScrollView {
      if let failure { Text(failure) }
      if let thumbnails {
        Text("\(pages.count) pages")
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 110))], spacing: 16) {
          ForEach(pages, id: \.page) { page in
            ThumbnailCell(
              model: thumbnails, page: page, isCurrent: selected.contains(page.page), axis: .vertical
            ) { toggle(page.page) }
            .draggable(mark(of: page.page))
            // A drop on a page puts the pages before it.
            .dropDestination(for: Dropped.self) { items, _ in
              guard let item = items.first else { return false }
              return drop(item, to: .before(page: page.page))
            }
          }
        }
        // A drop below the grid puts them last.
        Text("Drop here to put pages last").frame(maxWidth: .infinity, minHeight: 80)
          .contentShape(Rectangle())
          .dropDestination(for: Dropped.self) { items, _ in
            guard let item = items.first else { return false }
            return drop(item, to: .end)
          }
      }
    }
    .disabled(editing)
    .toolbar {
      Button("Delete", systemImage: "trash") {
        let removing = selected
        edit { _ = try await $0.deletePages(removing) }
      }
      .disabled(editing || thumbnails == nil || selected.isEmpty || selected.count == pages.count)
    }
    .task(id: document.id) { await follow() }
  }

  /// The pages as they are now, and again after every page edit.
  private func follow() async {
    thumbnails = nil
    pages = []
    selected = []
    let events = viewer.documentEvents
    await read()
    for await event in events {
      if case .pagesChanged(document.id) = event { await read() }
    }
  }

  private func read() async {
    do {
      let render = try await viewer.render(for: document)
      let current = try await viewer.pages(of: document)
      let selection = try await viewer.pageEdit(for: document).selectedPages()
      guard !Task.isCancelled else { return }
      pages = current
      thumbnails = ThumbnailModel(render: render, pages: current)
      let visible = Set(current.map(\.page))
      selected = selection.filter(visible.contains)
      failure = nil
    } catch {
      guard !Task.isCancelled else { return }
      thumbnails = nil
      pages = []
      selected = []
      failure = "Couldn't read the pages."
    }
  }

  private func toggle(_ page: PageRef) {
    let next = selected.contains(page) ? selected.filter { $0 != page } : selected + [page]
    edit { try await $0.select(next) }
  }

  private func drop(_ item: Dropped, to placement: PageEditPlacement) -> Bool {
    guard !editing else { return false }
    switch item {
    case let .file(url):
      edit { pageEdit in
        let hasAccess = url.startAccessingSecurityScopedResource()
        defer { if hasAccess { url.stopAccessingSecurityScopedResource() } }
        _ = try await pageEdit.insert(
          contentsOf: Data(contentsOf: url), options: PageEditBytesOptions(placement: placement))
      }
    case let .text(text):
      guard let dragged = pages.map(\.page).first(where: { text == mark(of: $0) })
      else { return false }
      // A selected page takes the whole selection along. Another one moves alone.
      let moving = selected.contains(dragged) ? inOrder(selected) : [dragged]
      // The page a move goes next to can't be one that moves.
      if case let .before(page) = placement, moving.contains(page) { return false }
      edit { _ = try await $0.movePages(moving, to: placement) }
    }
    return true
  }

  /// Names the document too, since the pages of another one can have the same numbers.
  private func mark(of page: PageRef) -> String { "organizer-page:\(document.id)/\(page.pageObjectNumber)" }

  private func inOrder(_ refs: [PageRef]) -> [PageRef] { pages.map(\.page).filter(refs.contains) }

  private func edit(_ work: @escaping (PageEditCapability) async throws -> Void) {
    guard !editing else { return }
    editing = true
    Task {
      defer { editing = false }
      do {
        try await work(viewer.pageEdit(for: document))
        await read()
      } catch {
        await read()
        guard !Task.isCancelled, thumbnails != nil else { return }
        failure = "Couldn't complete the edit. Check the current pages."
      }
    }
  }
}

/// What can land on a page: a PDF from outside, or the mark of a page dragged from a grid.
enum Dropped: Transferable {
  case file(URL)
  case text(String)

  static var transferRepresentation: some TransferRepresentation {
    ProxyRepresentation { (url: URL) in Dropped.file(url) }
    ProxyRepresentation { (text: String) in Dropped.text(text) }
  }
}
