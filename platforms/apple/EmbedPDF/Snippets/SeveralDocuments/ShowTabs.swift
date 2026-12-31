// A tab bar over one viewer, with a reader for the active tab.

import EmbedPDF
import EmbedPDFUI
import Observation
import SwiftUI

/// The viewer needs the render and stage plugins.
@MainActor
@Observable
final class TabsModel {
  private(set) var tabs: [DocumentInfo] = []
  private(set) var activeID: String?
  private(set) var reader: StageReaderModel?
  @ObservationIgnored private var readerID: String?
  private(set) var switching = false
  private(set) var failure = ""
  @ObservationIgnored let viewer: PDFViewer

  init(viewer: PDFViewer) { self.viewer = viewer }

  func observe() async {
    let revisions = viewer.observeStateRevisions()
    await refresh()
    for await _ in revisions { await refresh() }
  }

  func select(_ tab: DocumentInfo) {
    guard !switching else { return }
    switching = true
    Task {
      defer { switching = false }
      await switchTab(tab)
    }
  }

  private func switchTab(_ tab: DocumentInfo) async {
    failure = ""
    do { try await viewer.setActive(tab) }
    catch { failure = error.localizedDescription }
  }

  private func refresh() async {
    do {
      let open = try await viewer.documents()
      let active = try await viewer.activeDocumentID()
      try Task.checkCancellation()
      tabs = open
      activeID = active
      let ready = tabs.first { $0.id == activeID && $0.status == .ready }
      guard ready?.id != readerID else { return }
      reader = nil
      readerID = nil
      guard let ready else { return }
      // The stage keeps the tab's page and zoom, so a new model shows them again.
      let next = StageReaderModel(
        stage: try await viewer.stage(for: ready), render: try await viewer.render(for: ready))
      try Task.checkCancellation()
      reader = next
      readerID = ready.id
    } catch {
      guard !Task.isCancelled else { return }
      failure = error.localizedDescription
      reader = nil
      readerID = nil
    }
  }
}

struct TabbedReader: View {
  let model: TabsModel
  let requestClose: (DocumentInfo) -> Void

  var body: some View {
    VStack(spacing: 0) {
      ScrollView(.horizontal) {
        HStack {
          ForEach(model.tabs, id: \.id) { tab in
            HStack {
              Button(tab.name ?? "Untitled") { model.select(tab) }
                .disabled(model.switching)
                .fontWeight(tab.id == model.activeID ? .bold : .regular)
              if tab.status == .loading { ProgressView() }
              if tab.status == .locked { Image(systemName: "lock") }
              Button("Close", systemImage: "xmark") { requestClose(tab) }
                .labelStyle(.iconOnly)
            }
          }
        }
      }
      if let reader = model.reader {
        StageReaderView(model: reader).id(ObjectIdentifier(reader))
      } else {
        Spacer()
      }
    }
    .safeAreaInset(edge: .bottom) { if !model.failure.isEmpty { Text(model.failure) } }
    .task { await model.observe() }
  }
}
