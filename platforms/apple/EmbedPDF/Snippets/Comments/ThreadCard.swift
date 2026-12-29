// Show the selected annotation's thread in a card, and a notice when someone answers in it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReaderWithThreadCard: View {
  let data: Data
  @State private var model = PDFReaderModel(configure: {
    $0.identity(SyncIdentity(userId: "user-17", displayName: "Alex"))
  })
  @State private var thread: AnnotationCommentThread?
  @State private var notice: String?

  var body: some View {
    PDFReaderView(model: model)
      .overlay(alignment: .bottomTrailing) {
        if let thread { ThreadCard(thread: thread).padding() }
      }
      .overlay(alignment: .top) {
        if let notice { Text(notice).padding().background(.regularMaterial) }
      }
      .task { await model.open(data) }
      .task(id: session?.document.id) { await follow() }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  private func follow() async {
    thread = nil
    guard let session,
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    for await event in annotations.events {
      switch event {
      case .selectionChanged, .updated, .created, .deleted, .resynced:
        thread = await selectedThread(annotations)
      case let .threadChanged(root, change) where change == .reply:
        // Sent for answers given in this viewer, not for those that sync brings in.
        if let thread = try? await annotations.threads.thread(root),
          let answer = thread.replies.last, answer.author != thread.root.author
        {
          notice = "\(answer.author ?? "Someone") answered \(thread.root.author ?? "a comment")"
        }
      default: break
      }
    }
  }

  private func selectedThread(_ annotations: AnnotationCapability) async -> AnnotationCommentThread? {
    guard let selected = try? await annotations.selected(), let first = selected.first else { return nil }
    return (try? await annotations.threads.thread(first.annotationRef)) ?? nil
  }
}

private struct ThreadCard: View {
  let thread: AnnotationCommentThread
  /// What is written on the other annotations of a group. Most have no text.
  private var parts: [AnnotationComment] { thread.groupedParts.filter { $0.contents?.isEmpty == false } }

  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      ForEach([thread.root] + parts + thread.replies, id: \.annotationRef) { comment in
        VStack(alignment: .leading) {
          Text(comment.author ?? "No name").font(.caption)
          Text(comment.contents ?? "No text")
        }
      }
    }
    .padding()
    .frame(width: 280, alignment: .leading)
    .background(.regularMaterial, in: .rect(cornerRadius: 12))
  }
}
