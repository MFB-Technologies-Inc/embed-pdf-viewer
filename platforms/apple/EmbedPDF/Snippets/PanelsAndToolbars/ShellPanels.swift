// Open one side panel at a time, and let commands and buttons share its state.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct PanelReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel(configure: { $0.outline().shell() })
  @State private var outline: OutlineModel?
  @State private var thumbnails: ThumbnailModel?
  @State private var openPanel: String?

  var body: some View {
    NavigationStack {
      PDFReaderView(model: model)
        .toolbar {
          Button("Bookmarks", systemImage: "list.bullet") { toggle("outline") }
          Button("Pages", systemImage: "square.grid.2x2") { toggle("pages") }
        }
        // On an iPhone SwiftUI shows an inspector as a sheet.
        .inspector(isPresented: isPresented) { panel }
    }
    .task { await model.open(url) }
    .task(id: session?.document.id) { await follow() }
  }

  @ViewBuilder private var panel: some View {
    switch openPanel {
    case "outline":
      if let outline { OutlinePanel(model: outline) }
    case "pages":
      if let thumbnails, let session {
        ThumbnailStrip(model: thumbnails, pages: session.pages, current: nil, axis: .vertical) { page in
          Task { try? await session.viewer.pageNavigator(for: session.document).goToPage(page.page) }
        }
      }
    default: EmptyView()
    }
  }

  private var isPresented: Binding<Bool> {
    Binding(
      get: { openPanel != nil },
      set: { shown in if !shown, let openPanel { close(openPanel) } })
  }

  private func follow() async {
    (outline, thumbnails, openPanel) = (nil, nil, nil)
    guard let session,
      let shell = try? await session.viewer.shell(for: session.document),
      let capability = try? await session.viewer.outline(for: session.document),
      let render = try? await session.viewer.render(for: session.document)
    else { return }
    outline = OutlineModel(viewer: session.viewer, outline: capability)
    thumbnails = ThumbnailModel(render: render, pages: session.pages)
    let events = shell.events
    openPanel = try? await shell.openSurfaces().first?.id
    for await _ in events { openPanel = try? await shell.openSurfaces().first?.id }
  }

  // Panels with the same `exclusive` tag replace each other.
  private func toggle(_ id: String) {
    Task { try? await shell()?.toggle(id, exclusive: "side") }
  }

  private func close(_ id: String) { Task { try? await shell()?.close(id) } }

  private func shell() async throws -> ShellCapability? {
    guard let session else { return nil }
    return try await session.viewer.shell(for: session.document)
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
