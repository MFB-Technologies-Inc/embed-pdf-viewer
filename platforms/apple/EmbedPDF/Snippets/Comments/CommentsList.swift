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
  @State private var loadFailed = false
  @State private var isLoading = true

  var body: some View {
    HStack(spacing: 0) {
      PDFReaderView(model: model)
      List(comments) { comment in
        CommentRow(comment: comment) { await run($0, on: comment) }
      }
      .frame(width: 320)
      .overlay {
        // An empty list says nothing until every annotation is in.
        if isLoading {
          ProgressView()
        } else if loadFailed {
          Text("Couldn't load comments.")
        } else if comments.isEmpty {
          Text("No comments")
        }
      }
    }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(data)
    }
    .task(id: session.map { ObjectIdentifier($0.reader) }) {
      comments = []
      isLoading = true
      loadFailed = false
      guard let session else { return }
      do {
        let annotations = try await session.viewer.annotations(for: session.document)
        let events = annotations.events
        try await annotations.refresh()
        try await reload(annotations)
        isLoading = false
        for await event in events {
          switch event {
          case .created, .updated, .deleted, .reordered, .resynced: try await reload(annotations)
          default: break
          }
        }
      } catch {
        guard !Task.isCancelled else { return }
        comments = []
        loadFailed = true
        isLoading = false
      }
    }
  }

  private func reload(_ annotations: AnnotationCapability) async throws {
    guard try await annotations.status() == .ready else {
      throw PDFError(.notReady, detail: "Annotations didn't load.")
    }
    let threads = try await annotations.threads.threads()
    var loaded: [ReviewComment] = []
    for thread in threads {
      // Every annotation starts a thread, so leave out the ones nobody wrote on.
      guard ([thread.root] + thread.groupedParts).contains(where: { $0.contents?.isEmpty == false })
          || !thread.replies.isEmpty else { continue }
      guard let info = try await annotations.get(thread.root.annotationRef) else { continue }
      let permissions = try await annotations.threads.permissions(thread.root.annotationRef)
      loaded.append(ReviewComment(thread: thread, info: info, permissions: permissions))
    }
    try Task.checkCancellation()
    comments = loaded
  }

  /// Whether it worked.
  private func run(_ action: CommentAction, on comment: ReviewComment) async -> Bool {
    guard let session,
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return false }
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
        return result.failed.isEmpty
      }
      return true
    } catch {
      print("The change was refused: \(error)")
      return false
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
  let run: (CommentAction) async -> Bool
  @State private var answer = ""
  @State private var isSending = false

  var body: some View {
    VStack(alignment: .leading) {
      Text(comment.thread.root.author ?? "Unknown").font(.headline)
      Text(comment.thread.root.contents ?? "")
      // What is written on the other annotations of a group. These aren't replies.
      ForEach(comment.thread.groupedParts, id: \.annotationRef) { part in
        if let contents = part.contents, !contents.isEmpty {
          Text("\(part.author ?? "Unknown"): \(contents)")
        }
      }
      ForEach(comment.thread.replies, id: \.annotationRef) { reply in
        Text("\(reply.author ?? "Unknown"): \(reply.contents ?? "")").font(.callout)
      }
      if let status = comment.thread.status, status != "none" { Text(status).font(.caption) }
      TextField("Reply", text: $answer)
        .disabled(!comment.permissions.canReply || isSending)
        .onSubmit {
          guard !answer.isEmpty else { return }
          isSending = true
          Task {
            // A refused reply stays in the box.
            if await run(.reply(answer)) { answer = "" }
            isSending = false
          }
        }
      HStack {
        Button("Show") { Task { await run(.show) } }
        Button("Accept") { Task { await run(.accept) } }.disabled(!comment.permissions.canSetStatus)
        Button("Delete", role: .destructive) { Task { await run(.delete) } }
          .disabled(!comment.permissions.canDeleteThread)
      }
      .buttonStyle(.borderless)
    }
  }
}
