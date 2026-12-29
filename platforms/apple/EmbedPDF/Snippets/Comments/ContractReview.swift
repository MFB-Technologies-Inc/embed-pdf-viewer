// A review screen: a bar with the status and the verdict, a checklist, the reader and your comments list.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

/// Your app's verdict on the document. Store it yourself: a PDF has no place for one.
enum Verdict: String {
  case inReview = "In review"
  case approved = "Approved"
  case changesRequested = "Changes requested"
}

struct ContractReview<Comments: View>: View {
  let title: String
  let model: PDFReaderModel
  let checks: [String]
  @Binding var verdict: Verdict
  /// The list of comments, such as the one in the sample above.
  @ViewBuilder let comments: Comments
  @State private var done: Set<String> = []
  @State private var openComments = 0

  var body: some View {
    VStack(spacing: 0) {
      bar
      Divider()
      HStack(spacing: 0) {
        PDFReaderView(model: model)
        VStack(alignment: .leading, spacing: 0) {
          checklist.padding()
          Divider()
          comments
        }
        .frame(width: 320)
      }
    }
    .task(id: session?.document.id) { await countOpenComments() }
  }

  private var bar: some View {
    HStack {
      Text(title).font(.headline)
      Text(verdict.rawValue).font(.caption).padding(6).background(.quaternary, in: .capsule)
      Spacer()
      if openComments > 0 { Text("\(openComments) open").font(.caption) }
      Button("Request Changes") {
        verdict = .changesRequested
        // The next tap on the page leaves a note.
        Task { await session?.tools?.activate(.note) }
      }
      Button("Approve") { verdict = .approved }
        .buttonStyle(.borderedProminent)
        .disabled(session == nil || done.count < checks.count || openComments > 0)
    }
    .padding()
  }

  private var checklist: some View {
    VStack(alignment: .leading) {
      ForEach(checks, id: \.self) { check in
        Toggle(check, isOn: Binding(
          get: { done.contains(check) },
          set: { if $0 { done.insert(check) } else { done.remove(check) } }))
      }
      Text("\(done.count) of \(checks.count) done").font(.caption)
    }
  }

  /// Comments nobody has settled with a status yet.
  private func countOpenComments() async {
    openComments = 0
    guard let session,
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    let events = annotations.events
    try? await annotations.whenSynced()
    await count(annotations)
    for await event in events {
      switch event {
      case .created, .updated, .deleted, .resynced: await count(annotations)
      default: break
      }
    }
  }

  private func count(_ annotations: AnnotationCapability) async {
    let threads = (try? await annotations.threads.threads()) ?? []
    openComments = threads.count { thread in
      (([thread.root] + thread.groupedParts).contains { $0.contents?.isEmpty == false } || !thread.replies.isEmpty)
        && (thread.status == nil || thread.status == "none")
    }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = model.phase { session } else { nil }
  }
}
