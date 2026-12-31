// Turn marking on and off, list the marks, go to one, remove one or all, and confirm before applying them.

import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class RedactionWork {
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  var preparing = false
  var operation: Task<Void, Never>?
  var message: String?
  var copy: Data?

  init(model: PDFReaderModel, session: PDFReaderModel.Session) {
    self.model = model
    self.session = session
  }

  var current: Bool {
    guard case let .ready(now) = model.phase else { return false }
    return now.reader === session.reader
  }
}

struct RedactionReview: View {
  let work: RedactionWork
  private var session: PDFReaderModel.Session { work.session }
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
  @State private var isConfirming = false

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
          work.message = result.failed.isEmpty && result.skipped.isEmpty ? "Removed." : "Review remaining marks."
        }
      }
        .disabled(marks.isEmpty)
      Button("Redact \(marks.count) marks…", role: .destructive) {
        let shown = review
        run(preparing: true) { try await prepare(shown, with: $0) }
      }
        .disabled(marks.isEmpty)
      if let message = work.message { Text(message) }
      if let copy = work.copy {
        Button("Inspect copy") {
          guard work.current else { return }
          present(copy)
          work.copy = nil
        }
      }
    }
    // A tap on a row with several buttons would press them all.
    .buttonStyle(.borderless)
    .disabled(work.operation != nil || !work.current || isConfirming)
    .onDisappear {
      if work.preparing { work.operation?.cancel() }
      reset()
    }
    .task(id: ObjectIdentifier(session.reader)) { await follow() }
    .task(id: ObjectIdentifier(session.reader)) {
      for await event in session.viewer.documentEvents {
        if case .pagesChanged(session.document.id) = event { await reload() }
      }
    }
    .confirmationDialog(
      "Remove this content for good?", isPresented: $isConfirming, titleVisibility: .visible,
      presenting: confirmed
    ) { approved in
      Button("Redact \(approved.marks.count) marks", role: .destructive) {
        guard work.current, review == approved else {
          work.message = "Review the marks again."
          return
        }
        let expected = collateral
        run { _ in try await apply(approved, expected: expected) }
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
    isConfirming = false
    confirmed = nil
    review = Review(marks: [], records: [])
    removable = []
    collateral = []
  }

  private func toggleMarking() async throws {
    let interaction = try await session.viewer.interaction(for: session.document)
    guard work.current else { throw CancellationError() }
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
      if !Task.isCancelled { work.message = error.localizedDescription }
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
        work.message = "Can't load marks."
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
      work.message = error.localizedDescription
    }
  }

  private func remove(_ mark: RedactionMark, from redaction: RedactionCapability) async throws {
    // A mark that can't go is reported here, and not thrown.
    let result = try await redaction.unmark([mark.annotationRef])
    try Task.checkCancellation()
    work.message = result.failed.isEmpty && result.skipped.isEmpty ? "Removed." : "Review remaining marks."
  }

  private func prepare(
    _ shown: Review, with redaction: RedactionCapability
  ) async throws {
    let allowed = try await redaction.canApply()
    try Task.checkCancellation()
    guard !shown.marks.isEmpty, allowed else {
      work.message = "You can't apply these marks."
      return
    }

    let refs = Set(shown.marks.map(\.annotationRef))
    guard Set(shown.records.map(\.annotationRef)) == refs else {
      work.message = "Reload the marks and review them again."
      return
    }

    guard work.current else { throw CancellationError() }
    try Task.checkCancellation()
    guard try await reviewOnPages(
      session.document, session.viewer, shown.marks, shown.records
    ) else { return }

    try Task.checkCancellation()
    let affected = try await annotationsUnder(Array(refs))
    try Task.checkCancellation()
    let pending = try await redaction.pending()
    try Task.checkCancellation()

    guard work.current, review == shown, pending == shown.marks else {
      work.message = "The marks changed. Review them again."
      await reload()
      return
    }

    confirmed = shown
    collateral = Set(affected)
    isConfirming = true
  }

  private func apply(_ approved: Review, expected: Set<AnnotationRef>) async throws {
    let refs = approved.marks.map(\.annotationRef)
    let affected = try await annotationsUnder(refs)
    try Task.checkCancellation()
    guard work.current, !refs.isEmpty, Set(affected) == expected else {
      work.message = "Review the marks again."
      await reload()
      return
    }
    let copy = try await makeCopy(session.document, session.viewer) { marks, records in
      work.current && marks == approved.marks && records == approved.records
    }
    guard work.current else { throw CancellationError() }
    work.copy = copy
    work.message = "Copy ready for inspection."
  }

  private func run(
    preparing: Bool = false,
    _ action: @escaping @MainActor (RedactionCapability) async throws -> Void
  ) {
    guard work.current, work.operation == nil else { return }
    guard work.copy == nil else {
      work.message = "Inspect the copy first."
      return
    }
    work.message = nil
    work.preparing = preparing
    work.operation = Task { @MainActor in
      defer {
        work.preparing = false
        work.operation = nil
      }
      do {
        try Task.checkCancellation()
        let redaction = try await session.viewer.redaction(for: session.document)
        guard work.current else { throw CancellationError() }
        try await action(redaction)
      } catch {
        guard !Task.isCancelled else { return }
        work.message = "That didn't work: \(error.localizedDescription)"
      }
    }
  }
}
