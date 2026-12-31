// A small page organizer: select pages, drag them to a new place, and drop a PDF among them.

// snippet.grid
import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class PageEdits {
  let viewer: PDFViewer
  let document: DocumentInfo
  var operation: Task<Void, Never>?
  var result: String?

  init(viewer: PDFViewer, document: DocumentInfo) {
    self.viewer = viewer
    self.document = document
  }
}

struct PageOrganizer: View {
  let edits: PageEdits

  var body: some View {
    PageGrid(edits: edits).id(ObjectIdentifier(edits))
  }
}

private struct PageGrid: View {
  let edits: PageEdits
  private var viewer: PDFViewer { edits.viewer }
  private var document: DocumentInfo { edits.document }
  @State private var pages: [PageInfo] = []
  @State private var selected: [PageRef] = []
  @State private var thumbnails: ThumbnailModel?
  @State private var deletion: Deletion?
  @State private var dragID = UUID()
  @State private var failure: String?
  private var editing: Bool { edits.operation != nil }

  var body: some View {
    ScrollView {
      if let message = failure ?? edits.result { Text(message) }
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
        deletion = Deletion(viewer: viewer, document: document, pages: pages, selected: Set(selected))
      }
      .disabled(editing || thumbnails == nil || selected.isEmpty || selected.count == pages.count)
    }
    .sheet(item: $deletion) { review($0) }
    .task { await follow() }
    .onDisappear {
      deletion = nil
    }
  }
}
// snippet.end

// snippet.review
extension PageGrid {
  private struct Deletion: Identifiable {
    let id = UUID()
    let viewer: PDFViewer
    let document: DocumentInfo
    let pages: [PageInfo]
    let selected: Set<PageRef>
  }

  private func review(_ proposal: Deletion) -> some View {
    let removing = proposal.pages.filter { proposal.selected.contains($0.page) }
    return VStack {
      Text("Delete these pages?")
      List(removing, id: \.page) { Text("Page \($0.index + 1)") }
      Button("Delete", role: .destructive) {
        guard deletion?.id == proposal.id else { return }
        deletion = nil
        edit { editor in
          guard viewer === proposal.viewer, document.id == proposal.document.id,
            try await viewer.pages(of: document).map(\.page) == proposal.pages.map(\.page),
            Set(try await editor.selectedPages()) == proposal.selected,
            try await editor.canEdit()
          else { throw PDFError(.invalidState, detail: "Check the pages and permissions") }
          try Task.checkCancellation()
          _ = try await editor.deletePages(removing.map(\.page))
        }
      }
      Button("Cancel", role: .cancel) { deletion = nil }
    }
    .padding()
    .frame(minWidth: 260, minHeight: 300)
  }
}
// snippet.end

// snippet.read
extension PageGrid {
  /// The pages as they are now, and again after every page edit.
  private func follow() async {
    guard !Task.isCancelled else { return }
    thumbnails = nil
    pages = []
    selected = []
    let events = viewer.documentEvents
    await edits.operation?.value
    await read()
    for await event in events {
      if case .pagesChanged(document.id) = event { await read() }
    }
  }

  private func read() async {
    do {
      let render = try await viewer.render(for: document)
      guard try await render.canRenderThumbnail() else {
        throw PDFError(.permissionDenied, detail: "Thumbnails unavailable")
      }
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
      deletion = nil
      failure = "Couldn't load pages or thumbnails. Check access."
    }
  }
}
// snippet.end

// snippet.edit
extension PageGrid {
  private func toggle(_ page: PageRef) {
    let next = selected.contains(page) ? selected.filter { $0 != page } : selected + [page]
    edit { try await $0.select(next) }
  }

  private func drop(_ item: Dropped, to placement: PageEditPlacement) -> Bool {
    guard !editing, deletion == nil else { return false }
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

  /// Accept page moves only from this grid.
  private func mark(of page: PageRef) -> String {
    "organizer-page:\(dragID.uuidString)/\(page.pageObjectNumber)"
  }

  private func inOrder(_ refs: [PageRef]) -> [PageRef] { pages.map(\.page).filter(refs.contains) }

  private func edit(_ work: @escaping (PageEditCapability) async throws -> Void) {
    guard !editing, deletion == nil else { return }
    edits.result = nil
    edits.operation = Task {
      defer { edits.operation = nil }
      do {
        let editor = try await viewer.pageEdit(for: document)
        guard try await viewer.hasDocument(id: document.id) else { throw CancellationError() }
        try await work(editor)
        edits.result = "Check the updated pages."
        await read()
      } catch {
        guard !Task.isCancelled else { return }
        await read()
        edits.result = "Couldn't complete the edit. Check the current pages."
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
// snippet.end
