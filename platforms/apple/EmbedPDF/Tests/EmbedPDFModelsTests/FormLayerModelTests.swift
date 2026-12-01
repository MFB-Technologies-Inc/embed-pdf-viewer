import CustomDump
import EmbedPDF
import EmbedPDFModels
import Foundation
import Testing

@MainActor
@Suite(.serialized, .timeLimit(.minutes(1)))
struct FormLayerModelTests {
  struct Opened {
    let viewer: PDFViewer
    let document: DocumentInfo
    let form: FormCapability
    let model: FormLayerModel
    let page0: PageRef
  }

  /// `form_fields.pdf` with the form plugin, read, and a model over it.
  func opened(validation: FormValidation = .none) async throws -> Opened {
    let viewer = try PDFViewer(ViewerConfig(interaction: true, form: FormConfig(validation: validation)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("form_fields"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let page0 = try #require(try await viewer.pages(of: document).first).page
    return Opened(
      viewer: viewer, document: document, form: form, model: FormLayerModel(form: form, signature: nil),
      page0: page0)
  }

  /// Runs `start()` and waits for its first read: a field setting the test
  /// changed first shows in `settings`.
  func started(_ opened: Opened) async throws -> Task<Void, Never> {
    try await opened.form.updateSettings(FormSettingsPatch(fields: FormFieldSettingsPatch(tint: 0.5)))
    var observing: Task<Void, Never>?
    try await expectObserved({ opened.model.settings.tint }, equals: 0.5) {
      observing = Task { await opened.model.start() }
    }
    return try #require(observing)
  }

  /// The item of the field named `name` on page 0, as the model holds it now.
  func item(_ name: String, in opened: Opened) async throws -> FormFillItem {
    let field = try #require(try await opened.form.fields().first { $0.name == name })
    return try #require(opened.model.items(on: opened.page0).first { $0.fieldRef == field.fieldRef })
  }

  @Test
  func loadsOneItemPerWidgetOnPageZero() async throws {
    let opened = try await opened()
    #expect(opened.model.items(on: opened.page0).isEmpty)
    await opened.model.load(opened.page0)
    let labels = opened.model.items(on: opened.page0).map(\.label)
    // A label is the field's alternate name when it has one, and a radio's
    // adds its own name.
    expectNoDifference(
      labels,
      [
        "Your full name", "notes", "subscribe", "colour: Red", "colour: Blue", "country", "languages", "submit",
        "quantity", "signature", "orphan",
      ])
    try await opened.viewer.destroy()
  }

  @Test
  func pressingACheckboxTogglesItOnceEachTime() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let box = try await item("subscribe", in: opened)
    #expect(try await opened.form.value(of: box.fieldRef) == .checked(checked: true))
    await opened.model.press(box)
    #expect(try await opened.form.value(of: box.fieldRef) == .checked(checked: false))
    await opened.model.press(try await item("subscribe", in: opened))
    #expect(try await opened.form.value(of: box.fieldRef) == .checked(checked: true))
    try await opened.viewer.destroy()
  }

  @Test
  func pressingARadioSelectsItsExportValue() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let field = try #require(try await opened.form.fields().first { $0.name == "colour" })
    let radios = opened.model.items(on: opened.page0).filter { $0.fieldRef == field.fieldRef }
    let other = try #require(
      radios.first { if case let .toggle(true, _, exportValue, _) = $0.control { exportValue != "Blue" } else { false } })
    guard case let .toggle(_, _, otherValue, _) = other.control else { Issue.record("no toggle"); return }
    await opened.model.press(other)
    #expect(try await opened.form.value(of: field.fieldRef) == .value(value: otherValue))
    let blue = try #require(
      opened.model.items(on: opened.page0).first {
        if case let .toggle(true, _, exportValue, _) = $0.control { exportValue == "Blue" } else { false }
      })
    await opened.model.press(blue)
    #expect(try await opened.form.value(of: field.fieldRef) == .value(value: "Blue"))
    try await opened.viewer.destroy()
  }

  @Test
  func commitTextWritesAndEmptyClears() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await opened.model.commitText("ACME", for: name)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "ACME"))
    await opened.model.commitText("", for: try await item("billing.name", in: opened))
    // The form reads a cleared text back as an empty one.
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: ""))
    #expect(try await item("billing.name", in: opened).empty)
    expectNoDifference(opened.model.lastRejection, nil)
    try await opened.viewer.destroy()
  }

  @Test
  func selectWritesComboAndList() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let country = try await item("country", in: opened)
    await opened.model.select(["DE"], for: country)
    #expect(try await opened.form.value(of: country.fieldRef) == .value(value: "DE"))
    let languages = try await item("languages", in: opened)
    await opened.model.select(["fr", "ja"], for: languages)
    #expect(try await opened.form.value(of: languages.fieldRef) == .selectedValues(values: ["fr", "ja"]))
    try await opened.viewer.destroy()
  }

  /// No form setting turns the layer to `.show`; the active tool does: one
  /// that doesn't enable `form-fill`, as the built-in zoom tool.
  @Test
  func showModeIgnoresPress() async throws {
    let opened = try await opened()
    let interaction = try await opened.viewer.interaction(for: opened.document)
    try await interaction.activateTool("zoom")
    #expect(try await opened.form.layerMode() == .show)
    let observing = try await started(opened)
    defer { observing.cancel() }
    expectNoDifference(opened.model.mode, .show)
    await opened.model.load(opened.page0)
    let box = try await item("subscribe", in: opened)
    await opened.model.press(box)
    #expect(try await opened.form.value(of: box.fieldRef) == .checked(checked: true))
    try await opened.viewer.destroy()
  }

  /// `form_fields.pdf` has no scripts, and `MaxLen` is no check the form
  /// runs: a date format given to `billing.name` is, under `.scripts`.
  @Test
  func rejectedWritePublishesLastRejection() async throws {
    let opened = try await opened(validation: .scripts)
    let field = try #require(try await opened.form.fields().first { $0.name == "billing.name" })
    _ = try await opened.form.update(field.fieldRef, FormFieldPatch(format: .date(pattern: "yyyy-mm-dd")))
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await opened.model.commitText("not a date", for: name)
    expectNoDifference(opened.model.lastRejection?.status, .rejected)
    expectNoDifference(opened.model.committedText(for: name), nil)
    #expect(try await opened.form.value(of: field.fieldRef) == .value(value: "Ada Lovelace"))
    await opened.model.commitText("2026-12-01", for: try await item("billing.name", in: opened))
    expectNoDifference(opened.model.lastRejection, nil)
    try await opened.viewer.destroy()
  }

  @Test
  func itemsRefreshAfterAnExternalSetValue() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let notes = try await item("notes", in: opened)
    #expect(notes.empty)
    let observing = try await started(opened)
    defer { observing.cancel() }
    try await expectObserved(
      { opened.model.items(on: opened.page0).first { $0.fieldRef == notes.fieldRef }?.empty }, equals: false
    ) {
      _ = try await opened.form.setValue(.value(value: "From elsewhere"), for: notes.fieldRef)
    }
    try await opened.viewer.destroy()
  }

  @Test
  func unloadCommitsPendingDraft() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("Drafted", for: name)
    expectNoDifference(opened.model.draft(for: name), "Drafted")
    opened.model.unload(opened.page0)
    #expect(opened.model.items(on: opened.page0).isEmpty)
    expectNoDifference(opened.model.draft(for: name), nil)
    let deadline = ContinuousClock.now + .seconds(5)
    while try await opened.form.value(of: name.fieldRef) != .value(value: "Drafted"), ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(20))
    }
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Drafted"))
    try await opened.viewer.destroy()
  }

  @Test
  func pageRenderedClearsCommittedText() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("ACME", for: name)
    await opened.model.commitText("ACME", for: name)
    expectNoDifference(opened.model.draft(for: name), nil)
    expectNoDifference(opened.model.committedText(for: name), "ACME")
    opened.model.pageRendered(opened.page0)
    expectNoDifference(opened.model.committedText(for: name), nil)
    try await opened.viewer.destroy()
  }
}
