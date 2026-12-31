// Turn marking on and off, list the marks, go to one, remove one or all, and confirm before applying them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

struct RedactionReview: View {
  let session: PDFReaderModel.Session
  let reviewOnPages: @MainActor (
    DocumentInfo, PDFViewer, [RedactionMark], Set<AnnotationInfo>
  ) async throws -> Bool
  let annotationsUnder: ([AnnotationRef]) async throws -> [AnnotationRef]
  typealias Approval = @MainActor ([RedactionMark], Set<AnnotationInfo>) async throws -> Bool
  let makeCopy: @MainActor (DocumentInfo, PDFViewer, Approval) async throws -> Data
  let present: @MainActor (Data) -> Void

  private struct Review: Equatable {
    let marks: [RedactionMark]
    let records: Set<AnnotationInfo>
  }
  @State private var review = Review(marks: [], records: [])
  private var marks: [RedactionMark] { review.marks }
  /// The marks this person may remove.
  @State private var removable: Set<AnnotationRef> = []
  /// What the user is asked about, which is what gets applied.
  @State private var confirmed: Review?
  @State private var collateral = Set<AnnotationRef>()
  @State private var failure: String?
  @State private var isConfirming = false
  @State private var operation: Task<Void, Never>?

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
      Button("Remove all") {
        run { redaction in
          let result = try await redaction.clearPending()
          try Task.checkCancellation()
          if !result.failed.isEmpty || !result.skipped.isEmpty { failure = "Review remaining marks." }
        }
      }
        .disabled(marks.isEmpty)
      Button("Redact \(marks.count) marks…", role: .destructive) {
        let shown = review
        run { try await prepare(shown, with: $0) }
      }
        .disabled(marks.isEmpty)
      if let failure { Text(failure) }
    }
    // A tap on a row with several buttons would press them all.
    .buttonStyle(.borderless)
    .disabled(operation != nil || isConfirming)
    .onDisappear { reset() }
    .onChange(of: session.document.id) { reset() }
    .task(id: session.document.id) { await follow() }
    .task(id: session.document.id) {
      for await event in session.viewer.documentEvents {
        if case .pagesChanged(session.document.id) = event { await reload() }
      }
    }
    .confirmationDialog(
      "Remove this content for good?", isPresented: $isConfirming, titleVisibility: .visible,
      presenting: confirmed
    ) { approved in
      Button("Redact \(approved.marks.count) marks", role: .destructive) {
        run { _ in try await apply(approved) }
      }
    } message: { _ in
      Text(
        """
        This can't be undone. We found \(collateral.count) overlapping annotations. You can also lose \
        their replies, grouped annotations, replies to marks and overlapping form boxes.
        """)
    }
    .onChange(of: isConfirming) { if !isConfirming { confirmed = nil } }
  }

  private func reset() {
    operation?.cancel()
    operation = nil
    isConfirming = false
    confirmed = nil
    review = Review(marks: [], records: [])
    failure = nil
    removable = []
    collateral = []
  }

  private func toggleMarking() async throws {
    let interaction = try await session.viewer.interaction(for: session.document)
    try Task.checkCancellation()
    try await interaction.activateTool(session.reader.activeToolID == .redact ? .pointer : .redact)
  }

  private func follow() async {
    do {
      let redaction = try await session.viewer.redaction(for: session.document)
      let events = redaction.events
      await reload()
      for await event in events {
        switch event {
        case .applied: await reload()
        case .pendingChanged: await reload(refresh: false)
        }
      }
    } catch {
      if !Task.isCancelled { failure = error.localizedDescription }
    }
  }

  private func reload(refresh: Bool = true) async {
    do {
      let annotations = try await session.viewer.annotations(for: session.document)
      let redaction = try await session.viewer.redaction(for: session.document)
      if refresh { try await annotations.refresh() }
      let status = try await annotations.status()
      try Task.checkCancellation()
      guard status == .ready else {
        review = Review(marks: [], records: [])
        failure = "Can't load marks."
        return
      }
      let current = try await redaction.pending()
      var allowed = Set<AnnotationRef>()
      for mark in current where try await redaction.canUnmark(mark.annotationRef) {
        allowed.insert(mark.annotationRef)
      }
      try Task.checkCancellation()
      let refs = Set(current.map(\.annotationRef))
      let records = try await annotations.list().filter { refs.contains($0.annotationRef) }
      try Task.checkCancellation()
      review = Review(marks: current, records: Set(records))
      removable = allowed
    } catch {
      if Task.isCancelled { return }
      review = Review(marks: [], records: [])
      failure = error.localizedDescription
    }
  }

  private func remove(_ mark: RedactionMark, from redaction: RedactionCapability) async throws {
    // A mark that can't go is reported here, and not thrown.
    let result = try await redaction.unmark([mark.annotationRef])
    try Task.checkCancellation()
    if !result.failed.isEmpty || !result.skipped.isEmpty { failure = "Review remaining marks." }
  }

  private func prepare(
    _ shown: Review, with redaction: RedactionCapability
  ) async throws {
    let allowed = try await redaction.canApply()
    try Task.checkCancellation()
    guard !shown.marks.isEmpty, allowed else {
      failure = "You can't apply these marks."
      return
    }

    let refs = Set(shown.marks.map(\.annotationRef))
    guard Set(shown.records.map(\.annotationRef)) == refs else {
      failure = "Reload the marks and review them again."
      return
    }

    guard try await reviewOnPages(
      session.document, session.viewer, shown.marks, shown.records
    ) else { return }

    try Task.checkCancellation()
    let affected = try await annotationsUnder(Array(refs))
    try Task.checkCancellation()
    let pending = try await redaction.pending()
    try Task.checkCancellation()

    guard review == shown, pending == shown.marks else {
      failure = "The marks changed. Review them again."
      await reload()
      return
    }

    confirmed = shown
    collateral = Set(affected)
    isConfirming = true
  }

  private func apply(_ approved: Review) async throws {
    let refs = approved.marks.map(\.annotationRef)
    let affected = try await annotationsUnder(refs)
    try Task.checkCancellation()
    guard !refs.isEmpty, Set(affected) == collateral, review == approved else {
      failure = "Review the marks again."
      await reload()
      return
    }
    let copy = try await makeCopy(session.document, session.viewer) { marks, records in
      marks == approved.marks && records == approved.records
    }
    try Task.checkCancellation()
    present(copy)
  }

  private func run(
    _ action: @escaping @MainActor (RedactionCapability) async throws -> Void
  ) {
    guard operation == nil else { return }
    operation = Task { @MainActor in
      defer { if !Task.isCancelled { operation = nil } }
      do {
        try Task.checkCancellation()
        failure = nil
        let redaction = try await session.viewer.redaction(for: session.document)
        try Task.checkCancellation()
        try await action(redaction)
      } catch {
        guard !Task.isCancelled else { return }
        failure = "That didn't work: \(error.localizedDescription)"
      }
    }
  }
}
