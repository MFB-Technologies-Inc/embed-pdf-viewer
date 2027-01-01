// A review screen: a bar with the status and the verdict, a checklist, the reader and your comments list.

import EmbedPDF
import EmbedPDFUI
import Foundation
import SwiftUI

/// Your app's verdict on the document. Store it yourself: a PDF has no place for one.
enum Verdict: String {
  case inReview = "In review"
  case approved = "Approved"
  case changesRequested = "Changes requested"
}

// snippet.decision
@MainActor @Observable
final class ReviewDecision {
  var toolChange: Task<Void, Never>?
  var changingTool: Bool { toolChange != nil }
  var toolFailure: String?
  var done: Set<String> = []
  var approving = false
  var prompting = false
  var writing = false
  var pendingNote: (ref: AnnotationRef, text: String)?
  var failure: String?
}
// snippet.end

struct ContractReview<Comments: View>: View {
  let title: String
  let model: PDFReaderModel
  let checks: [String]
  let userID: String
  /// Show the note and ask for text. Return nil to leave the note alone.
  let prompt: @MainActor (AnnotationInfo) async -> String?
  /// Pause editing and incoming changes, finish outstanding writes
  /// and confirm them. Keep the review paused until approval ends.
  let prepareApproval: @MainActor () async throws -> Void

  let decision: ReviewDecision
  private var approving: Bool { decision.approving }
  @State private var reload = 0
  @Binding var verdict: Verdict
  /// The list of comments, such as the one in the sample above.
  @ViewBuilder let comments: Comments
  @State private var openComments: Int?
  @State private var requesting = false
  @State private var retryTool = 0
  @State private var message = ""

  private var toolReady: Bool {
    guard let tools = session?.tools else { return !requesting }
    return !decision.changingTool && tools.activeToolID != nil && (tools.activeToolID == .note) == requesting
  }

  var body: some View {
    VStack(spacing: 0) {
      bar.disabled(decision.writing || decision.prompting)
      if let failure = decision.toolFailure { Text(failure) }
      if let failure = decision.failure { Text(failure) }
      if let draft = decision.pendingNote, !decision.writing {
        Text(draft.text).textSelection(.enabled)
        Button("Discard saved draft", role: .destructive) {
          decision.pendingNote = nil
        }
      }
      if !message.isEmpty { Text(message) }
      Divider()
        .task(id: session.map { ObjectIdentifier($0.reader) }) { await countOpenComments() }
        .id(reload)
      HStack(spacing: 0) {
        PDFReaderView(model: model)
          .allowsHitTesting(toolReady && !decision.prompting && !decision.writing
            && (!requesting || (openComments != nil && decision.pendingNote == nil)))
        VStack(alignment: .leading, spacing: 0) {
          checklist.padding()
          Divider()
          comments
        }
        .frame(width: 320)
      }
    }
    .onDisappear { requesting = false }
    .onChange(of: session.map { ObjectIdentifier($0.reader) }) {
      openComments = nil
      requesting = false
      message = ""
    }
  }

  private var bar: some View {
    HStack {
      Text(title).font(.headline)
      Text(verdict.rawValue).font(.caption).padding(6).background(.quaternary, in: .capsule)
      Spacer()
      if let openComments { Text("\(openComments) open").font(.caption) }
      let unknown = session?.tools != nil && session?.tools?.activeToolID == nil
      Button(unknown ? "Check tool" : requesting ? "Cancel Request" : "Request Changes") {
        guard !decision.changingTool else { return }
        decision.toolFailure = nil
        if unknown { retryTool += 1 } else { requesting.toggle() }
      }
      .disabled(
        session?.tools == nil || approving || decision.changingTool
          || (!unknown && !requesting && (openComments == nil || decision.pendingNote != nil))
      )
      .task(id: requesting) {
        guard let owner = session, let tools = owner.tools else { return }
        let wanted = requesting

        while let previous = decision.toolChange {
          await previous.value
          guard !Task.isCancelled else { return }
        }

        guard !Task.isCancelled, session?.reader === owner.reader else { return }

        let change = Task { @MainActor in
          defer { decision.toolChange = nil }
          guard session?.reader === owner.reader else { return }

          await tools.refresh()
          guard session?.reader === owner.reader else { return }

          if wanted {
            if tools.activeToolID != .note {
              await tools.activate(.note)
            }
          } else if tools.activeToolID == .note || tools.activeToolID == nil {
            await tools.activateDefault()
          }

          guard session?.reader === owner.reader else { return }
          await tools.refresh()
          guard session?.reader === owner.reader else { return }

          if tools.activeToolID == nil {
            decision.toolFailure = "Couldn't check the active tool. Try again."
          } else if (tools.activeToolID == .note) != wanted {
            decision.toolFailure = wanted
              ? "Couldn't activate the note tool."
              : "Couldn't leave the note tool."
          }
        }

        decision.toolChange = change
        await change.value
        guard !Task.isCancelled, session?.reader === owner.reader, requesting == wanted else { return }
        requesting = tools.activeToolID == .note
      }
      .id(retryTool)
      if session != nil, openComments == nil, !approving {
        Button("Reload comments") { reload += 1 }
      }
      // snippet.approve
      Button("Approve") {
        guard let session, !approving, !requesting, toolReady,
          !decision.writing, !decision.prompting,
          decision.pendingNote == nil else { return }
        decision.failure = nil
        decision.approving = true
        message = ""
        let reader = session.reader
        Task { @MainActor in
          defer { decision.approving = false }
          do {
            try await prepareApproval()
            let annotations = try await session.viewer.annotations(for: session.document)
            try await annotations.refresh()
            try await annotations.whenSynced()
            try Task.checkCancellation()
            guard self.session?.reader === reader,
              try await annotations.status() == .ready
            else {
              throw PDFError(.notReady, detail: "Check the current review.")
            }
            let threads = try await annotations.threads.threads()
            try Task.checkCancellation()
            guard self.session?.reader === reader,
              !requesting, checks.allSatisfy({ decision.done.contains($0) })
            else { return }
            let remaining = threads.count { thread in
              (([thread.root] + thread.groupedParts).contains {
                $0.contents?.isEmpty == false
              } || !thread.replies.isEmpty)
                && (thread.status == nil || thread.status == "none")
            }
            openComments = remaining
            guard remaining == 0 else { return }
            verdict = .approved
          } catch {
            guard self.session?.reader === reader else { return }
            openComments = nil
            decision.failure = "Check the outstanding comments before approving."
          }
        }
      }
      .buttonStyle(.borderedProminent)
      .disabled(session == nil || requesting || approving || !toolReady
        || decision.pendingNote != nil
        || !checks.allSatisfy { decision.done.contains($0) } || openComments != 0)
      // snippet.end
    }
    .padding()
  }

