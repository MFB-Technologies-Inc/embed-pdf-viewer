import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

enum SigningProblem: Error { case checkForm, checkSignature }

struct Incomplete: Error {
  let missing: [FormField]
  let invalid: [FormInvalidValue]
}

// snippet.review
@MainActor
private struct Review: Identifiable {
  let id = UUID()
  let session: PDFReaderModel.Session
  let field: FormFieldRef
  let snapshot: FormSnapshot
  let mark: Data
  let answers: [String: String]
}
// snippet.end

@MainActor @Observable
final class SigningTurn {
  let model: PDFReaderModel
  let session: PDFReaderModel.Session
  let group: String
  private let signer: any SignatureSigner
  private let form: FormCapability
  private let signing: SignatureCapability
  private let field: FormFieldRef
  private let layer: FormLayerModel
  private var mark: Data?
  private var sealed: Review?
  private(set) var completion: SignatureCompletion?
  private(set) var actual: FormFieldRef?
  private(set) var bytes: Data?
  private(set) var checked: (pdf: Data, answers: [String: String])?
  private(set) var busy = false
  private(set) var uncertain = false
  private(set) var progress: FormValidationResult?
  private(set) var canFinish = false
  private(set) var message = ""
  fileprivate var review: Review? { didSet { if review == nil { consent = nil } } }
  fileprivate var consent: Review?
  fileprivate var refused = Set<String>()
  fileprivate var failed = false

  static func start(_ model: PDFReaderModel, group: String, signer: any SignatureSigner) async throws -> SigningTurn {
    do {
      return try await SigningTurn(model: model, group: group, signer: signer)
    } catch {
      await model.close()
      throw error
    }
  }

  private init(model: PDFReaderModel, group: String, signer: any SignatureSigner) async throws {
    guard case let .ready(session) = model.phase, let layer = session.form
    else { throw SigningProblem.checkForm }
    self.model = model
    self.session = session
    self.group = group
    self.signer = signer
    self.layer = layer
    form = try await session.viewer.form(for: session.document)
    signing = try await session.viewer.signatures(for: session.document)
    guard let info = try await signing.signature(.fqn(name: "\(group).signature")), !info.signed,
      try await signing.canSign(info.field) else { throw SigningProblem.checkSignature }
    field = info.field
  }

  var current: Bool {
    guard case let .ready(now) = model.phase else { return false }
    return now.viewer === session.viewer && now.document.id == session.document.id
  }

  private var clean: Bool {
    layer.error == nil && layer.lastRejection == nil && !session.pages.contains { page in
      layer.items(on: page.page).contains { layer.draft(for: $0) != nil }
    }
  }

  var editable: Bool { current && !busy && review == nil && completion == nil && !uncertain }

  private var operation: Task<Void, Never>?

  func cancelAndWait() async {
    review = nil
    operation?.cancel()
    await operation?.value
    review = nil
  }

  func run(_ work: @escaping @MainActor () async throws -> Void) {
    guard !busy else { return }
    busy = true
    message = ""
    operation = Task {
      defer {
        operation = nil
        busy = false
      }
      do {
        try Task.checkCancellation()
        try await work()
      } catch let problem as Incomplete {
        message = "Missing: " + problem.missing.map(\.name).joined(separator: ", ")
          + " Invalid: " + problem.invalid.map { $0.field.name }.joined(separator: ", ")
      } catch {
        if completion != nil {
          message = bytes == nil ? "Retry saving the signed document." : "Hold this copy for investigation."
        } else if uncertain {
          message = "Check the signing result before trying again."
        } else {
          message = "Check the document, answers, mark and key. Review again."
        }
      }
    }
  }

  fileprivate func watch() async {
    let events = form.events
    for await event in events {
      if Task.isCancelled { return }
      switch event {
      case let .validationRejected(field, _):
        refused.insert(field.name)
        review = nil
      case .valueChanged, .fieldUpdated, .fieldCreated, .fieldDeleted:
        review = nil
      default: break
      }
    }
  }

  fileprivate func watchTarget() async {
    for await event in signing.events {
      if Task.isCancelled { return }
      switch event {
      case .targetChanged, .filled, .cleared, .signed, .protectionChanged:
        review = nil
      default: break
      }
    }
  }

  fileprivate func follow() async {
    let changes = session.viewer.observeStateRevisions()
    await update()
    for await _ in changes {
      if Task.isCancelled { return }
      await update()
    }
  }

  fileprivate func update() async {
    do {
      guard current, try await form.status() == .ready, try await signing.status() == .ready
      else { throw SigningProblem.checkForm }
      let result = try await form.validate()
      let available = try await signing.canFinish()
      guard let info = try await signing.signature(field), let item = try await form.field(field)
      else { throw SigningProblem.checkForm }
      let allowed = try await signing.canSign(field)
      try Task.checkCancellation()
      progress = result
      canFinish = available && allowed && !item.readOnly && !info.signed
    } catch {
      guard !Task.isCancelled else { return }
      progress = nil
      canFinish = false
      if !busy { review = nil }
    }
  }

