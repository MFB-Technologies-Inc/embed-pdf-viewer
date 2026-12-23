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
  @State private var problem: String?
  @State private var busy = false
  /// Why an answer was refused, by field name, until another one lands or the visitor has been told.
  @State private var refused: [String: String] = [:]
  /// The failed write the visitor has been told about.
  @State private var toldError: PDFError?
  /// Goes up for each person; a new one opens the blank form again.
  @State private var visitor = 0

  var body: some View {
    PDFReaderView(model: reader)
      .safeAreaInset(edge: .bottom) {
        HStack {
          Text(problem ?? progress)
          Spacer()
          Button("Next empty field") { act { try await nextEmptyField($0, $1) } }
          Button("Submit") { act { try await send($0, $1) } }
            .buttonStyle(.borderedProminent)
        }
        .disabled(busy)
        .padding()
        .background(.bar)
      }
      .task(id: visitor) { await run() }
  }

  /// Opens the form and keeps the count of required fields right.
  private func run() async {
    (refused, toldError) = ([:], nil)
    await reader.open(blankForm, name: "Registration")
    guard case let .ready(session) = reader.phase,
      let form = try? await session.viewer.form(for: session.document)
    else { return }
    let events = form.events
    try? await form.refresh()
    await count(form)
    for await event in events {
      switch event {
      case let .valueChanged(field, _):
        refused[field.name] = nil
        await count(form)
      case .resynced: await count(form)
      case let .validationRejected(field, messages):
        refused[field.name] = messages.first ?? "That value doesn't fit."
        problem = messages.first
      default: break
      }
    }
  }

  private func count(_ form: FormCapability) async {
    guard let check = try? await form.validate() else { return }
    let done = check.required.count - check.missing.count
    progress = "\(done) of \(check.required.count) required fields filled in"
  }

  private func nextEmptyField(_ session: PDFReaderModel.Session, _ form: FormCapability) async throws {
    guard try await writeTypedText(session, form) else { return }
    _ = try await form.focusNext(FormFocusNextOptions(empty: true, wrap: true))
  }

  private func send(_ session: PDFReaderModel.Session, _ form: FormCapability) async throws {
    guard try await writeTypedText(session, form) else { return }

    let check = try await form.validateValues()
    guard check.valid else {
      let field = check.missing.first ?? check.invalid.first?.field
      problem = field.map { "Please check “\($0.alternateName ?? $0.name)”" }
      if let field { try await show(field, session, form) }
      return
    }
    try await submit(try await form.exportValues())
    // Opening the blank form again leaves nothing of this person's behind.
    visitor += 1
  }

  /// Writes the text still in open editors. `false`, with a message, when some of it didn't land.
  private func writeTypedText(
    _ session: PDFReaderModel.Session, _ form: FormCapability
  ) async throws -> Bool {
    guard let layer = session.form else { return true }
    await layer.commitDrafts()
    // Text a rule refuses, or that can't be written, goes back into its box.
    let boxes = session.pages.flatMap { layer.items(on: $0.page) }
    if let box = boxes.first(where: { layer.draft(for: $0) != nil }) {
      problem = "Please check “\(box.label)”"
      _ = try await form.focus(box.fieldRef)
      return false
    }
    // A box whose page has scrolled away has nowhere to put it back. Said once: the next tap goes on.
    if let (name, reason) = refused.first {
      refused = [:]
      problem = "“\(name)” is without your answer: \(reason)"
      return false
    }
    if let error = layer.error, error != toldError {
      toldError = error
      problem = "An answer wasn't saved. Please look through the form and enter it again."
      return false
    }
    return true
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
