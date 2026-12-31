import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// The attendant keeps one visit per authenticated registration.
@MainActor @Observable
final class Visit {
  let id: UUID
  let reader = PDFReaderModel(
    features: [.forms],
    configure: { $0.scope(["doc.open", "doc.render", "doc.annotate.read", "doc.forms.read", "doc.forms.fill"]) })
  let blank: Data
  let names: Set<String>
  let store: (StoredSubmission) throws -> Void
  let submit: @MainActor (UUID, String) async throws -> Void
  private(set) var unlocked = false
  private(set) var ended = false

  init(id: UUID, blank: Data, names: Set<String>, store: @escaping (StoredSubmission) throws -> Void,
    submit: @escaping @MainActor (UUID, String) async throws -> Void
  ) {
    self.id = id
    self.blank = blank
    self.names = names
    self.store = store
    self.submit = submit
  }

  fileprivate func admit() {
    if action == .idle, !ended, !storageUncertain { unlocked = true }
  }
  func lock() { unlocked = false }

  fileprivate func end() async {
    lock()
    ended = true
    await reader.close()
  }

  fileprivate enum Action: Equatable {
    case open, next, show(String), review, recheck, discard, send, idle
  }
  private enum Problem: Error { case unavailable }
  fileprivate var action = Action.idle
  fileprivate var ready = false
  fileprivate var labels: [String: String] = [:]
  fileprivate var missing: [FormField] = []
  fileprivate var question = ""
  fileprivate var progress = ""
  fileprivate var message = ""
  fileprivate var refused: Set<String> = []
  fileprivate var failed = false
  fileprivate var original: String?
  fileprivate var changed = false
  fileprivate var review: [String: String]?
  fileprivate var pending: StoredSubmission?
  private(set) var storageUncertain = false

  fileprivate var hasDrafts: Bool {
    guard let session, let layer = session.form else { return false }
    return session.pages.contains { page in
      layer.items(on: page.page).contains { layer.draft(for: $0) != nil }
    }
  }

  fileprivate var troubled: Bool {
    failed || !refused.isEmpty || session?.form?.error != nil || session?.form?.lastRejection != nil
  }

  fileprivate var session: PDFReaderModel.Session? {
    if case let .ready(session) = reader.phase { return session }
    return nil
  }

  fileprivate func follow() async {
    guard let session else { failed = true; return }
    do {
      let form = try await session.viewer.form(for: session.document)
      let events = form.events
      try await count(form)
      for await event in events {
        try Task.checkCancellation()
        switch event {
        case let .validationRejected(field, _): refused.insert(field.name)
        case .valueChanged, .resynced: try await count(form)
        case let .focusChanged(field, _): question = field?.alternateName ?? field?.name ?? ""
        default: break
        }
      }
    } catch {
      if !Task.isCancelled { failed = true }
    }
  }

  private func count(_ form: FormCapability) async throws {
    guard try await form.status() == .ready else { throw Problem.unavailable }
    let check = try await form.validate()
    let json = try await form.exportValues()
    try Task.checkCancellation()
    changed = json != original
    missing = check.missing
    progress = "\(check.required.count - missing.count) of \(check.required.count) required"
  }

  fileprivate func run(_ request: Action) {
    guard unlocked, action == .idle else { return }
    action = request
    Task { await perform(request) }
  }