  private func refresh() async throws {
    try await form.refresh()
    guard try await form.status() == .ready, try await signing.refresh() != nil,
      try await signing.status() == .ready, try await signing.mode() == .finish,
      let info = try await signing.signature(field), !info.signed, info.fieldName == "\(group).signature",
      try await signing.canSign(field), let box = try await form.field(field),
      box.groupId == group, box.family == .signature, box.required, !box.readOnly,
      try await !signing.isBusy(), try await signing.pending() == nil, current
    else { throw SigningProblem.checkForm }
  }

  // snippet.next
  func next(_ ref: FormFieldRef) async throws {
    guard completion == nil, review == nil, !uncertain, current else { throw SigningProblem.checkForm }
    await layer.commitDrafts()
    try await refresh()
    guard clean, let missing = try await form.validate().missing.first(where: { $0.fieldRef == ref }),
      let box = try await form.widgets(of: ref).first else { throw SigningProblem.checkForm }
    let stage = try await session.viewer.stage(for: session.document)
    try Task.checkCancellation()
    guard current else { throw SigningProblem.checkForm }
    try await stage.reveal(box.page, options: StageRevealOptions(rect: box.bounds))
    guard current else { throw SigningProblem.checkForm }
    if ref == field {
      try await signing.setTarget(ref)
      guard try await signing.target() == ref else { throw SigningProblem.checkSignature }
      message = "Choose Draw signature to add your mark."
    } else {
      guard missing.family == .text, try await form.focus(ref),
        try await form.focusedField()?.fieldRef == ref else { throw SigningProblem.checkForm }
    }
  }
  // snippet.end

  fileprivate func draw(using pad: @MainActor () async throws -> Data?) async throws {
    try await refresh()
    try await signing.setTarget(field)
    do {
      guard try await signing.target() == field, let image = try await pad() else {
        if try await signing.target() == field { try await signing.setTarget(nil) }
        return
      }
      try await refresh()
      try Task.checkCancellation()
      guard try await signing.canFill(field), try await signing.target() == field, current
      else { throw SigningProblem.checkSignature }
      // snippet.mark
      mark = nil
      guard case let .filled(placed) = try await signing.place(
        .source(bytes: image), at: .field(field: field)), placed == field
      else { throw SigningProblem.checkSignature }
      mark = image
      // snippet.end
    } catch {
      if try await signing.target() == field { try await signing.setTarget(nil) }
      throw error
    }
  }

  private func read() async throws -> Review {
    try await refresh()
    let check = try await form.validateValues()
    guard check.valid else { throw Incomplete(missing: check.missing, invalid: check.invalid) }
    guard let mark, let snapshot = try await form.snapshot(), try await signing.target() == nil,
      try await signing.canFinish(), try await session.viewer.canDownload(session.document),
      clean, current else { throw SigningProblem.checkForm }
    var answers: [String: String] = [:]
    for item in snapshot.fields where item.groupId == group && item.family == .text {
      guard case let .text(value, _, _, _, false, _) = item.detail, !value.isEmpty
      else { throw SigningProblem.checkForm }
      answers[item.name] = value
    }
    guard answers.count == 3 else { throw SigningProblem.checkForm }
    return Review(session: session, field: field, snapshot: snapshot, mark: mark, answers: answers)
  }

  fileprivate func beginReview() async throws {
    await layer.commitDrafts()
    if try await signing.target() == field { try await signing.setTarget(nil) }
    let candidate = try await read()
    try await signing.reveal(field)
    guard current, clean else { throw SigningProblem.checkForm }
    review = candidate
  }

  fileprivate func confirmCorrections(_ shown: Review) async throws {
    defer { review = nil }
    let fresh = try await read()
    guard review?.id == shown.id, fresh.snapshot == shown.snapshot else { throw SigningProblem.checkForm }
    refused.removeAll()
    failed = false
  }

  // snippet.finish
  fileprivate func finish(_ approved: Review) async throws {
    defer { review = nil }
    guard current, review?.id == approved.id else { throw SigningProblem.checkForm }
    let fresh = try await read()
    try Task.checkCancellation()
    guard review?.id == approved.id, current, session.viewer === approved.session.viewer,
      session.document.id == approved.session.document.id, fresh.field == approved.field,
      fresh.snapshot == approved.snapshot, fresh.mark == approved.mark,
      clean, !failed, refused.isEmpty, completion == nil, !uncertain
    else { throw SigningProblem.checkForm }

    uncertain = true
    consent = nil
    let result = try await layer.finish(SignatureFinishOptions(field: approved.field), with: signer)
    switch result {
    case let .incomplete(missing, invalid):
      uncertain = false
      throw Incomplete(missing: missing, invalid: invalid)
    case let .signed(returned, result):
      completion = result
      actual = returned
      sealed = approved
      uncertain = false
      try await save()
    }
  }
  // snippet.end

