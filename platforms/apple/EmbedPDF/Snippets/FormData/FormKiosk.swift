import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

// Give each visitor a new view identity. Keep it until receipt or confirmed discard.
@MainActor
struct FormKiosk: View {
  let blankForm: Data
  let names: Set<String>  // Expected text fields in this registration form.
  let submit: @MainActor (UUID, String) async throws -> Void

  @State private var visitor = UUID()

  var body: some View {
    Registration(blank: blankForm, names: names, submit: submit) {
      visitor = UUID()
    }
    .id(visitor)
  }
}

@MainActor
private struct Registration: View {
  @State private var reader = PDFReaderModel(
    features: [.forms],
    configure: { $0.scope(["doc.open", "doc.render", "doc.annotate.read", "doc.forms.read", "doc.forms.fill"]) })
  let blank: Data
  let names: Set<String>
  let submit: @MainActor (UUID, String) async throws -> Void
  let start: () -> Void

  private enum Action: Equatable {
    case open, next, show(String), review, clear, send, idle
  }
  private enum Problem: Error { case unavailable }
  @State private var action = Action.open
  @State private var ready = false
  @State private var done = false
  @State private var missing: [FormField] = []
  @State private var question = ""
  @State private var progress = ""
  @State private var message = ""
  @State private var refused: Set<String> = []
  @State private var failed = false
  @State private var original: String?
  @State private var changed = false
  @State private var discarding = false
  @State private var clearing = false
  @State private var review: [String: String]?
  @State private var pending: (id: UUID, json: String)?

  var body: some View {
    VStack {
      if ready && !done {
        PDFReaderView(model: reader)
          .disabled(action != .idle || clearing || review != nil)
          .frame(height: review == nil ? nil : 0)
          .accessibilityHidden(review != nil)
      }
      if done {
        Text("Thank you!")
        Button("Start", action: start)
      } else if let review {
        Text(discarding ? "Check what you will discard." : "Check every answer before sending.")
        List(names.sorted(), id: \.self) { name in
          Text("\(name)  \(review[name] ?? "")")
        }
        if pending == nil && action == .idle { Button("Edit") { self.review = nil } }
        if discarding {
          Button("Discard answers", role: .destructive) { clearing = true }
            .confirmationDialog("Discard all your answers?", isPresented: $clearing) {
              Button("Discard", role: .destructive, action: start)
            }
        } else {
          Button(pending == nil ? "Submit" : "Check receipt or retry") { action = .send }
            .disabled(action != .idle)
        }
      } else if ready {
        Text(question)
        Text(progress)
        HStack {
          Button("Clear") { action = .clear }.disabled(!changed)
          Menu("Missing") {
            ForEach(missing, id: \.fieldRef) { field in
              Button(field.name) { action = .show(field.name) }
            }
          }.disabled(missing.isEmpty)
          Button("Next") { action = .next }
          Button("Review") { action = .review }
        }
        .disabled(action != .idle)
      }
      if !done && (failed || !refused.isEmpty) {
        Text("Check for answers that didn't save. " + refused.sorted().joined(separator: ", "))
      }
      if !done { Text(message) }
    }
    .controlSize(.large)
    .task(id: action) { [action] in await perform(action) }
    .task(id: ready && !done) { if ready && !done { await follow() } }
    .onChange(of: session?.form?.error) { if session?.form?.error != nil { failed = true } }
  }

  private var session: PDFReaderModel.Session? {
    if case let .ready(session) = reader.phase { return session }
    return nil
  }

  private func follow() async {
    guard let session else { failed = true; return }
    do {
      let form = try await session.viewer.form(for: session.document)
      let events = form.events
      try await count(form)
      for await event in events {
        try Task.checkCancellation()
        switch event {
        case let .validationRejected(field, _): refused.insert(field.name)
        case let .valueChanged(field, _):
          refused.remove(field.name)
          try await count(form)
        case .resynced: try await count(form)
        case let .focusChanged(field, _): question = field?.name ?? ""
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

  private func perform(_ request: Action) async {
    guard request != .idle else { return }
    defer { action = .idle }
    message = ""
    do {
      try Task.checkCancellation()
      if request == .open, case .idle = reader.phase { await reader.open(blank) }
      try Task.checkCancellation()
      guard let session, let layer = session.form else { throw Problem.unavailable }
      let form = try await session.viewer.form(for: session.document)
      if request == .send {
        if pending == nil {
          guard let review else { throw Problem.unavailable }
          let bytes = try JSONEncoder().encode(review)
          pending = (UUID(), String(decoding: bytes, as: UTF8.self))
        }
        guard let pending else { throw Problem.unavailable }
        do {
          try await form.updateSettings(FormSettingsPatch(fillable: FormFillable.none))
          guard try await form.settings().fillable == FormFillable.none else { throw Problem.unavailable }
          try Task.checkCancellation()
          try await submit(pending.id, pending.json)
        } catch {
          message = "Receipt unconfirmed."
          do {
            try await form.updateSettings(FormSettingsPatch(fillable: .all))
            guard try await form.settings().fillable == .all else { throw Problem.unavailable }
          } catch {
            message += " Couldn't restore the form controls."
          }
          return
        }
        done = true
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
        original = try await form.exportValues()
        try await count(form)
        ready = true
      case .next:
        let moved = try await form.focusNext(FormFocusNextOptions(empty: true, wrap: true))
        if !moved {
          message = "Couldn't focus another empty text box. Check Missing."
        }
      case .show(let name):
        guard let field = fields.first(where: { $0.name == name }),
          let box = field.widgets.first else { throw Problem.unavailable }
        let stage = try await session.viewer.stage(for: session.document)
        try await stage.reveal(box.page, options: StageRevealOptions(rect: box.bounds))
        let moved = try await form.focus(field.fieldRef)
        if !moved { message = "Tap \(name) to edit." }
      case .review, .clear:
        try await count(form)
        let check = try await form.validateValues()
        guard check.valid || request == .clear, layer.error == nil, layer.lastRejection == nil else {
          message = "Correct missing or refused answers first."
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
        discarding = request == .clear
        review = answers
      default: break
      }
    } catch {
      message = pending == nil ? "Couldn't check the form. Ask for help." : "Receipt unconfirmed."
    }
  }
}
