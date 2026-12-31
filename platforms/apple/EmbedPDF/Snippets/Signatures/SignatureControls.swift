// snippet.session
import EmbedPDF
import EmbedPDFUI
import SwiftUI

@MainActor @Observable
final class SignatureWork {
  let session: PDFReaderModel.Session
  private(set) var completions: [SignatureCompletion] = []
  private(set) var messages: [String] = []
  private var task: Task<Void, Never>?
  private var cancellationRequested = false
  private(set) var needsReview = false

  var running: Bool { task != nil }

  func checkCancellation() throws {
    try Task.checkCancellation()
    if cancellationRequested { throw CancellationError() }
  }

  func requireReview() { needsReview = true }

  func reviewed() {
    guard !running else { return }
    needsReview = false
  }

  init(session: PDFReaderModel.Session) { self.session = session }

  func start(_ action: String, operation: @escaping @MainActor () async throws -> String) {
    guard !running, !needsReview else { return }
    cancellationRequested = false
    task = Task {
      defer { task = nil }
      do {
        try checkCancellation()
        let message = try await operation()
        report("\(action): \(message)")
      } catch {
        report("\(action): Check the document before retrying. \(error)")
      }
    }
  }

  func keep(_ result: SignatureCompletion) { completions.append(result) }
  func report(_ message: String) { messages.append(message) }

  func wait() async { await task?.value }

  func cancelAndWait() async {
    guard let task else { return }
    cancellationRequested = true
    await task.value
  }
}

struct SignatureControls<Content: View>: View {
  let work: SignatureWork
  @ViewBuilder let controls: () -> Content

  var body: some View {
    VStack {
      controls()
        .disabled(work.running || work.needsReview)
      if work.running { ProgressView() }
      if work.needsReview {
        Text("Undo outcome unknown. Check the document and history before continuing.")
      }
      List(work.messages.indices.reversed(), id: \.self) { index in
        Text(work.messages[index])
      }
    }
    .id(ObjectIdentifier(work))
  }
}
// snippet.end

// snippet.evidence
struct VerificationInformation: View {
  let work: SignatureWork
  let field: FormFieldRef
  let current: SignatureVerdict?
  let canAdd: Bool

  private func eligible(_ row: SignatureVerdict) -> Bool {
    row.signature.field == field && row.signature.kind == .signature
      && row.summary == .valid && row.persistedSummary == .valid
      && !row.invalidationPredicted && !row.longTerm.enabled && row.longTerm.provenAt != nil
  }

  var body: some View {
    VStack {
      if let current, current.signature.field == field {
        if !current.longTerm.missing.isEmpty {
          Text("Missing evidence: \(current.longTerm.missing.map { String(describing: $0.reason) }.formatted())")
        }
        if canAdd, eligible(current) {
          Button("Add verification information") {
            work.start("Evidence for \(field)") { try await addEvidence() }
          }.disabled(work.running)
        }
      } else { Text("Evidence status unknown") }
    }
  }

  private func addEvidence() async throws -> String {
    let session = work.session
    let signatures = try await session.viewer.signatures(for: session.document)
    guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
      try await signatures.status() == .ready,
      snapshot.signatures.contains(where: { $0.field == field && $0.signed })
    else { return "Check the signed field." }
    let before = try await signatures.validate(field)
    guard eligible(before), try await session.viewer.canDownload(session.document),
      try await signatures.canAddValidationInfo(), try await !signatures.isBusy()
    else { return "Check the signature, trust, evidence settings and access." }
    try work.checkCancellation()
    var message: String
    do {
      let info = try await signatures.addValidationInfo(field)
      let n = info.added
      message = "New certificates: \(n.certificates), OCSP replies: \(n.ocspResponses), lists: \(n.crls). "
      message += info.documentTimestamp == nil ? "No new timestamp." : "New document timestamp."
      message += " Save any changes."
    } catch {
      message = "Check for stored evidence before retrying. \(error)"
    }
    guard !Task.isCancelled else { return message + " Recheck the evidence." }
    do {
      let check = try await signatures.validate(field).longTerm
      message += " Enabled: \(check.enabled). Missing: \(check.missing.count)."
      if let time = check.documentTimestampedAt { message += " Covered at \(time)." }
    } catch { message += " Recheck failed: \(error)" }
    return message
  }
}
// snippet.end

