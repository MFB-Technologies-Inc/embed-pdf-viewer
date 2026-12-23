// List the marks, remove one or all, and confirm before applying them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct RedactionReview: View {
  let session: PDFReaderModel.Session
  let share: (Data) -> Void
  @State private var marks: [RedactionMark] = []
  @State private var collateral = 0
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
      Button("Redact…", role: .destructive) { isConfirming = true }
    }
    .disabled(isApplying || marks.isEmpty)
    .task(id: session.document.id) { await follow() }
    .confirmationDialog("Remove this content for good?", isPresented: $isConfirming, titleVisibility: .visible) {
      Button("Redact \(marks.count) marks", role: .destructive) { run(apply) }
    } message: {
      Text("This can't be undone. It also removes \(collateral) annotations that overlap a mark.")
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
    collateral = Int((try? await redaction.estimateCollateral().count) ?? 0)
  }

  private func apply(_ redaction: RedactionCapability) async throws {
    isApplying = true
    defer { isApplying = false }
    _ = try await redaction.applyAll()
    share(try await session.viewer.save(session.document, mode: .rewrite))
  }

  private func run(_ action: @escaping (RedactionCapability) async throws -> Void) {
    Task {
      do {
        try await action(session.viewer.redaction(for: session.document))
      } catch {
        print("The redaction failed:", error)
      }
    }
  }
}
