// A form-filling kiosk: fill in, see what's left, submit, and start over for the next person.

import EmbedPDF
import EmbedPDFModels
import EmbedPDFUI
import SwiftUI

struct FormKiosk: View {
  let blankForm: Data
  /// Sends the values, JSON by field name, to your server.
  let submit: (String) async throws -> Void

  @State private var reader = PDFReaderModel(
    features: [.forms],
    configure: { $0.scope(["doc.open", "doc.render", "doc.forms.read", "doc.forms.fill"]) })
  @State private var progress = ""
  /// The required fields that still need an answer.
  @State private var missing: [FormField] = []
  /// The name of the field with the cursor.
  @State private var question: String?
  @State private var isDone = false
  @State private var problem: String?
  @State private var busy = false
  /// The answers the form refused, by field name, each until its field takes another one.
  @State private var refused: [String: String] = [:]
  /// Whether a write ever failed. The model's `error` forgets it when a later write lands.
  @State private var writeFailed = false
  @State private var isAsking = false
  /// Goes up for each person; a new one opens the blank form again.
  @State private var visitor = 0

  var body: some View {
    PDFReaderView(model: reader)
      .safeAreaInset(edge: .top) {
        // Always there, so that the page doesn't move when the cursor enters a field.
        Text(question ?? " ").font(.headline).padding().frame(maxWidth: .infinity).background(.bar)
      }
      .overlay {
        if isDone {
          VStack(spacing: 16) {
            Text("Thank you!").font(.largeTitle)
            Button("Start") { visitor += 1 }.buttonStyle(.borderedProminent)
          }
          .frame(maxWidth: .infinity, maxHeight: .infinity)
          .background(.background)
        }
      }
      .safeAreaInset(edge: .bottom) {
        HStack {
          Text(problem ?? progress)
          Spacer()
          Button("Clear") { visitor += 1 }
          Menu("Missing") {
            ForEach(missing, id: \.fieldRef) { field in
              Button(field.alternateName ?? field.name) { act { try await show(field, $0, $1) } }
            }
          }
          .disabled(missing.isEmpty)
          .fixedSize()
          Button("Next empty field") { act { try await nextEmptyField($0, $1) } }
          Button("Submit") { act { try await send($0, $1) } }
            .buttonStyle(.borderedProminent)
        }
        .disabled(busy || isDone)
        .padding()
        .background(.bar)
      }
      .confirmationDialog("Submit it as it is?", isPresented: $isAsking, titleVisibility: .visible) {
        Button("Submit anyway") { act { try await submitAnswers($0, $1) } }
        Button("Go back", role: .cancel) {}
      } message: {
        Text(
          ((refused.isEmpty ? [] : ["The form doesn't have these answers:"]) + refused.values.sorted()
            + (writeFailed ? ["Something couldn't be saved earlier. Check your answers."] : []))
            .joined(separator: "\n"))
      }
      .onChange(of: writeError) { if writeError != nil { writeFailed = true } }
      .task(id: visitor) { await run() }
  }

  private var writeError: PDFError? {
    if case let .ready(session) = reader.phase { session.form?.error } else { nil }
  }

  /// Opens the form and keeps the count of required fields right.
  private func run() async {
    (refused, writeFailed, isAsking, problem, question) = ([:], false, false, nil, nil)
    await reader.open(blankForm, name: "Registration")
    guard case let .ready(session) = reader.phase,
      let form = try? await session.viewer.form(for: session.document)
    else { return }
    let events = form.events
    try? await form.updateSettings(FormSettingsPatch(fillable: .all))
    try? await form.refresh()
    await count(form)
    isDone = false
    for await event in events {
      switch event {
      case let .valueChanged(field, _):
        refused[field.name] = nil
        problem = nil
        await count(form)
      case .resynced: await count(form)
      case let .focusChanged(field, _): question = field.map { $0.alternateName ?? $0.name }
      case let .validationRejected(field, messages):
        // With JavaScript on, `messages` isn't a reason to show: use only a text of your own.
        let reason = messages.first ?? "That value doesn't fit."
        refused[field.name] = "“\(field.alternateName ?? field.name)”: \(reason)"
        problem = refused[field.name]
      default: break
      }
    }
  }

  private func count(_ form: FormCapability) async {
    guard let check = try? await form.validate() else { return }
    missing = check.missing
    let done = check.required.count - check.missing.count
    progress = "\(done) of \(check.required.count) required fields filled in"
  }

  private func nextEmptyField(_ session: PDFReaderModel.Session, _ form: FormCapability) async throws {
    // Text in an open editor isn't in the form yet, so its field would still count as empty.
    await session.form?.commitDrafts()
    _ = try await form.focusNext(FormFocusNextOptions(empty: true, wrap: true))
  }

  private func send(_ session: PDFReaderModel.Session, _ form: FormCapability) async throws {
    await session.form?.commitDrafts()
    // What didn't land is gone from a box whose page has scrolled away, and nothing else says so.
    if !refused.isEmpty || writeFailed || writeError != nil || session.form?.lastRejection != nil {
      writeFailed = writeFailed || writeError != nil
      isAsking = true
      return
    }
    try await submitAnswers(session, form)
  }

  private func submitAnswers(_ session: PDFReaderModel.Session, _ form: FormCapability) async throws {
    let check = try await form.validateValues()
    guard check.valid else {
      let field = check.missing.first ?? check.invalid.first?.field
      problem = field.map { "Please check “\($0.alternateName ?? $0.name)”" }
      if let field { try await show(field, session, form) }
      return
    }
    // Doesn't say which box is checked in a checkbox field with several.
    try await submit(try await form.exportValues())
    // "Start" opens the blank form again, which leaves nothing of this person's behind.
    isDone = true
    try? await form.updateSettings(FormSettingsPatch(fillable: FormFillable.none))
    try? await form.refresh()
  }

  private func show(
    _ field: FormField, _ session: PDFReaderModel.Session, _ form: FormCapability
  ) async throws {
    if let widget = field.widgets.first?.annotationRef, let anchor = try await form.widgetAnchor(widget) {
      let stage = try await session.viewer.stage(for: session.document)
      try await stage.reveal(anchor.page, options: StageRevealOptions(rect: anchor.bounds))
    }
    _ = try await form.focus(field.fieldRef)
  }

  private func act(
    _ work: @escaping @MainActor (PDFReaderModel.Session, FormCapability) async throws -> Void
  ) {
    guard case let .ready(session) = reader.phase, !busy else { return }
    problem = nil
    busy = true
    Task {
      defer { busy = false }
      do {
        try await work(session, try await session.viewer.form(for: session.document))
      } catch {
        problem = "That didn't work. Please try again."
      }
    }
  }
}