// snippet.picker
struct SavedMarkPicker: View {
  let work: SignatureWork
  let assetID: String
  @State private var target: FormFieldRef?

  var body: some View {
    VStack {
      if let target {
        Button("Draw saved signature") { choose(target, asset: assetID) }
        Button("Dismiss") { choose(target, asset: nil) }
      }
    }
    .disabled(work.running)
    .task(id: work.running) {
      target = nil
      guard !work.running else { return }
      do {
        let session = work.session
        let signatures = try await session.viewer.signatures(for: session.document)
        let events = signatures.events
        try await select(signatures.target(), in: signatures)
        for await event in events {
          guard !Task.isCancelled else { return }
          if case .targetChanged = event { try await select(signatures.target(), in: signatures) }
        }
      } catch {
        guard !Task.isCancelled else { return }
        target = nil
        work.report("Can't read the target. \(error)")
      }
    }
    .onDisappear { target = nil }
  }

  private func choose(_ field: FormFieldRef, asset: String?) {
    work.start("Picker for \(field)") {
      let session = work.session
      let signatures = try await session.viewer.signatures(for: session.document)
      guard try await signatures.target() == field else { return "Choose the field again." }
      guard let asset else {
        try work.checkCancellation()
        try await signatures.setTarget(nil)
        return "Picker dismissed."
      }
      guard try await available(field, in: signatures), try await signatures.target() == field
      else { return "Check the field and mode." }
      try work.checkCancellation()
      switch try await signatures.place(.asset(assetId: asset), at: .field(field: field)) {
      case .filled(let actual):
        return actual == field ? "Mark drawn. Save the copy." : "Check which field changed."
      case .requested: return "Awaiting confirmation."
      case .signed(_, let result):
        work.keep(result)
        return "Review the signing result and save separately."
      case .placed: return "Check the page for a stamp."
      }
    }
  }

  private func select(_ field: FormFieldRef?, in signatures: SignatureCapability) async throws {
    try Task.checkCancellation()
    target = nil
    if let field, try await available(field, in: signatures), try await signatures.target() == field {
      try Task.checkCancellation()
      target = field
    }
  }

  private func available(_ field: FormFieldRef, in signatures: SignatureCapability) async throws -> Bool {
    let session = work.session
    let form = try await session.viewer.form(for: session.document)
    try await form.refresh()
    guard try await form.status() == .ready, try await form.field(field)?.family == .signature,
      let snapshot = try await signatures.refresh(), snapshot.chainValid,
      try await signatures.status() == .ready,
      let box = try await signatures.signature(field), !box.signed, try await !signatures.isBusy(),
      try await signatures.mode() == .visual, try await signatures.canFill(field)
    else { return false }
    return true
  }
}
// snippet.end

// snippet.confirmation
struct AskingScreen: View {
  let work: SignatureWork
  let signer: any SignatureSigner
  @State private var request: (field: FormFieldRef, mark: SignatureMark)?
  private enum Answer { case sign, draw, dismiss }

  var body: some View {
    VStack {
      if let request {
        Text("Sign field \(String(describing: request.field))?")
        Button("Sign") { answer(.sign) }
        Button("Draw only") { answer(.draw) }
        Button("Dismiss") { answer(.dismiss) }
      }
    }
    .disabled(work.running)
    .task {
      do {
        let session = work.session
        let signatures = try await session.viewer.signatures(for: session.document)
        for await event in signatures.events {
          guard !Task.isCancelled else { return }
          if case let .signRequested(field, mark) = event {
            guard request == nil, !work.running, !work.needsReview else {
              work.report("Request skipped. Finish the current action and choose the mark again.")
              continue
            }
            request = (field, mark)
          }
        }
      } catch {
        if !Task.isCancelled { work.report("Can't receive requests. \(error)") }
      }
    }
    .onDisappear { request = nil }
  }