  // snippet.save
  fileprivate func save() async throws {
    guard current else { throw SigningProblem.checkForm }
    if bytes == nil { bytes = try await session.viewer.save(session.document) }
    guard let bytes, let sealed, let completion, actual == sealed.field,
      completion.status == .completed, completion.signature.field == sealed.field,
      completion.signature.signed, completion.validationInfoError == nil,
      completion.validationInfo == nil else { throw SigningProblem.checkSignature }
    try await checkLocks(completion)
    guard current else { throw SigningProblem.checkForm }
    checked = (bytes, sealed.answers)
  }
  // snippet.end

  private func checkLocks(_ result: SignatureCompletion) async throws {
    let names = Set(["name", "city", "date"].map { "\(group).\($0)" })
    guard let lock = result.signature.fieldMdp, lock.action == .include, Set(lock.fields) == names,
      result.protection.fieldLocks.contains(where: {
        $0.signatureIndex == result.signature.index && $0.spec == lock
      }), let snapshot = try await signing.refresh(), try await signing.status() == .ready,
      snapshot.protection == result.protection, try await signing.signature(field)?.signed == true
    else { throw SigningProblem.checkSignature }
  }

  fileprivate func inspect() async throws {
    guard uncertain else { return }
    guard current else { throw SigningProblem.checkForm }
    if bytes == nil { bytes = try await session.viewer.save(session.document) }
    try await form.refresh()
    guard try await form.status() == .ready, let snapshot = try await signing.refresh(),
      try await signing.status() == .ready,
      snapshot.signatures.count == 2, try await signing.signature(field)?.signed == false,
      snapshot.signatures.filter(\.signed).map(\.fieldName) == (group == "buyer" ? [] : ["buyer.signature"]),
      try await !signing.isBusy(), try await signing.pending() == nil, current
    else { throw SigningProblem.checkSignature }
    bytes = nil
    uncertain = false
    message = "Check the date, answers and mark before reviewing again."
  }
}

@MainActor
struct SignerScreen<Reader: View>: View {
  let reader: Reader
  @Bindable var turn: SigningTurn
  let pad: @MainActor () async throws -> Data?
  @State private var replacing = false

  var body: some View {
    VStack {
      if turn.current {
        reader.disabled(!turn.editable)
      }
      if turn.failed || !turn.refused.isEmpty {
        Text("Some answers didn't save. Correct them before signing.")
      }
      if turn.uncertain {
        Button("Check result") { turn.run { try await turn.inspect() } }
      } else if turn.completion != nil {
        if turn.checked != nil {
          Text("Ready for the server to check.")
        } else {
          Button(turn.bytes == nil ? "Retry save" : "Check saved result again") {
            turn.run { try await turn.save() }
          }
        }
      } else if let review = turn.review {
        Text("Check your mark and the saved answers on the page.")
        Button("Review answers and consent") { turn.consent = review }
        Button("Edit") { turn.review = nil }
      } else if turn.editable {
        controls
      }
      Text(turn.message)
    }
    .disabled(turn.busy)
    .task { await turn.watch() }
    .task { await turn.follow() }
    .task { await turn.watchTarget() }
    .onChange(of: turn.session.form?.lastRejection) {
      if let result = turn.session.form?.lastRejection {
        turn.refused.insert(result.field.name)
        turn.review = nil
      }
    }
    .onChange(of: turn.session.form?.error) {
      if turn.session.form?.error != nil { turn.failed = true; turn.review = nil }
    }
    .onChange(of: turn.current) { if !turn.current { turn.review = nil } }
    .onDisappear { turn.review = nil }
    .sheet(item: $turn.consent) { shown in
      consent(shown).interactiveDismissDisabled()
    }
  }

  // snippet.bar
  @ViewBuilder private var controls: some View {
    if let progress = turn.progress {
      Text("\(progress.required.count - progress.missing.count) of \(progress.required.count)")
      if let first = progress.missing.first {
        Button("Next") { turn.run { try await turn.next(first.fieldRef) } }
      }
      Button("Draw signature") { replacing = true }
        .confirmationDialog("Draw a signature? This replaces any previous mark.", isPresented: $replacing) {
          Button("Draw") { turn.run { try await turn.draw(using: pad) } }
        }
      if turn.canFinish { Button("Finish") { turn.run { try await turn.beginReview() } } }
    } else {
      Button("Refresh") { turn.run { await turn.update() } }
    }
  }
  // snippet.end

  // snippet.consent
  private func consent(_ shown: Review) -> some View {
    VStack {
      ScrollView {
        VStack(alignment: .leading) {
          Text("Review \(turn.group).signature")
          ForEach(shown.answers.keys.sorted(), id: \.self) { name in
            Text("\(name)  \(shown.answers[name] ?? "")")
              .fixedSize(horizontal: false, vertical: true)
          }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
      }
      if turn.failed || !turn.refused.isEmpty {
        Text("Check the answers that didn't save. " + turn.refused.sorted().joined(separator: ", "))
        Button("Corrections checked. Review again") {
          turn.run { try await turn.confirmCorrections(shown) }
        }
      } else {
        Text("I approve this contract, these answers and my mark. Use the local date at signing.")
        Button("Agree and sign") { turn.run { try await turn.finish(shown) } }
      }
      Button("Back to form") { turn.review = nil }
    }
    .padding()
    .disabled(turn.busy)
  }
  // snippet.end
}
