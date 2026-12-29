// List a document's annotations, jump to one, and say so when an edit couldn't be saved.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct AnnotationList: View {
  let session: PDFReaderModel.Session
  @State private var rows: [AnnotationInfo] = []
  @State private var failure: String?

  var body: some View {
    List(rows) { info in
      Button { Task { await show(info) } } label: {
        VStack(alignment: .leading) {
          Text(info.contents ?? info.subtype.rawValue)
          Text(info.author ?? "Unknown").font(.caption)
        }
      }
    }
    .navigationTitle("\(rows.count) annotations")
    .alert("Your change wasn't saved", isPresented: .constant(failure != nil)) {
      Button("OK") { failure = nil }
    } message: {
      Text(failure ?? "")
    }
    .task(id: session.document.id) { await follow() }
  }

  private func follow() async {
    guard let annotations = try? await session.viewer.annotations(for: session.document) else { return }
    let events = annotations.events
    try? await annotations.whenSynced()
    await read(annotations)
    for await event in events {
      switch event {
      case .created, .updated, .deleted, .reordered, .resynced: await read(annotations)
      case let .writeFailed(_, error): failure = error.message
      default: break
      }
    }
  }

  private func read(_ annotations: AnnotationCapability) async {
    let all = (try? await annotations.list()) ?? []
    // Replies and verdicts belong to a thread, and popups to the annotation they show.
    rows = all.filter { $0.inReplyTo == nil && $0.subtype != .popup }
  }

  private func show(_ info: AnnotationInfo) async {
    do {
      let stage = try await session.viewer.stage(for: session.document)
      try await stage.reveal(info.page, options: StageRevealOptions(rect: info.rect))
      try await session.viewer.annotations(for: session.document).selection.select([info.annotationRef])
    } catch {
      print("Couldn't show it:", error)
    }
  }
}