  private var checklist: some View {
    VStack(alignment: .leading) {
      ForEach(checks, id: \.self) { check in
        Toggle(check, isOn: Binding(
          get: { decision.done.contains(check) },
          set: { if $0 { decision.done.insert(check) } else { decision.done.remove(check) } }))
      }
      Text("\(decision.done.count) of \(checks.count) done").font(.caption)
    }
  }

  /// Comments nobody has settled with a status yet.
  private func countOpenComments() async {
    openComments = nil
    requesting = false
    message = ""
    guard let session else { return }
    let annotations: AnnotationCapability
    do {
      annotations = try await session.viewer.annotations(for: session.document)
    } catch {
      if !Task.isCancelled { message = "Couldn't open the comments for this review." }
      return
    }
    let events = annotations.events
    do {
      try await annotations.whenSynced()
      if reload > 0 { try await annotations.refresh() }
      guard try await annotations.status() == .ready else {
        throw PDFError(.notReady, detail: "Comments didn't load.")
      }
    } catch {
      if !Task.isCancelled { message = "Couldn't load comments." }
      return
    }
    await count(annotations)
    for await event in events {
      guard !Task.isCancelled else { return }
      if requesting, case .created(let change) = event {
        await askForText(change.annotationInfo, in: annotations, owner: session)
      }
      switch event {
      case .created, .updated, .deleted, .resynced: await count(annotations)
      default: break
      }
    }
  }

  private struct Fields: Decodable { let userId: String? }

  private func askForText(_ note: AnnotationInfo, in annotations: AnnotationCapability, owner: PDFReaderModel.Session) async {
    guard note.subtype == .text, note.inReplyTo == nil, note.contents?.isEmpty != false,
      !userID.isEmpty
    else { return }
    do {
      let fields = try JSONDecoder().decode(Fields.self, from: Data(note.fieldsJSON.utf8))
      guard fields.userId == userID else { return }
      let ref = note.annotationRef
      let permissions = try await annotations.threads.permissions(ref)
      guard !Task.isCancelled, requesting else { return }
      guard permissions.canEditText else {
        message = "You can't edit this note."
        requesting = false
        return
      }
      guard session?.reader === owner.reader, !decision.prompting, !decision.writing,
        !approving, decision.pendingNote == nil else { return }
      decision.prompting = true
      let answer = await prompt(note)
      decision.prompting = false
      guard let text = answer, !text.isEmpty else {
        if !Task.isCancelled { requesting = false }
        return
      }
      decision.pendingNote = (ref, text)
      decision.writing = true
      decision.failure = nil
      requesting = false
      openComments = nil

      await Task { @MainActor in
        defer { decision.writing = false }
        do {
          guard session?.reader === owner.reader,
            let current = try await annotations.get(ref),
            current.fieldsJSON == note.fieldsJSON,
            try await annotations.threads.permissions(ref).canEditText,
            session?.reader === owner.reader
          else {
            throw PDFError(.invalidState, detail: "Check the note.")
          }

          try await annotations.threads.setText(text, of: ref)
          guard session?.reader === owner.reader else {
            throw CancellationError()
          }
          decision.pendingNote = nil
          verdict = .changesRequested
        } catch {
          decision.failure = "Check the note before trying again."
        }
      }.value
    } catch {
      guard !Task.isCancelled else { return }
      requesting = false
      message = "Check the note before trying again."
    }
  }

  private func count(_ annotations: AnnotationCapability) async {
    guard !Task.isCancelled else { return }
    openComments = nil
    guard (try? await annotations.status()) == .ready,
      let threads = try? await annotations.threads.threads()
    else {
      if !Task.isCancelled { message = "Couldn't load comments." }
      return
    }
    guard !Task.isCancelled else { return }
    openComments = threads.count { thread in
      (([thread.root] + thread.groupedParts).contains { $0.contents?.isEmpty == false } || !thread.replies.isEmpty)
        && (thread.status == nil || thread.status == "none")
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
