// Show the selected annotation's thread in a card, and a notice for replies to your comments.

import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI

struct ReaderWithThreadCard: View {
  let data: Data
  private static let userID = "user-17"
  @State private var model = PDFReaderModel(configure: {
    $0.identity(SyncIdentity(userId: ReaderWithThreadCard.userID, displayName: "Alex"))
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
      .task {
        guard case .idle = model.phase else { return }
        await model.open(data)
      }
      .task(id: session.map { ObjectIdentifier($0.reader) }) { await follow() }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }

  private func follow() async {
    thread = nil
    notice = nil
    guard let session,
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    let events = annotations.events
    let initial = await selectedThread(annotations)
    guard !Task.isCancelled else { return }
    thread = initial
    for await event in events {
      switch event {
      case .selectionChanged, .updated, .created, .deleted, .resynced:
        let selected = await selectedThread(annotations)
        guard !Task.isCancelled else { return }
        thread = selected
        guard case .created(let change) = event else { continue }
        let answer = change.annotationInfo
        do {
          guard let parent = answer.inReplyTo,
            let sender = try userID(of: answer), sender != Self.userID,
            let conversation = try await annotations.threads.thread(parent),
            conversation.replies.contains(where: { $0.annotationRef == answer.annotationRef }),
            let root = try await annotations.get(conversation.root.annotationRef),
            try userID(of: root) == Self.userID, !Task.isCancelled
          else { continue }
          notice = "\(answer.author ?? "Someone") answered your comment"
        } catch {
          if Task.isCancelled { return }
          notice = "Couldn't check for replies."
        }
      default: break
      }
    }
  }

  private func userID(of info: AnnotationInfo) throws -> String? {
    struct Fields: Decodable { let userId: String? }
    let fields = try JSONDecoder().decode(Fields.self, from: Data(info.fieldsJSON.utf8))
    return fields.userId.flatMap { $0.isEmpty ? nil : $0 }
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
