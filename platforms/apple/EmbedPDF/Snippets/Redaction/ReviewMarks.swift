// List the marks, remove one or all, and confirm before applying them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct RedactionReview: View {
  let session: PDFReaderModel.Session
  let share: (Data) -> Void
  @State private var marks: [RedactionMark] = []
  /// What the user is asked about, which is what gets applied.
  @State private var confirmed: [AnnotationRef] = []
  @State private var collateral: [AnnotationRef] = []
  @State private var failure: String?
  @State private var isConfirming = false
  @State private var isApplying = false

  var body: some View {
    List {
      ForEach(marks, id: \.annotationRef) { mark in
        HStack {
          Text("Page \(mark.pageIndex.map { String($0 + 1) } ?? "?")")
          Spacer()
          Button("Remove") { run { _ = try await $0.unmark([mark.annotationRef]) } }
        }
      }
      Button("Remove all") { run { _ = try await $0.clearPending() } }
      Button("Redact…", role: .destructive) { run(prepare) }
      if let failure { Text(failure) }
    }
    .disabled(isApplying || marks.isEmpty)
    .task(id: session.document.id) { await follow() }
    .confirmationDialog("Remove this content for good?", isPresented: $isConfirming, titleVisibility: .visible) {
      Button("Redact \(confirmed.count) marks", role: .destructive) { run(apply) }
    } message: {
      Text(
        """
        This can't be undone. It also removes \(collateral.count) annotations and any form fields \
        that overlap a mark.
        """)
    }
  }

  private func follow() async {
    guard let redaction = try? await session.viewer.redaction(for: session.document),
      let annotations = try? await session.viewer.annotations(for: session.document)
    else { return }
    let events = redaction.events
    // Marks on pages the reader hasn't shown yet count too.
    try? await annotations.refresh()
    await load(from: redaction)
    for await _ in events { await load(from: redaction) }
  }

  private func load(from redaction: RedactionCapability) async {
    marks = (try? await redaction.pending()) ?? []
  }

  private func prepare(_ redaction: RedactionCapability) async throws {
    let refs = marks.map(\.annotationRef)
    collateral = try await redaction.estimateCollateral(refs).refs
    // A signed document refuses this save. Find out while everything is still there.
    _ = try await session.viewer.save(session.document, mode: .rewrite)
    confirmed = refs
    isConfirming = true
  }

  private func apply(_ redaction: RedactionCapability) async throws {
    isApplying = true
    defer { isApplying = false }
    // Somebody else may have removed a mark, and an apply skips those silently.
    let pending = Set(try await redaction.pending().map(\.annotationRef))
    guard pending.isSuperset(of: confirmed) else {
      failure = "The marks have changed. Please check them again."
      return
    }
    // Deleted by hand, since the apply leaves the text of one with a reply in the file.
    let annotations = try await session.viewer.annotations(for: session.document)
    for ref in collateral { try await annotations.delete(ref) }
    _ = try await redaction.apply(confirmed)
    share(try await session.viewer.save(session.document, mode: .rewrite))
  }

  private func run(_ action: @escaping (RedactionCapability) async throws -> Void) {
    Task {
      failure = nil
      do {
        try await action(session.viewer.redaction(for: session.document))
      } catch {
        failure = "That didn't work: \(error.localizedDescription)"
      }
    }
  }
}
