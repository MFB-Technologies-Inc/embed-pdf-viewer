// Panes side by side, each with a row of tabs and a reader for the tab it shows.

import EmbedPDF
import EmbedPDFUI
import Observation
import SwiftUI

/// The viewer needs the render, stage and view manager plugins.
@MainActor
@Observable
final class PanesModel {
  private(set) var panes: [PaneInfo] = []
  private(set) var documents: [String: DocumentInfo] = [:]
  /// One for each document a pane shows, by the document's id.
  private(set) var readers: [String: StageReaderModel] = [:]
  private(set) var switching = false
  private(set) var failure = ""
  @ObservationIgnored let viewer: PDFViewer

  init(viewer: PDFViewer) { self.viewer = viewer }

  func observe() async {
    // Also covers a switch of tab, which has no event.
    let revisions = viewer.observeStateRevisions()
    await refreshOrReport()
    for await _ in revisions { await refreshOrReport() }
  }

  private func refreshOrReport() async {
    do { try await refresh() }
    catch { if !Task.isCancelled { failure = error.localizedDescription } }
  }

  func show(_ tab: DocumentInfo, in pane: PaneInfo) {
    guard !switching else { return }
    switching = true
    Task {
      defer { switching = false }
      await switchTab(tab, in: pane)
    }
  }

  private func switchTab(_ tab: DocumentInfo, in pane: PaneInfo) async {
    failure = ""
    do {
      let manager = try await viewer.viewManager()
      guard try await viewer.hasDocument(id: tab.id),
        try await manager.pane(pane.id)?.documentIds.contains(tab.id) == true
      else { failure = "Tab no longer in this pane."; return }
      try await manager.setActiveDocument(tab, in: pane.id)
      try await manager.setFocusedPane(pane.id)
      try await viewer.setActive(tab)
    } catch { failure = error.localizedDescription }
  }

  private func refresh() async throws {
    let open = try await viewer.documents()
    let current = try await viewer.viewManager().panes()
    let shown = Set(current.compactMap(\.activeDocumentId))
    var next = readers.filter { shown.contains($0.key) }
    for document in open where shown.contains(document.id) && document.status == .ready {
      guard next[document.id] == nil else { continue }
      next[document.id] = StageReaderModel(
        stage: try await viewer.stage(for: document), render: try await viewer.render(for: document))
    }
    // A scroll is a revision too, so assign only what changed.
    let byID = Dictionary(uniqueKeysWithValues: open.map { ($0.id, $0) })
    try Task.checkCancellation()
    if documents != byID { documents = byID }
    if readers.keys != next.keys { readers = next }
    if panes != current { panes = current }
  }
}

struct PanesView: View {
  let model: PanesModel

  var body: some View {
    HStack(spacing: 1) {
      ForEach(model.panes, id: \.id) { pane in
        VStack(spacing: 0) {
          HStack {
            ForEach(pane.documentIds.compactMap { model.documents[$0] }, id: \.id) { tab in
              Button(tab.name ?? "Untitled") { model.show(tab, in: pane) }
                .disabled(model.switching)
                .fontWeight(tab.id == pane.activeDocumentId ? .bold : .regular)
            }
          }
          if let id = pane.activeDocumentId, let reader = model.readers[id] {
            StageReaderView(model: reader).id(ObjectIdentifier(reader))
          } else {
            Color.clear
          }
        }
      }
    }
    .safeAreaInset(edge: .bottom) { if !model.failure.isEmpty { Text(model.failure) } }
    .task { await model.observe() }
  }
}
