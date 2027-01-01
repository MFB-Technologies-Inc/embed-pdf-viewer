// List the comments beside the reader, jump to one, answer it and settle it.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class ReviewActions {
  let data: Data
  var replies: [AnnotationRef: String] = [:]
  var busy = false
  var message = ""
  init(data: Data) { self.data = data }
  let model = PDFReaderModel(configure: {
    $0.identity(SyncIdentity(userId: "user-17", displayName: "Alex"))
  })
}

struct ReviewScreen: View {
  let actions: ReviewActions
  private var model: PDFReaderModel { actions.model }
  @State private var comments: [ReviewComment] = []
  @State private var loadFailed = false
  @State private var isLoading = true

  var body: some View {
    HStack(spacing: 0) {
      PDFReaderView(model: model)
      List {
        if let session {
          ForEach(comments) { comment in
            let ref = comment.info.annotationRef
            CommentRow(
              comment: comment,
              answer: Binding(
                get: { actions.replies[ref] ?? "" },
                set: { actions.replies[ref] = $0.isEmpty ? nil : $0 }
              )
            ) { start($0, on: comment, in: session) }
          }
        }
        if !isLoading {
          ForEach(Array(actions.replies.keys), id: \.self) { ref in
            if !comments.contains(where: { $0.id == ref }), let text = actions.replies[ref] {
              Text("Thread unavailable. Unsent reply: \(text)").textSelection(.enabled)
            }
          }
        }
      }
      .frame(width: 320)
      .safeAreaInset(edge: .top) {
        if isLoading {
          ProgressView()
        } else if loadFailed {
          Text("Couldn't load comments.")
        } else if comments.isEmpty {
          Text("No comments")
        }
      }
    }
    .disabled(actions.busy)
    .safeAreaInset(edge: .bottom) { Text(actions.message) }
    .task {
      guard case .idle = model.phase else { return }
      await model.open(actions.data)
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

  private func start(
    _ action: CommentAction, on comment: ReviewComment, in owner: PDFReaderModel.Session
  ) -> Task<Bool, Never>? {
    guard !actions.busy, owner.reader === session?.reader else { return nil }
    if case .delete = action, actions.replies[comment.id] != nil {
      actions.message = "Send or clear your reply before deleting the thread."
      return nil
    }
    actions.busy = true
    actions.message = ""
    return Task {
      defer { actions.busy = false }
      let ok = await run(action, on: comment, in: owner)
      if ok, case let .reply(text) = action,
        actions.replies[comment.info.annotationRef] == text {
        actions.replies[comment.info.annotationRef] = nil
      }
      actions.message = ok ? "Done." : "Check the comment before retrying."
      return ok
    }
  }

  private func run(
    _ action: CommentAction, on comment: ReviewComment, in session: PDFReaderModel.Session
  ) async -> Bool {
    guard let annotations = try? await session.viewer.annotations(for: session.document),
      self.session?.reader === session.reader
    else { return false }
    let root = comment.info.annotationRef
    do {
      switch action {
      case .show:
        let stage = try await session.viewer.stage(for: session.document)
        try await stage.reveal(
          comment.info.page, options: StageRevealOptions(rect: comment.info.rect))
        try await annotations.selection.clear()
        try await annotations.selection.select([root])
        guard try await annotations.selection.refs().contains(root) else {
          return false
        }
      case let .reply(text): _ = try await annotations.threads.reply(to: root, text)
      case .accept: try await annotations.threads.setStatus(.accepted, of: root)
      case .delete:
        let result = try await annotations.threads.deleteThread(root)
        if !result.failed.isEmpty { print("\(result.failed.count) comments can't be deleted") }
        return result.failed.isEmpty
      }
      return true
    } catch {
      print("The change was refused.")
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
  @Binding var answer: String
  let run: (CommentAction) -> Task<Bool, Never>?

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
      if !comment.permissions.canReply, !answer.isEmpty {
        Text("Can't send this reply: \(answer)").textSelection(.enabled)
        Button("Discard reply", role: .destructive) { answer = "" }
          .buttonStyle(.borderless)
      } else {
        TextField("Reply", text: $answer)
          .disabled(!comment.permissions.canReply)
          .onSubmit {
            guard !answer.isEmpty else { return }
            _ = run(.reply(answer))
          }
      }
      HStack {
        Button("Show") { _ = run(.show) }
        Button("Accept") { _ = run(.accept) }.disabled(!comment.permissions.canSetStatus)
        Button("Delete", role: .destructive) { _ = run(.delete) }
          .disabled(!comment.permissions.canDeleteThread)
      }
      .buttonStyle(.borderless)
    }
  }
}