  private func perform(_ request: Action) async {
    defer { action = .idle }
    message = ""
    do {
      guard unlocked else { return }
      if request == .discard, pending == nil { await end(); return }
      if request == .open {
        switch reader.phase {
        case .idle:
          await reader.open(blank)
        case .ready:
          break
        default:
          throw Problem.unavailable
        }
      }
      guard let session, let layer = session.form,
        try await session.viewer.allows(.annotateRead, in: session.document)
      else { throw Problem.unavailable }
      let form = try await session.viewer.form(for: session.document)
      if request == .send {
        do {
          try await send(form)
        } catch {
          if pending == nil, !storageUncertain {
            try await form.updateSettings(FormSettingsPatch(fillable: .all))
            guard try await form.settings().fillable == .all else { throw Problem.unavailable }
          }
          throw error
        }
        return
      }
      await layer.commitDrafts()
      try await form.refresh()
      let fields = try await form.fields()
      guard try await form.status() == .ready, !names.isEmpty, fields.count == names.count,
        Set(fields.map(\.name)) == names else { throw Problem.unavailable }
      for field in fields {
        guard case .text(_, _, _, _, false, _) = field.detail, !field.noExport,
          !field.readOnly, field.widgets.first?.annotationRef != nil, try await form.canFill(field.fieldRef)
        else { throw Problem.unavailable }
      }
      try Task.checkCancellation()
      switch request {
      case .open:
        guard fields.allSatisfy({ field in
          if case .text("", _, _, _, _, _) = field.detail { return true }
          return false
        }) else { throw Problem.unavailable }
        for field in fields { labels[field.name] = field.alternateName ?? field.name }
        original = try await form.exportValues()
        try await count(form)
        ready = true
      case .next:
        let moved = try await form.focusNext(FormFocusNextOptions(empty: true, wrap: true))
        let focused = try await form.focusedField()
        if !moved || focused == nil {
          message = "Couldn't focus another empty text box. Check Missing."
        }
      case .show(let name):
        guard let field = try await form.validate().missing.first(where: { $0.name == name }),
          let box = try await form.widgets(of: field.fieldRef).first else { throw Problem.unavailable }
        let stage = try await session.viewer.stage(for: session.document)
        try Task.checkCancellation()
        try await stage.reveal(box.page, options: StageRevealOptions(rect: box.bounds))
        let moved = try await form.focus(field.fieldRef)
        let focused = try await form.focusedField()
        if !moved || focused?.fieldRef != field.fieldRef {
          message = "Tap \(field.alternateName ?? name) to edit."
        }
      case .review, .recheck:
        try await count(form)
        let check = try await form.validateValues()
        guard check.valid, !hasDrafts, layer.error == nil, layer.lastRejection == nil else {
          message = "Correct missing or refused answers, then check again."
          return
        }
        let json = try await form.exportValues()
        let answers = try JSONDecoder().decode([String: String].self, from: Data(json.utf8))
        guard Set(answers.keys).isSubset(of: names) else { throw Problem.unavailable }
        for field in fields {
          guard case let .text(value, _, _, _, _, _) = field.detail,
            value == (answers[field.name] ?? "") else { throw Problem.unavailable }
        }
        try Task.checkCancellation()
        guard !hasDrafts, layer.error == nil, layer.lastRejection == nil else { throw Problem.unavailable }
        if request == .recheck {
          guard answers == review else { review = nil; throw Problem.unavailable }
          failed = false
          refused.removeAll()
        }
        review = answers
      default: break
      }
    } catch {
      message = pending == nil ? "Couldn't check the form. Ask for help." : "Receipt unconfirmed."
    }
  }

  // snippet.send
  private func send(_ form: FormCapability) async throws {
    if pending == nil {
      guard let review, !troubled, !hasDrafts else { throw Problem.unavailable }
      try await form.updateSettings(FormSettingsPatch(fillable: FormFillable.none))
      guard try await form.settings().fillable == FormFillable.none,
        try await answers(in: form) == review, try await form.validateValues().valid,
        !troubled, !hasDrafts, unlocked else { throw Problem.unavailable }
      let json = String(decoding: try JSONEncoder().encode(review), as: UTF8.self)
      let request = StoredSubmission(id: id, json: json)
      do {
        try store(request)
        pending = request
      } catch {
        storageUncertain = true
        lock()
        throw error
      }
    }
    guard let pending, unlocked else { throw Problem.unavailable }
    lock()
    try await retrySubmission(pending, submit: submit)
    await end()
  }
  // snippet.end

  private func answers(in form: FormCapability) async throws -> [String: String] {
    try await form.refresh()
    guard try await form.status() == .ready else { throw Problem.unavailable }
    return try JSONDecoder().decode([String: String].self, from: Data(try await form.exportValues().utf8))
  }
}

// snippet.recover
struct StoredSubmission: Codable {
  let id: UUID
  let json: String
}

@MainActor
func retrySubmission(
  _ saved: StoredSubmission,
  submit: @MainActor (UUID, String) async throws -> Void
) async throws {
  try Task.checkCancellation()
  try await submit(saved.id, saved.json)
}
// snippet.end

// snippet.session
@MainActor @Observable
final class FrontDesk {
  private(set) var active: Visit?

