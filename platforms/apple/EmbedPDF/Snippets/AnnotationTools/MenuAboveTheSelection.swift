// Outline what's selected, and put Duplicate, Turn and Delete above it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct EditingReaderScreen: View {
  let url: URL
  @State private var model = PDFReaderModel()
  @State private var selected: [AnnotationInfo] = []

  var body: some View {
    PDFReaderView(
      model: model,
      pageOverlay: { page, session in
        ZStack(alignment: .topLeading) {
          Color.clear
          if let info = session.pageInfo(for: page) {
            let boxes = selected.filter { $0.page == page.page }.map { page.localRect($0.rect, info: info) }
            ForEach(boxes.indices, id: \.self) { index in
              Rectangle().stroke(.tint, lineWidth: 1)
                .frame(width: boxes[index].width, height: boxes[index].height)
                .offset(x: boxes[index].minX, y: boxes[index].minY)
            }
            // The outlines are a picture: a drag has to reach the tool under them.
            .allowsHitTesting(false)
            if let first = boxes.first {
              menu(for: session).offset(x: first.minX, y: max(0, first.minY - 48))
            }
          }
        }
      }
    )
    .task { await model.open(url) }
    .task(id: session?.document.id) { await follow() }
  }

  private func menu(for session: PDFReaderModel.Session) -> some View {
    HStack {
      Button("Duplicate") { edit(session) { _ = try await $0.duplicate() } }
        .disabled(!selected.contains(where: \.canUpdate))
      Button("Turn") { edit(session) { try await $0.rotate(by: 90) } }
        .disabled(!selected.contains(where: \.canUpdate))
      Button("Delete", role: .destructive) { edit(session) { _ = try await $0.delete() } }
        .disabled(!selected.contains(where: \.canDelete))
    }
    .buttonStyle(.bordered)
    .fixedSize()
  }

  private func edit(
    _ session: PDFReaderModel.Session, _ change: @escaping (AnnotationSelectionCapability) async throws -> Void
  ) {
    Task {
      do {
        try await change(session.viewer.annotations(for: session.document).selection)
      } catch {
        print("The edit failed:", error)
      }
    }
  }

  private func follow() async {
    selected = []
    guard let session, let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    for await event in annotations.events {
      switch event {
      case .selectionChanged, .updated, .deleted: selected = (try? await annotations.selected()) ?? []
      default: break
      }
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