  private func answer(_ answer: Answer) {
    guard !work.running, let (field, mark) = request else { return }
    request = nil
    work.start("Request for \(field)") {
      let session = work.session
      let signatures = try await session.viewer.signatures(for: session.document)
      if answer == .dismiss {
        if try await signatures.target() == field {
          try work.checkCancellation()
          try await signatures.setTarget(nil)
        }
        return "Request dismissed."
      }
      guard let snapshot = try await signatures.refresh(), snapshot.chainValid,
        try await signatures.status() == .ready, try await signatures.mode() == .ask,
        let box = try await signatures.signature(field), !box.signed,
        try await !signatures.isBusy()
      else { return "Review the field again." }
      if answer == .sign {
        guard let form = session.form, try await signatures.canSign(field),
          try await session.viewer.canDownload(session.document)
        else { return "Check form, signing and download access." }
        try work.checkCancellation()
        let result = try await form.sign(SignatureSignInput(field: field, mark: mark), with: signer)
        work.keep(result)
        guard result.signature.signed, result.signature.field == box.field, result.status == .completed
        else { return "Review the completion before saving." }
        var message = "Signed. Save and check the copy."
        if let failure = result.validationInfoError { message += " Check evidence: \(failure.detail)" }
        return message
      }
      guard try await signatures.canFill(field) else { return "Can't fill this field." }
      try work.checkCancellation()
      try await signatures.fill(field, with: mark)
      return "Review the mark before saving."
    }
  }
}
// snippet.end

// snippet.warning
struct SignatureGuard: View {
  let work: SignatureWork
  let current: [SignatureVerdict]?
  let canUndo: Bool
  @State private var announce = false

  var body: some View {
    VStack {
      if let current {
        let names = current.filter(\.invalidationPredicted).map(\.signature.fieldName)
        if !names.isEmpty {
          Text("Saving would break signatures in \(names.formatted()).")
          Button("Undo last edit") {
            if canUndo { work.start("Undo") { try await undoLastEdit() } }
          }.disabled(work.running || !canUndo)
        }
      } else { Text("Signature risk unknown. Check before saving.") }
    }
    .alert("An edit put a signature at risk", isPresented: $announce) {
      Button("Review changes", role: .cancel) {}
    }
    .task {
      do {
        let session = work.session
        let signatures = try await session.viewer.signatures(for: session.document)
        for await event in signatures.events {
          guard !Task.isCancelled else { return }
          if case .invalidationPredicted = event { announce = true }
        }
      } catch {
        if !Task.isCancelled { work.report("Can't receive warnings. \(error)") }
      }
    }
    .onDisappear { announce = false }
  }

  private func undoLastEdit() async throws -> String {
    let session = work.session
    let history = try await session.viewer.history(for: session.document)
    guard try await history.canUndo() else { return "Nothing to undo." }
    let events = history.events
    try work.checkCancellation()
    try await history.undo()
    let outcome = await withTaskGroup(of: HistoryEvent?.self) { group in
      group.addTask {
        for await event in events {
          switch event {
          case .undone(_, false, _), .undoFailed(_, false, _, _): return event
          default: continue
          }
        }
        return nil
      }
      group.addTask {
        try? await Task.sleep(for: .seconds(5))
        return nil
      }
      defer { group.cancelAll() }
      return await group.next() ?? nil
    }
    switch outcome {
    case .undone(_, _, 0): return "Undo applied. Check the document and its new verdicts."
    case let .undone(_, _, skipped): return "Undo skipped \(skipped) part(s). Check the document."
    case let .undoFailed(_, _, reason, error): return "Undo failed. \(reason) \(error.message)"
    default:
      work.requireReview()
      return "Undo outcome unknown. Check the document and history before continuing."
    }
  }
}
// snippet.end