  func leave() {
    active?.lock()
    active = nil
  }

  // Called by the attendant after checking who is at the desk.
  func admit(_ visit: Visit) {
    leave()
    guard !visit.ended, visit.action == .idle else { return }
    if visit.storageUncertain {
      active = visit
      return
    }
    visit.admit()
    if visit.unlocked { active = visit }
  }
}
// snippet.end

// snippet.gate
@MainActor
struct FormKiosk: View {
  @Environment(\.scenePhase) private var scene
  let desk: FrontDesk

  var body: some View {
    ZStack {
      if let visit = desk.active, visit.unlocked, scene == .active {
        Registration(visit: visit)
          .id(ObjectIdentifier(visit))
      } else if let visit = desk.active, visit.storageUncertain,
        !visit.ended, scene == .active {
        LockedVisit(visit: visit)
          .id(ObjectIdentifier(visit))
      } else {
        Text("Locked. Please see the attendant.")
      }
    }
    .onChange(of: scene) { if scene != .active { desk.leave() } }
    .onDisappear { desk.leave() }
  }
}

@MainActor
private struct LockedVisit: View {
  let visit: Visit
  @State private var ending = false

  var body: some View {
    VStack {
      Text("Locked. Please see the attendant.")
      Button("End visit") { ending = true }
        .alert("End this visit?", isPresented: $ending) {
          Button("End visit", role: .destructive) {
            Task {
              guard visit.storageUncertain, !visit.ended else { return }
              await visit.end()
            }
          }
          Button("Cancel", role: .cancel) {}
        } message: {
          Text("The reader will close. The attendant must still check whether your answers were saved.")
        }
    }
  }
}
// snippet.end

@MainActor
private struct Registration: View {
  let visit: Visit
  @State private var clearing = false

  var body: some View {
    VStack {
      if let review = visit.review {
        Text("Check every saved answer, including blanks.")
        List(visit.names.sorted(), id: \.self) { name in
          Text("\(visit.labels[name] ?? name)  \(review[name] ?? "")")
        }
        if visit.pending != nil {
          Button("Check receipt or retry") { visit.run(.send) }
        } else {
          Button("Edit") { visit.review = nil }
          if visit.troubled {
            Button("These saved answers are correct") {
              visit.run(.recheck)
            }
          } else {
            Button("Submit") { visit.run(.send) }.disabled(visit.hasDrafts)
          }
        }
      } else if visit.ready {
        Text(visit.question)
        if let session = visit.session {
          PDFReaderView(model: visit.reader)
            .id(session.document.id)
            .id(ObjectIdentifier(session.viewer))
        }
        Text(visit.progress)
        HStack {
          Menu("Missing") {
            ForEach(visit.missing, id: \.fieldRef) { field in
              Button(field.alternateName ?? field.name) { visit.run(.show(field.name)) }
            }
          }.disabled(visit.missing.isEmpty)
          Button("Next") { visit.run(.next) }
          Button(visit.troubled ? "Check corrections" : "Review") { visit.run(.review) }
        }
      }
      if visit.pending == nil {
        if visit.troubled {
          Text("Check answers that didn't save. " + visit.refused.sorted().joined(separator: ", "))
        }
        Button("Clear") { clearing = true }
          .disabled(!visit.changed && !visit.hasDrafts && !visit.troubled)
        Button("End visit") { clearing = true }
      }
      Text(visit.message)
    }
    .disabled(visit.action != .idle || clearing)
    .overlay {
      if clearing {
        VStack {
          Text("Discard all saved answers and unsaved typing?")
          Button("Discard", role: .destructive) { clearing = false; visit.run(.discard) }
          Button("Cancel") { clearing = false }
        }
        .padding()
        .background(.regularMaterial)
      }
    }
    .controlSize(.large)
    .onDisappear { visit.lock() }
    .onAppear { if !visit.ready { visit.run(.open) } }
    .task(id: visit.ready) { if visit.ready { await visit.follow() } }
    .onChange(of: visit.session?.form?.lastRejection) {
      if let result = visit.session?.form?.lastRejection { visit.refused.insert(result.field.name) }
    }
    .onChange(of: visit.session?.form?.error) { if visit.session?.form?.error != nil { visit.failed = true } }
  }
}
