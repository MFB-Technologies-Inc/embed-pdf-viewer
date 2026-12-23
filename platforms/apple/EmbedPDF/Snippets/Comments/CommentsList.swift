// List the comments beside the reader, jump to one, answer it and settle it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct ReviewScreen: View {
  let data: Data
  @State private var model = PDFReaderModel(configure: {
    $0.identity(SyncIdentity(userId: "user-17", displayName: "Alex"))
  })
  @State private var comments: [ReviewComment] = []
  @State private var isLoading = true

  var body: some View {
    HStack(spacing: 0) {
      PDFReaderView(model: model)
      List(comments) { comment in
        CommentRow(comment: comment) { action in Task { await run(action, on: comment) } }
      }
      .frame(width: 320)
      .overlay {
        // An empty list says nothing until every annotation is in.
        if isLoading {
          ProgressView()
        } else if comments.isEmpty {
          Text("No comments")
        }
      }
    }
    .task { await model.open(data) }
    .task(id: session?.document.id) {
      comments = []
      isLoading = true
      guard let session,
        let annotations = try? await session.viewer.annotations(for: session.document)
      else { return }
      let events = annotations.events
      try? await annotations.refresh()
      await reload(annotations)
      isLoading = false
      for await event in events {
        switch event {
        case .created, .updated, .deleted, .reordered, .resynced: await reload(annotations)
        default: break
        }
      }
    }
  }

  private func reload(_ annotations: AnnotationCapability) async {
    guard let threads = try? await annotations.threads.threads() else { return }
    var loaded: [ReviewComment] = []
    for thread in threads {
      // Every annotation starts a thread, so leave out the ones nobody wrote on.
      guard thread.root.contents?.isEmpty == false || !thread.replies.isEmpty,
        let info = try? await annotations.get(thread.root.annotationRef),
        let permissions = try? await annotations.threads.permissions(thread.root.annotationRef)
      else { continue }
      loaded.append(ReviewComment(thread: thread, info: info, permissions: permissions))
    }
    comments = loaded
  }

  private func run(_ action: CommentAction, on comment: ReviewComment) async {
    guard let session,
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    let root = comment.info.annotationRef
    do {
      switch action {
      case .show:
        let stage = try await session.viewer.stage(for: session.document)
        try await stage.reveal(
          comment.info.page, options: StageRevealOptions(rect: comment.info.rect))
        try await annotations.selection.select([root])
      case let .reply(text): _ = try await annotations.threads.reply(to: root, text)
      case .accept: try await annotations.threads.setStatus(.accepted, of: root)
      case .delete:
        let result = try await annotations.threads.deleteThread(root)
        if !result.failed.isEmpty { print("\(result.failed.count) comments can't be deleted") }
      }
    } catch {
      print("The change was refused: \(error)")
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}

struct ReviewComment: Identifiable {
  let thread: AnnotationCommentThread
  let info: AnnotationInfo
  let permissions: AnnotationCommentPermissions
  var id: AnnotationRef { info.annotationRef }
}

enum CommentAction {
  case show, accept, delete
  case reply(String)
}

struct CommentRow: View {
  let comment: ReviewComment
  let run: (CommentAction) -> Void
  @State private var answer = ""

  var body: some View {
    VStack(alignment: .leading) {
      Text(comment.thread.root.author ?? "Unknown").font(.headline)
      Text(comment.thread.root.contents ?? "")
      ForEach(comment.thread.replies, id: \.annotationRef) { reply in
        Text("\(reply.author ?? "Unknown"): \(reply.contents ?? "")").font(.callout)
      }
      if let status = comment.thread.status, status != "none" { Text(status).font(.caption) }
      TextField("Reply", text: $answer)
        .disabled(!comment.permissions.canReply)
        .onSubmit {
          guard !answer.isEmpty else { return }
          run(.reply(answer))
          answer = ""
        }
      HStack {
        Button("Show") { run(.show) }
        Button("Accept") { run(.accept) }.disabled(!comment.permissions.canSetStatus)
        Button("Delete", role: .destructive) { run(.delete) }
          .disabled(!comment.permissions.canDeleteThread)
      }
      .buttonStyle(.borderless)
    }
  }
}
