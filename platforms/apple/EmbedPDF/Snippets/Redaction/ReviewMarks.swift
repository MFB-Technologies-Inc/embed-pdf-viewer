// Turn marking on and off, list the marks, go to one, remove one or all, and confirm before applying them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct RedactionReview: View {
  let session: PDFReaderModel.Session
  /// `annotationsUnder` from the first sample, for this session's document.
  let annotationsUnder: ([AnnotationRef]) async throws -> [AnnotationRef]
  /// Applies these marks, for good, and shares the copy it makes.
  let redact: ([AnnotationRef]) async throws -> Void
  @State private var marks: [RedactionMark] = []
  /// The marks this person may remove.
  @State private var removable: Set<AnnotationRef> = []
  /// What the user is asked about, which is what gets applied.
  @State private var confirmed: [AnnotationRef] = []
  @State private var collateral = 0
  @State private var failure: String?
  @State private var isConfirming = false
  @State private var isApplying = false

  var body: some View {
    List {
      Button(session.reader.activeToolID == .redact ? "Stop marking" : "Mark for redaction") {
        run { _ in try await toggleMarking() }
      }
      ForEach(marks, id: \.annotationRef) { mark in
        HStack {
          Button("Page \(mark.pageIndex.map { String($0 + 1) } ?? "?"), \(mark.kind == .text ? "text" : "area")") {
            run { _ in
              try await session.reader.stage.reveal(mark.page, options: StageRevealOptions(rect: mark.bounds))
            }
          }
          Spacer()
          Button("Remove") { run { try await remove(mark, from: $0) } }
            .disabled(!removable.contains(mark.annotationRef))
        }
      }
      Button("Remove all") { run { _ = try await $0.clearPending() } }
        .disabled(marks.isEmpty)
      Button("Redact \(marks.count) marks…", role: .destructive) { run(prepare) }
        .disabled(marks.isEmpty)
      if let failure { Text(failure) }
    }
    // A tap on a row with several buttons would press them all.
    .buttonStyle(.borderless)
    .disabled(isApplying)
    .task(id: session.document.id) { await follow() }
    .confirmationDialog("Remove this content for good?", isPresented: $isConfirming, titleVisibility: .visible) {
      Button("Redact \(confirmed.count) marks", role: .destructive) { run(apply) }
    } message: {
      Text(
        """
        This can't be undone. It also removes \(collateral) annotations that overlap a mark or the box around it, with \
        their replies and anything grouped with them, any replies to a mark, and any form fields there.
        """)
    }
  }

  private func toggleMarking() async throws {
    let interaction = try await session.viewer.interaction(for: session.document)
    try await interaction.activateTool(session.reader.activeToolID == .redact ? .pointer : .redact)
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
    removable = []
    for mark in marks where (try? await redaction.canUnmark(mark.annotationRef)) == true {
      removable.insert(mark.annotationRef)
    }
  }

  private func remove(_ mark: RedactionMark, from redaction: RedactionCapability) async throws {
    // A mark that can't go is reported here, and not thrown.
    let result = try await redaction.unmark([mark.annotationRef])
    if !result.failed.isEmpty { failure = "This mark can't be removed." }
  }

  private func prepare(_: RedactionCapability) async throws {
    confirmed = marks.map(\.annotationRef)
    collateral = try await annotationsUnder(confirmed).count
    isConfirming = true
  }

  private func apply(_: RedactionCapability) async throws {
    isApplying = true
    defer { isApplying = false }
    try await redact(confirmed)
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
