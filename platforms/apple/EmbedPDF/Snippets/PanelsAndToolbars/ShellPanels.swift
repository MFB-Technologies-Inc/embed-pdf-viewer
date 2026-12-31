import EmbedPDF
import EmbedPDFUI
import SwiftUI

// Put this beside the reader in the ready phase, with .id(session.document.id).
struct SidePanels: View {
  let session: PDFReaderModel.Session
  private enum Action: Equatable {
    case toggle(String), close(String), visit(PageRef)
  }
  @State private var action: Action?
  @State private var openPanel: String?
  @State private var outline: OutlineModel?
  @State private var thumbnails: ThumbnailModel?
  @State private var failure: String?

  var body: some View {
    HStack {
      Button("Bookmarks") { action = .toggle("outline") }
      Button("Pages") { action = .toggle("pages") }
      if let failure { Text(failure) }
    }
    .disabled(action != nil || thumbnails == nil)
    .inspector(isPresented: Binding(
      get: { openPanel != nil },
      set: { shown in if !shown, let openPanel { action = .close(openPanel) } }
    )) {
      if openPanel == "outline", let outline {
        OutlinePanel(model: outline)
      } else if openPanel == "pages", let thumbnails {
        ThumbnailStrip(model: thumbnails, pages: session.pages, current: nil, axis: .vertical) {
          action = .visit($0.page)
        }
        .frame(width: 120)
      }
    }
    .task { await follow() }
    .task(id: action) {
      guard let action else { return }
      defer { self.action = nil }
      do {
        let shell = try await session.viewer.shell(for: session.document)
        try Task.checkCancellation()
        switch action {
        case .toggle(let id): try await shell.toggle(id, exclusive: "side")
        case .close(let id): try await shell.close(id)
        case .visit(let page):
          try await session.viewer.pageNavigator(for: session.document).goToPage(page)
        }
      } catch {
        if !Task.isCancelled { failure = "Check the panel and current page." }
      }
    }
  }

  private func follow() async {
    do {
      let shell = try await session.viewer.shell(for: session.document)
      let bookmarks = try await session.viewer.outline(for: session.document)
      let render = try await session.viewer.render(for: session.document)
      try Task.checkCancellation()
      outline = OutlineModel(viewer: session.viewer, outline: bookmarks)
      thumbnails = ThumbnailModel(render: render, pages: session.pages)
      let events = shell.events
      @MainActor func refresh() async throws {
        let panels = try await shell.openSurfaces()
        try Task.checkCancellation()
        openPanel = panels.first { $0.id == "outline" || $0.id == "pages" }?.id
      }
      try await refresh()
      for await _ in events { try await refresh() }
    } catch {
      if !Task.isCancelled {
        openPanel = nil
        thumbnails = nil
        failure = "Can't read the side panels."
      }
    }
  }
}
