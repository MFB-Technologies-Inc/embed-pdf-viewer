import CustomDump
import EmbedPDF
import EmbedPDFModels
import Foundation
import Observation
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

  /// A reference without labels is the method without claims.
  @Test func aReferenceWithoutLabelsIsTheOlderMethod() async throws {
    let opened = try await opened()
    let sign = opened.model.sign
    let finish = opened.model.finish
    let _: (SignatureSignInput, (any SignatureSigner)?) async throws -> SignatureCompletion = sign
    let _: (SignatureFinishOptions?, (any SignatureSigner)?) async throws -> SignatureFinishResult = finish
    try await opened.viewer.destroy()
  }

  /// `form_fields.pdf` with the form plugin, read, and a model over it.
  func opened(
    stage: StageConfig? = nil, annotation: String? = nil, validation: FormValidation = .none
  ) async throws -> Opened {
    let viewer = try PDFViewer(
      ViewerConfig(
        interaction: true, stage: stage, annotation: annotation, form: FormConfig(validation: validation)))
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
    try await item(name, of: opened.model, in: opened)
  }

  /// The same, as `model` holds it.
  func item(_ name: String, of model: FormLayerModel, in opened: Opened) async throws -> FormFillItem {
    let field = try #require(try await opened.form.fields().first { $0.name == name })
    return try #require(model.items(on: opened.page0).first { $0.fieldRef == field.fieldRef })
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

  /// The field itself takes writes; only the item is disabled, so the
  /// model's check is what refuses.
  @Test
  func aDisabledTextBoxTakesNoText() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    var name = try await item("billing.name", in: opened)
    name.disabled = true
    await opened.model.commitText("ACME", for: name)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Ada Lovelace"))
    expectNoDifference(opened.model.committedText(for: name), nil)
    try await opened.viewer.destroy()
  }

  @Test
  func aDisabledTextBoxTakesNoDraft() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    var name = try await item("billing.name", in: opened)
    name.disabled = true
    opened.model.setDraft("ACME", for: name)
    expectNoDifference(opened.model.draft(for: name), nil)
    await opened.model.commitDrafts()
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Ada Lovelace"))
    try await opened.viewer.destroy()
  }

  /// Disabling a box keeps new text out, not a draft typed before.
  @Test
  func aDraftTypedBeforeTheBoxWasDisabledIsStillWritten() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("ACME", for: name)
    var disabled = name
    disabled.disabled = true
    await opened.model.commitDraft(for: disabled)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "ACME"))
    expectNoDifference(opened.model.draft(for: name), nil)
    try await opened.viewer.destroy()
  }

  @Test
  func aDisabledChoiceTakesNoSelection() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    var country = try await item("country", in: opened)
    country.disabled = true
    let before = try await opened.form.value(of: country.fieldRef)
    await opened.model.select(["DE"], for: country)
    #expect(try await opened.form.value(of: country.fieldRef) == before)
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

  @Test
  func showModeIgnoresCommitTextAndSelect() async throws {
    let opened = try await opened()
    try await opened.viewer.interaction(for: opened.document).activateTool("zoom")
    let observing = try await started(opened)
    defer { observing.cancel() }
    expectNoDifference(opened.model.mode, .show)
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let country = try await item("country", in: opened)
    let before = try await opened.form.value(of: country.fieldRef)
    #expect(before != .value(value: "DE"))
    await opened.model.commitText("ACME", for: name)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Ada Lovelace"))
    expectNoDifference(opened.model.committedText(for: name), nil)
    await opened.model.select(["DE"], for: country)
    #expect(try await opened.form.value(of: country.fieldRef) == before)
    try await opened.viewer.destroy()
  }

  /// Design mode needs the annotation plugin, which moves the fields then.
  @Test
  func designModeTakesNoInput() async throws {
    let opened = try await opened(annotation: "")
    try await opened.viewer.interaction(for: opened.document).activateTool("form-edit")
    #expect(try await opened.form.layerMode() == .design)
    let observing = try await started(opened)
    defer { observing.cancel() }
    expectNoDifference(opened.model.mode, .design)
    await opened.model.load(opened.page0)
    let box = try await item("subscribe", in: opened)
    let name = try await item("billing.name", in: opened)
    let country = try await item("country", in: opened)
    let before = try await opened.form.value(of: country.fieldRef)
    #expect(before != .value(value: "DE"))
    await opened.model.press(box)
    #expect(try await opened.form.value(of: box.fieldRef) == .checked(checked: true))
    await opened.model.commitText("ACME", for: name)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Ada Lovelace"))
    expectNoDifference(opened.model.committedText(for: name), nil)
    await opened.model.select(["DE"], for: country)
    #expect(try await opened.form.value(of: country.fieldRef) == before)
    // The lent target declines when the app moves the cursor itself.
    #expect(name.annotationRef.map(opened.model.focusTargets.contains) == true)
    #expect(!(try await opened.form.focus(name.fieldRef)))
    try await opened.viewer.destroy()
  }

  /// Gives `billing.name` a date format and loads page 0; the field's item.
  /// `form_fields.pdf` has no scripts, and `MaxLen` is no check the form
  /// runs: the date format is, under `.scripts`.
  func dateOnlyName(in opened: Opened) async throws -> FormFillItem {
    let field = try #require(try await opened.form.fields().first { $0.name == "billing.name" })
    _ = try await opened.form.update(field.fieldRef, FormFieldPatch(format: .date(pattern: "yyyy-mm-dd")))
    await opened.model.load(opened.page0)
    return try await item("billing.name", in: opened)
  }

  @Test
  func rejectedWritePublishesLastRejection() async throws {
    let opened = try await opened(validation: .scripts)
    let name = try await dateOnlyName(in: opened)
    await opened.model.commitText("not a date", for: name)
    expectNoDifference(opened.model.lastRejection?.status, .rejected)
    expectNoDifference(opened.model.draft(for: name), "not a date")
    expectNoDifference(opened.model.committedText(for: name), nil)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Ada Lovelace"))
    await opened.model.commitText("2026-12-01", for: try await item("billing.name", in: opened))
    expectNoDifference(opened.model.lastRejection, nil)
    try await opened.viewer.destroy()
  }

  /// The refused text is the draft again, and committing it once more only
  /// gets the same refusal.
  @Test
  func aRefusedCommitKeepsTheText() async throws {
    let opened = try await opened(validation: .scripts)
    let name = try await dateOnlyName(in: opened)
    await opened.model.commitText("not a date", for: name)
    expectNoDifference(opened.model.draft(for: name), "not a date")
    expectNoDifference(opened.model.committedText(for: name), nil)
    expectNoDifference(opened.model.lastRejection?.status, .rejected)
    await opened.model.commitDrafts()
    expectNoDifference(opened.model.lastRejection?.status, .rejected)
    expectNoDifference(opened.model.draft(for: name), "not a date")
    expectNoDifference(opened.model.error, nil)
    try await opened.viewer.destroy()
  }

  /// The text typed while the write was in flight is newer than the refused
  /// one, so it stays the draft.
  @Test
  func aDraftTypedDuringARefusedCommitStays() async throws {
    let opened = try await opened(validation: .scripts)
    let name = try await dateOnlyName(in: opened)
    opened.model.widgetsRead = { _ in opened.model.setDraft("2026-12-01", for: name) }
    await opened.model.commitText("not a date", for: name)
    opened.model.widgetsRead = nil
    expectNoDifference(opened.model.lastRejection?.status, .rejected)
    expectNoDifference(opened.model.draft(for: name), "2026-12-01")
    try await opened.viewer.destroy()
  }

  /// The refused write lands while the newer one is still in flight: it
  /// neither brings its text back nor drops the text the newer one holds.
  @Test
  func anOlderRefusedCommitDoesNotReplaceANewerOne() async throws {
    let opened = try await opened(validation: .scripts)
    let model = opened.model
    let name = try await dateOnlyName(in: opened)
    let (newerWritten, written) = AsyncStream<Void>.makeStream()
    let (olderLanded, landed) = AsyncStream<Void>.makeStream()
    var newer: Task<Void, Never>?
    var reads = 0
    model.widgetsRead = { _ in
      reads += 1
      if reads == 1 {
        newer = Task { await model.commitText("2026-12-01", for: name) }
        for await _ in newerWritten { break }
      } else if reads == 2 {
        written.yield()
        for await _ in olderLanded { break }
      }
    }
    await model.commitText("not a date", for: name)
    expectNoDifference(model.draft(for: name), nil)
    expectNoDifference(model.committedText(for: name), "2026-12-01")
    landed.yield()
    await newer?.value
    expectNoDifference(model.draft(for: name), nil)
    expectNoDifference(model.committedText(for: name), "2026-12-01")
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "2026-12-01"))
    try await opened.viewer.destroy()
  }

  /// The same text, refused as a time and then taken as a date: the newer
  /// commit has landed when the older one does, and its text stays held.
  @Test
  func anOlderRefusedCommitKeepsTheSameTextHeld() async throws {
    let opened = try await opened(validation: .scripts)
    let model = opened.model
    let name = try await dateOnlyName(in: opened)
    _ = try await opened.form.update(name.fieldRef, FormFieldPatch(format: .time(pattern: "HH:MM")))
    var refused: FormSetValueResult?
    model.widgetsRead = { _ in
      model.widgetsRead = nil
      refused = model.lastRejection
      _ = try? await opened.form.update(name.fieldRef, FormFieldPatch(format: .date(pattern: "yyyy-mm-dd")))
      await model.commitText("2026-12-01", for: name)
    }
    await model.commitText("2026-12-01", for: name)
    expectNoDifference(refused?.status, .rejected)
    expectNoDifference(model.lastRejection, nil)
    expectNoDifference(model.draft(for: name), nil)
    expectNoDifference(model.committedText(for: name), "2026-12-01")
    try await opened.viewer.destroy()
  }

  /// The page goes and comes back before the refusal lands, whether the
  /// commit was in flight when the page went or the unload started it. A
  /// second loaded page gives the unload's commit a page to read.
  @Test(arguments: [false, true])
  func aPageReloadedBeforeARefusedCommitLandsDoesNotGetTheTextBack(unloadStartsIt: Bool) async throws {
    let viewer = try PDFViewer(ViewerConfig(interaction: true, form: FormConfig(validation: .scripts)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("report"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let pages = try await viewer.pages(of: document).prefix(2).map(\.page)
    let field = try await form.create(
      FormCreateFieldInput(family: .text, name: "date", page: pages[0], bounds: Rect(x: 40, y: 40, width: 90, height: 30)))
    _ = try await form.update(field.fieldRef, FormFieldPatch(format: .date(pattern: "yyyy-mm-dd")))
    let model = FormLayerModel(form: form, signature: nil)
    for page in pages { await model.load(page) }
    let box = try #require(model.items(on: pages[0]).first)
    model.widgetsRead = { _ in
      model.widgetsRead = nil
      if !unloadStartsIt { model.unload(pages[0]) }
      await model.load(pages[0])
    }
    if unloadStartsIt {
      model.setDraft("not a date", for: box)
      model.unload(pages[0])
      await model.commitDrafts()
    } else {
      await model.commitText("not a date", for: box)
    }
    #expect(!model.items(on: pages[0]).isEmpty)
    expectNoDifference(model.draft(for: box), nil)
    expectNoDifference(model.lastRejection?.status, .rejected)
    try await viewer.destroy()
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
    await opened.model.commitDrafts()
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Drafted"))
    try await opened.viewer.destroy()
  }

  /// The two revisions of a page, as a test sets them.
  @MainActor
  final class Revisions {
    var presented: UInt64 = 0
    var requested: UInt64 = 0
  }

  func revisedModel(_ revisions: Revisions, in opened: Opened) -> FormLayerModel {
    FormLayerModel(
      form: opened.form, signature: nil, presentedRevision: { _ in revisions.presented },
      renderRevision: { _ in revisions.requested })
  }

  /// The second text is committed while the first one's image is drawn, so
  /// that image doesn't show it.
  @Test
  func aSecondCommitKeepsItsTextUntilItsOwnImageShows() async throws {
    let opened = try await opened()
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    let notes = try await item("notes", of: model, in: opened)
    await model.commitText("ACME", for: name)
    revisions.requested = 1
    await model.commitText("Later", for: notes)
    revisions.presented = 1
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: name), nil)
    expectNoDifference(model.committedText(for: notes), "Later")
    revisions.requested = 2
    // Told again of an image it knows.
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: notes), "Later")
    revisions.presented = 2
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: notes), nil)
    try await opened.viewer.destroy()
  }

  /// The second text is committed once the first one's image was asked for,
  /// but only the second one's image shows. It has both texts.
  @Test
  func twoCommitsDrawnInOneImageGoTogether() async throws {
    let opened = try await opened()
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    let notes = try await item("notes", of: model, in: opened)
    await model.commitText("ACME", for: name)
    revisions.requested = 1
    await model.commitText("Later", for: notes)
    revisions.requested = 2
    revisions.presented = 2
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: name), nil)
    expectNoDifference(model.committedText(for: notes), nil)
    try await opened.viewer.destroy()
  }

  /// The image can show before the write call returns. No later image comes,
  /// so a text kept for its write would stay for good.
  @Test
  func aTextGoesAtItsImageWhileItsWriteRuns() async throws {
    let opened = try await opened()
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    let (gate, open) = AsyncStream<Void>.makeStream()
    model.draftWrite = { for await _ in gate { break } }
    model.setDraft("ACME", for: name)
    model.draftEnded(for: name)
    expectNoDifference(model.committedText(for: name), "ACME")
    revisions.requested = 1
    revisions.presented = 1
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: name), nil)
    open.yield()
    await model.commitDrafts()
    expectNoDifference(model.committedText(for: name), nil)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "ACME"))
    try await opened.viewer.destroy()
  }

  /// The app draws its own page images and calls only `pageRendered`, so the
  /// reader's presented revision stays 0.
  @Test
  func aTextGoesWhenTheReaderRecordsNoImages() async throws {
    let opened = try await opened()
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    revisions.requested = 1
    await model.commitText("ACME", for: name)
    expectNoDifference(model.committedText(for: name), "ACME")
    revisions.requested = 2
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: name), nil)
    try await opened.viewer.destroy()
  }

  /// The second write changes nothing and asks for no image, so the text
  /// waits for the first one's, which was asked for before the second commit.
  @Test
  func theSameTextCommittedAgainStaysUntilItsImageShows() async throws {
    let opened = try await opened()
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    await model.commitText("ACME", for: name)
    revisions.requested = 1
    await model.commitText("ACME", for: name)
    expectNoDifference(model.committedText(for: name), "ACME")
    revisions.presented = 1
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: name), nil)
    try await opened.viewer.destroy()
  }

  /// The first text's image shows while the second write runs. No other image
  /// comes, so the text goes once the write has changed nothing.
  @Test
  func theSameTextCommittedAgainGoesAfterAnImageDuringItsWrite() async throws {
    let opened = try await opened()
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    await model.commitText("ACME", for: name)
    revisions.requested = 1
    let (gate, open) = AsyncStream<Void>.makeStream()
    model.draftWrite = { for await _ in gate { break } }
    model.setDraft("ACME", for: name)
    model.draftEnded(for: name)
    revisions.presented = 1
    model.pageRendered(opened.page0)
    // Nobody knows yet that the write changes nothing.
    expectNoDifference(model.committedText(for: name), "ACME")
    open.yield()
    await model.commitDrafts()
    expectNoDifference(model.committedText(for: name), nil)
    try await opened.viewer.destroy()
  }

  /// Three commits of one text, the second's write ending last. Neither the
  /// second nor the third changes anything, so the first one's image is the
  /// only one to wait for.
  @Test
  func aTextCommittedThreeTimesGoesAtTheFirstOnesImage() async throws {
    let opened = try await opened()
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    await model.commitText("ACME", for: name)
    revisions.requested = 1
    let (gate, open) = AsyncStream<Void>.makeStream()
    model.draftWrite = { for await _ in gate { break } }
    model.setDraft("ACME", for: name)
    model.draftEnded(for: name)
    await model.commitText("ACME", for: name)
    open.yield()
    await model.commitDrafts()
    expectNoDifference(model.committedText(for: name), "ACME")
    revisions.presented = 1
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: name), nil)
    try await opened.viewer.destroy()
  }

  /// The second text is refused while the first still waits for its image. The
  /// refused text is the draft again, which the box shows, and no text is held
  /// under it, before that image or after.
  @Test
  func aRefusedSecondTextInABoxDropsTheHeldFirst() async throws {
    let opened = try await opened(validation: .scripts)
    let revisions = Revisions()
    let model = revisedModel(revisions, in: opened)
    _ = try await dateOnlyName(in: opened)
    await model.load(opened.page0)
    let name = try await item("billing.name", of: model, in: opened)
    await model.commitText("2026-12-01", for: name)
    expectNoDifference(model.committedText(for: name), "2026-12-01")
    revisions.requested = 1
    await model.commitText("not a date", for: name)
    expectNoDifference(model.lastRejection?.status, .rejected)
    expectNoDifference(model.draft(for: name), "not a date")
    expectNoDifference(model.committedText(for: name), nil)
    revisions.presented = 1
    model.pageRendered(opened.page0)
    expectNoDifference(model.committedText(for: name), nil)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "2026-12-01"))
    try await opened.viewer.destroy()
  }

  /// Without the revisions the model can't tell whose image shows.
  @Test
  func aTextHeldWithoutRevisionsGoesAtTheNextImage() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let notes = try await item("notes", in: opened)
    await opened.model.commitText("ACME", for: name)
    await opened.model.commitText("Later", for: notes)
    expectNoDifference(opened.model.committedText(for: name), "ACME")
    expectNoDifference(opened.model.committedText(for: notes), "Later")
    opened.model.pageRendered(opened.page0)
    expectNoDifference(opened.model.committedText(for: name), nil)
    expectNoDifference(opened.model.committedText(for: notes), nil)
    try await opened.viewer.destroy()
  }

  /// The form layer a reader makes follows that reader's revisions.
  @Test
  func theReadersFormKeepsATextUntilItsOwnImageShows() async throws {
    let reading = PDFReaderModel(features: [.forms])
    await reading.open(try pluginFixture("form_fields"))
    guard case let .ready(session) = reading.phase else {
      Issue.record("the document did not open: \(reading.phase)")
      return
    }
    let model = try #require(session.form)
    let reader = session.reader
    let page = try #require(session.pages.first).page
    await model.load(page)
    let fields = try await session.viewer.form(for: session.document).fields()
    func box(_ name: String) throws -> FormFillItem {
      let field = try #require(fields.first { $0.name == name })
      return try #require(model.items(on: page).first { $0.fieldRef == field.fieldRef })
    }
    let (name, notes) = (try box("billing.name"), try box("notes"))
    try await expectObserved({ reader.renderRevision(for: page) > 0 }, equals: true) {
      await model.commitText("ACME", for: name)
    }
    // No view draws here: the test presents the images.
    let first = reader.renderRevision(for: page)
    try await expectObserved({ reader.renderRevision(for: page) > first }, equals: true) {
      await model.commitText("Later", for: notes)
    }
    reader.pagePresented(page, revision: first)
    model.pageRendered(page)
    expectNoDifference(model.committedText(for: name), nil)
    expectNoDifference(model.committedText(for: notes), "Later")
    reader.pagePresented(page, revision: reader.renderRevision(for: page))
    model.pageRendered(page)
    expectNoDifference(model.committedText(for: notes), nil)
    await reading.close()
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

  /// The mode keeps new input out, not a draft typed before it changed.
  @Test
  func unloadCommitsPendingDraftOutsideFill() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("Drafted", for: name)
    try await opened.viewer.interaction(for: opened.document).activateTool("zoom")
    let observing = try await started(opened)
    defer { observing.cancel() }
    expectNoDifference(opened.model.mode, .show)
    opened.model.unload(opened.page0)
    await opened.model.commitDrafts()
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Drafted"))
    try await opened.viewer.destroy()
  }

  /// An editor that closes because a tool was picked mid-edit: the zoom
  /// tool turns the layer to `.show`, and the text typed before still lands.
  /// New text does not.
  @Test
  func commitDraftWritesTheDraftOutsideFill() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("Drafted", for: name)
    try await opened.viewer.interaction(for: opened.document).activateTool("zoom")
    let observing = try await started(opened)
    defer { observing.cancel() }
    expectNoDifference(opened.model.mode, .show)
    await opened.model.commitDraft(for: name)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Drafted"))
    expectNoDifference(opened.model.draft(for: name), nil)
    await opened.model.commitText("Typed after", for: try await item("billing.name", in: opened))
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Drafted"))
    try await opened.viewer.destroy()
  }

  @Test
  func commitDraftsWritesEveryDraftBeforeItReturns() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let notes = try await item("notes", in: opened)
    opened.model.setDraft("Drafted", for: name)
    opened.model.setDraft("Noted", for: notes)
    try await opened.viewer.interaction(for: opened.document).activateTool("zoom")
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.commitDrafts()
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Drafted"))
    #expect(try await opened.form.value(of: notes.fieldRef) == .value(value: "Noted"))
    expectNoDifference(opened.model.draft(for: name), nil)
    expectNoDifference(opened.model.error, nil)
    try await opened.viewer.destroy()
  }

  /// An unload commits in a task of its own; ``FormLayerModel/commitDrafts()``
  /// returns after that write too.
  @Test
  func commitDraftsWaitsForAnUnloadsCommit() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("Drafted", for: name)
    opened.model.unload(opened.page0)
    await opened.model.commitDrafts()
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Drafted"))
    try await opened.viewer.destroy()
  }

  /// Text still in an open editor is the model's draft, which the signature
  /// plugin cannot see. ``FormLayerModel/finish(_:with:)`` commits it first,
  /// so the field holds the typed text when the signature seals the revision.
  @Test
  func finishSealsTheTextStillBeingTyped() async throws {
    let viewer = try PDFViewer(
      ViewerConfig(interaction: true, annotation: "", form: FormConfig(), signature: SignatureConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("unsigned_sigfield"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let signatures = try await viewer.signatures(for: document)
    _ = try await signatures.refresh()
    let page0 = try #require(try await viewer.pages(of: document).first).page
    let email = try await form.create(
      FormCreateFieldInput(family: .text, name: "email", page: page0, bounds: Rect(x: 40, y: 60, width: 160, height: 24)))
    let field = try #require(try await signatures.unsignedFields().first).field
    try await signatures.fill(field, with: .source(bytes: pluginFixture("signature_artwork")))
    let model = FormLayerModel(form: form, signature: signatures)
    await model.load(page0)
    let box = try #require(model.items(on: page0).first { $0.fieldRef == email.fieldRef })
    model.setDraft("dana@example.com", for: box)
    let finished = try await model.finish(SignatureFinishOptions(field: field), with: try Self.testSigner())
    guard case let .signed(signed, result) = finished else {
      Issue.record("expected signed, got \(finished)")
      return
    }
    expectNoDifference(signed, field)
    #expect(result.signature.signed)
    #expect(try await form.value(of: email.fieldRef) == .value(value: "dana@example.com"))
    expectNoDifference(model.draft(for: box), nil)
    expectNoDifference(model.error, nil)
    try await viewer.destroy()
  }

  struct Signing {
    let viewer: PDFViewer
    let form: FormCapability
    let signatures: SignatureCapability
    let model: FormLayerModel
    let page0: PageRef
    /// The `email` text field's box, which the tests type into.
    let box: FormFillItem
    /// The signature field, its mark drawn.
    let field: FormFieldRef
  }

  /// `unsigned_sigfield.pdf` with an `email` text field made on page 0, a
  /// mark drawn in the signature field, and a model with both plugins over
  /// it. Under `.scripts` the field takes only a date, so other text is
  /// refused.
  func signing(dateOnly: Bool = false) async throws -> Signing {
    let viewer = try PDFViewer(
      ViewerConfig(
        interaction: true, annotation: "", form: FormConfig(validation: dateOnly ? .scripts : FormValidation.none),
        signature: SignatureConfig()))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("unsigned_sigfield"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let signatures = try await viewer.signatures(for: document)
    _ = try await signatures.refresh()
    let page0 = try #require(try await viewer.pages(of: document).first).page
    let email = try await form.create(
      FormCreateFieldInput(family: .text, name: "email", page: page0, bounds: Rect(x: 40, y: 60, width: 160, height: 24)))
    if dateOnly { _ = try await form.update(email.fieldRef, FormFieldPatch(format: .date(pattern: "yyyy-mm-dd"))) }
    let field = try #require(try await signatures.unsignedFields().first).field
    try await signatures.fill(field, with: .source(bytes: pluginFixture("signature_artwork")))
    let model = FormLayerModel(form: form, signature: signatures)
    await model.load(page0)
    let box = try #require(model.items(on: page0).first { $0.fieldRef == email.fieldRef })
    return Signing(
      viewer: viewer, form: form, signatures: signatures, model: model, page0: page0, box: box, field: field)
  }

  /// The claims overloads commit the drafts as the others do, and the seal
  /// carries what the signer states.
  @Test(arguments: [false, true])
  func aSigningWithClaimsSealsTheDraftAndTheClaims(finishing: Bool) async throws {
    let signing = try await signing()
    let claims = SignatureClaims([try .emailAddress("dana@example.com")])
    signing.model.setDraft("Typed", for: signing.box)
    if finishing {
      _ = try await signing.model.finish(
        SignatureFinishOptions(field: signing.field), with: try Self.testSigner(), claims: claims)
    } else {
      _ = try await signing.model.sign(
        SignatureSignInput(field: signing.field, mark: .source(bytes: pluginFixture("signature_artwork"))),
        with: try Self.testSigner(), claims: claims)
    }
    #expect(try await signing.form.value(of: signing.box.fieldRef) == .value(value: "Typed"))
    let verdict = try #require(try await signing.signatures.validate().first)
    expectNoDifference(verdict.claimedAttributes, [try .emailAddress("dana@example.com")])
    try await signing.viewer.destroy()
  }

  @Test
  func pressingASignatureBoxMakesItTheTarget() async throws {
    let signing = try await signing()
    let box = try #require(signing.model.items(on: signing.page0).first { $0.fieldRef == signing.field })
    #expect(!box.disabled)
    #expect(try await signing.signatures.target() == nil)
    await signing.model.press(box)
    #expect(try await signing.signatures.target() == signing.field)
    expectNoDifference(signing.model.error, nil)
    try await signing.viewer.destroy()
  }

  /// `pressingASignatureBoxMakesItTheTarget` is the same press on the same
  /// box, enabled.
  @Test
  func aDisabledSignatureBoxIsNoTarget() async throws {
    let signing = try await signing()
    var box = try #require(signing.model.items(on: signing.page0).first { $0.fieldRef == signing.field })
    box.disabled = true
    await signing.model.press(box)
    #expect(try await signing.signatures.target() == nil)
    expectNoDifference(signing.model.error, nil)
    try await signing.viewer.destroy()
  }

  /// Text the form refuses is not sealed and the old value is not either:
  /// `sign` and `finish` throw `invalid-input` before signing, as the
  /// plugin's `sign` does for its own drafts.
  @Test(arguments: [false, true])
  func aRefusedDraftSignsNothing(finishing: Bool) async throws {
    let signing = try await signing(dateOnly: true)
    signing.model.setDraft("not a date", for: signing.box)
    await #expect {
      if finishing {
        _ = try await signing.model.finish(SignatureFinishOptions(field: signing.field), with: try Self.testSigner())
      } else {
        _ = try await signing.model.sign(
          SignatureSignInput(field: signing.field, mark: .source(bytes: pluginFixture("signature_artwork"))),
          with: try Self.testSigner())
      }
    } throws: { error in
      let error = error as? PDFError
      return error?.code == .invalidInput && error?.detail.contains("'email'") == true
    }
    expectNoDifference(signing.model.lastRejection?.status, .rejected)
    #expect(try await signing.signatures.signatures().allSatisfy { !$0.signed })
    #expect(try await signing.signatures.canFinish())
    try await signing.viewer.destroy()
  }

  /// A draft whose write fails stays a draft, and `sign` and `finish` throw
  /// the write's error before signing. The field is deleted behind the
  /// model's back, so its box is still loaded and the write finds no field.
  @Test(arguments: [false, true])
  func aFailedDraftWriteSignsNothing(finishing: Bool) async throws {
    let signing = try await signing()
    try await signing.form.delete(signing.box.fieldRef)
    signing.model.setDraft("dana@example.com", for: signing.box)
    var thrown: PDFError?
    do {
      if finishing {
        _ = try await signing.model.finish(SignatureFinishOptions(field: signing.field), with: try Self.testSigner())
      } else {
        _ = try await signing.model.sign(
          SignatureSignInput(field: signing.field, mark: .source(bytes: pluginFixture("signature_artwork"))),
          with: try Self.testSigner())
      }
    } catch {
      thrown = error as? PDFError
    }
    let error = try #require(thrown)
    expectNoDifference(signing.model.error, error)
    expectNoDifference(signing.model.draft(for: signing.box), "dana@example.com")
    #expect(try await signing.signatures.signatures().allSatisfy { !$0.signed })
    #expect(try await signing.signatures.canFinish())
    try await signing.viewer.destroy()
  }

  /// The disabled box takes no correction, so its refused text doesn't come
  /// back to stop the next `sign` as well.
  @Test
  func aRefusedDraftInADisabledBoxStopsOneSigning() async throws {
    let signing = try await signing(dateOnly: true)
    let model = signing.model
    let input = SignatureSignInput(field: signing.field, mark: .source(bytes: try pluginFixture("signature_artwork")))
    await model.commitText("not a date", for: signing.box)
    expectNoDifference(model.draft(for: signing.box), "not a date")
    _ = try await signing.form.update(signing.box.fieldRef, FormFieldPatch(readOnly: true))
    await model.load(signing.page0)
    await #expect {
      _ = try await model.sign(input, with: try Self.testSigner())
    } throws: { error in
      let error = error as? PDFError
      return error?.code == .invalidInput && error?.detail.contains("'email'") == true
    }
    expectNoDifference(model.draft(for: signing.box), nil)
    expectNoDifference(model.lastRejection?.status, .rejected)
    _ = try await model.sign(input, with: try Self.testSigner())
    #expect(try await signing.signatures.signatures().contains { $0.signed })
    try await signing.viewer.destroy()
  }

  /// The field is deleted behind the model's back after its disabled box was
  /// read, so the write finds no field and only `error` tells.
  @Test
  func aFailedDraftInADisabledBoxDoesNotComeBack() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("ACME", for: name)
    _ = try await opened.form.update(name.fieldRef, FormFieldPatch(readOnly: true))
    await opened.model.load(opened.page0)
    #expect(try await item("billing.name", in: opened).disabled)
    try await opened.form.delete(name.fieldRef)
    await opened.model.commitDrafts()
    expectNoDifference(opened.model.error?.code, .notFound)
    expectNoDifference(opened.model.draft(for: name), nil)
    try await opened.viewer.destroy()
  }

  /// The test-only key and certificate the facade's signature tests sign with.
  static func testSigner() throws -> KeychainSigner {
    func pem(_ name: String) throws -> String {
      let url = try #require(Bundle.module.url(forResource: name, withExtension: "pem", subdirectory: "Fixtures"))
      return try String(contentsOf: url, encoding: .utf8)
    }
    let key = try KeychainSigner.privateKey(pkcs8PEM: pem("TEST-ONLY-private-key"))
    let cert = try KeychainSigner.certificate(pem: pem("TEST-ONLY-signer"))
    return try KeychainSigner(privateKey: key, certificates: [cert])
  }

  /// No invalidation follows a write that changes nothing, so the page is
  /// not drawn again and a held text would hide the box's tint for good.
  @Test
  func anUnchangedCommitHoldsNoText() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Ada Lovelace"))
    await opened.model.commitText("Ada Lovelace", for: name)
    expectNoDifference(opened.model.committedText(for: name), nil)
    expectNoDifference(opened.model.error, nil)
    try await opened.viewer.destroy()
  }

  @Test
  func aFailedCommitPublishesTheErrorAndKeepsTheDraft() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.setDraft("ACME", for: name)
    try await opened.viewer.destroy()
    await opened.model.commitText("ACME", for: name)
    expectNoDifference(opened.model.error?.code, .instanceClosed)
    expectNoDifference(opened.model.draft(for: name), "ACME")
    expectNoDifference(opened.model.committedText(for: name), nil)
  }

  /// Keeps the form's kernel thread inside a call until ``release()``, so a
  /// call made in the meantime waits behind it.
  final class KernelHold: FormFocusTarget {
    private let (reached, reach) = AsyncStream<Void>.makeStream()
    private let gate = DispatchSemaphore(value: 0)

    func focus(select: Bool) -> Bool {
      reach.yield()
      gate.wait()
      return false
    }

    func waitUntilHeld() async { for await _ in reached { break } }
    func release() { gate.signal() }
  }

  /// Holds the kernel thread: `quantity`'s box gets a target that doesn't
  /// answer until the hold is released. `moving` ends after that.
  func holdKernel(in opened: Opened) async throws -> (hold: KernelHold, moving: Task<Void, Never>) {
    let quantity = try await item("quantity", in: opened)
    let hold = KernelHold()
    _ = try await opened.form.attachFocusTarget(try #require(quantity.annotationRef), target: hold)
    let moving = Task { _ = try? await opened.form.focus(quantity.fieldRef) }
    await hold.waitUntilHeld()
    return (hold, moving)
  }

  /// The write still waits for the kernel when its caller goes away, so it
  /// never lands: the text is the draft again, as after a failed write.
  @Test
  func aCancelledCommitTextLeavesNoError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let (hold, moving) = try await holdKernel(in: opened)
    let commit = Task { await opened.model.commitText("ACME", for: name) }
    // Queued behind the commit, so it runs once the commit waits for its write.
    let held = await Task {
      commit.cancel()
      return opened.model.committedText(for: name)
    }.value
    hold.release()
    await commit.value
    await moving.value
    expectNoDifference(held, "ACME")
    expectNoDifference(opened.model.error, nil)
    expectNoDifference(opened.model.draft(for: name), "ACME")
    expectNoDifference(opened.model.committedText(for: name), nil)
    #expect(try await opened.form.value(of: name.fieldRef) == .value(value: "Ada Lovelace"))
    try await opened.viewer.destroy()
  }

  /// The field is deleted behind the model's back, so the unload's write
  /// finds no field. Its page is gone by then: the text has no box to go
  /// back to, and only `error` tells.
  @Test
  func aFailedCommitAfterUnloadDoesNotComeBack() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    try await opened.form.delete(name.fieldRef)
    opened.model.setDraft("ACME", for: name)
    opened.model.unload(opened.page0)
    await opened.model.commitDrafts()
    expectNoDifference(opened.model.draft(for: name), nil)
    expectNoDifference(opened.model.error?.code, .notFound)
    try await opened.viewer.destroy()
  }

  /// Deletes `box`'s field behind the model's back and commits text to it, so
  /// the write finds no field and `error` is `.notFound`.
  func failAWrite(to box: FormFillItem, of model: FormLayerModel, in form: FormCapability) async throws {
    try await form.delete(box.fieldRef)
    await model.commitText("ACME", for: box)
    expectNoDifference(model.error?.code, .notFound)
  }

  @Test
  func aRefusedWriteLeavesTheError() async throws {
    let opened = try await opened(validation: .scripts)
    let name = try await dateOnlyName(in: opened)
    try await failAWrite(to: try await item("notes", in: opened), of: opened.model, in: opened.form)
    await opened.model.commitText("not a date", for: name)
    expectNoDifference(opened.model.lastRejection?.status, .rejected)
    expectNoDifference(opened.model.error?.code, .notFound)
    try await opened.viewer.destroy()
  }

  /// The actions plugin runs the reset button's action.
  @Test
  func anActionThatRunsClearsTheError() async throws {
    var (viewer, form, model, box, beta) = try await resetBoxAsText(disabled: false)
    box.control = .button
    var other = box
    other.fieldRef = try #require(try await form.fields().first { $0.name == "tip" }).fieldRef
    try await failAWrite(to: other, of: model, in: form)
    await model.press(box)
    #expect(try await form.value(of: beta) == .value(value: "default-b"))
    expectNoDifference(model.error, nil)
    try await viewer.destroy()
  }

  /// A tap on the next text box must not hide the last one's failed commit.
  @Test
  func pressingABoxWithNoActionLeavesTheError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    try await failAWrite(to: try await item("notes", in: opened), of: opened.model, in: opened.form)
    await opened.model.press(name)
    expectNoDifference(opened.model.error?.code, .notFound)
    try await opened.viewer.destroy()
  }

  @Test
  func aTargetThatIsSetClearsTheError() async throws {
    let signing = try await signing()
    let box = try #require(signing.model.items(on: signing.page0).first { $0.fieldRef == signing.field })
    try await failAWrite(to: signing.box, of: signing.model, in: signing.form)
    await signing.model.press(box)
    #expect(try await signing.signatures.target() == signing.field)
    expectNoDifference(signing.model.error, nil)
    try await signing.viewer.destroy()
  }

  /// With no signature plugin no target is set, so nothing clears the error.
  @Test
  func aSignatureBoxWithNoPluginLeavesTheError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let box = try await item("signature", in: opened)
    try await failAWrite(to: try await item("notes", in: opened), of: opened.model, in: opened.form)
    await opened.model.press(box)
    expectNoDifference(opened.model.error?.code, .notFound)
    try await opened.viewer.destroy()
  }

  /// `btn-reset` in `action_buttons_form.pdf` resets every field but `alpha`
  /// and `log` (its `/Flags 1` excludes the fields it names). Given
  /// a checkbox's control, its press writes a checkbox value the button
  /// can't take, and its action must still run.
  @Test
  func aTogglesActionRunsAfterAFailedWrite() async throws {
    let viewer = try PDFViewer(
      ViewerConfig(
        interaction: true, annotation: "", form: FormConfig(validation: .none),
        actions: .forCurrentTimeZone(openSequence: .off)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("action_buttons_form"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let page0 = try #require(try await viewer.pages(of: document).first).page
    let model = FormLayerModel(form: form, signature: nil)
    await model.load(page0)
    let fields = Dictionary(uniqueKeysWithValues: try await form.fields().map { ($0.name, $0.fieldRef) })
    let beta = try #require(fields["beta"])
    let reset = try #require(fields["btn-reset"])
    var box = try #require(model.items(on: page0).first { $0.fieldRef == reset })
    box.control = .toggle(radio: false, checked: false, exportValue: "Yes", inGroup: nil)
    #expect(try await form.value(of: beta) == .value(value: "filled-b"))
    await model.press(box)
    #expect(model.error?.code == .invalidInput)
    #expect(try await form.value(of: beta) == .value(value: "default-b"))
    try await viewer.destroy()
  }

  /// `action_buttons_form.pdf`'s `btn-reset` box, which resets the form, as
  /// a text field's box (`disabled` as given), and the `beta` field the
  /// reset puts back to `default-b`.
  func resetBoxAsText(disabled: Bool) async throws
    -> (viewer: PDFViewer, form: FormCapability, model: FormLayerModel, box: FormFillItem, beta: FormFieldRef)
  {
    let viewer = try PDFViewer(
      ViewerConfig(
        interaction: true, annotation: "", form: FormConfig(validation: .none),
        actions: .forCurrentTimeZone(openSequence: .off)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("action_buttons_form"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let page0 = try #require(try await viewer.pages(of: document).first).page
    let model = FormLayerModel(form: form, signature: nil)
    await model.load(page0)
    let fields = Dictionary(uniqueKeysWithValues: try await form.fields().map { ($0.name, $0.fieldRef) })
    let beta = try #require(fields["beta"])
    let reset = try #require(fields["btn-reset"])
    var box = try #require(model.items(on: page0).first { $0.fieldRef == reset })
    box.control = .text(value: "", multiline: false, password: false, maxLength: nil, comb: false)
    box.disabled = disabled
    #expect(try await form.value(of: beta) == .value(value: "filled-b"))
    return (viewer, form, model, box, beta)
  }

  /// The failed write's error replaces an older one, and the action that
  /// runs after it in the same press doesn't clear it.
  @Test
  func aToggleWhoseWriteFailsKeepsTheErrorWhenItsActionRuns() async throws {
    var (viewer, form, model, box, beta) = try await resetBoxAsText(disabled: false)
    box.control = .toggle(radio: false, checked: false, exportValue: "Yes", inGroup: nil)
    var other = box
    other.fieldRef = try #require(try await form.fields().first { $0.name == "tip" }).fieldRef
    try await failAWrite(to: other, of: model, in: form)
    await model.press(box)
    #expect(try await form.value(of: beta) == .value(value: "default-b"))
    expectNoDifference(model.error?.code, .invalidInput)
    try await viewer.destroy()
  }

  /// A press on a text field's box runs the widget's action, as a click on
  /// the web's box does, and writes no value.
  @Test(arguments: [false, true])
  func pressingATextBoxRunsItsActionAndWritesNothing(disabled: Bool) async throws {
    let (viewer, form, model, box, beta) = try await resetBoxAsText(disabled: disabled)
    await model.press(box)
    #expect(try await form.value(of: beta) == .value(value: "default-b"))
    // A value written to the push button would fail and land here.
    expectNoDifference(model.error, nil)
    expectNoDifference(model.lastRejection, nil)
    try await viewer.destroy()
  }

  /// A press on a disabled toggle or button runs the widget's action and
  /// writes no value.
  @Test(arguments: [
    FormFillControl.toggle(radio: false, checked: false, exportValue: "Yes", inGroup: nil), .button,
  ])
  func pressingADisabledToggleOrButtonRunsItsActionAndWritesNothing(control: FormFillControl) async throws {
    var (viewer, form, model, box, beta) = try await resetBoxAsText(disabled: true)
    box.control = control
    await model.press(box)
    #expect(try await form.value(of: beta) == .value(value: "default-b"))
    // A value written to the push button would fail and land here.
    expectNoDifference(model.error, nil)
    expectNoDifference(model.lastRejection, nil)
    try await viewer.destroy()
  }

  /// A press on a choice field's box runs the widget's action too.
  @Test
  func pressingAChoiceBoxRunsItsAction() async throws {
    var (viewer, form, model, box, beta) = try await resetBoxAsText(disabled: false)
    box.control = .choice(list: false, edit: false, multi: false, options: [], selected: [])
    await model.press(box)
    #expect(try await form.value(of: beta) == .value(value: "default-b"))
    expectNoDifference(model.error, nil)
    try await viewer.destroy()
  }

  /// A field repeated as boxes (`repeat`, #1190) gets a box on every page it
  /// lands on: the started model reads the loaded pages again on the form's
  /// event, and each page holds one item of the field, each its own widget.
  /// Text typed into the last page's box is the field's one value.
  @Test
  func aFieldRepeatedAsBoxesGetsABoxOnEveryPage() async throws {
    let viewer = try PDFViewer(ViewerConfig(interaction: true, annotation: "", form: FormConfig(validation: .none)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("report"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let pages = try await viewer.pages(of: document).map(\.page)
    #expect(pages.count > 2)
    let text = try await form.create(
      FormCreateFieldInput(family: .text, name: "repeated", page: pages[0], bounds: Rect(x: 40, y: 40, width: 90, height: 30)))
    let model = FormLayerModel(form: form, signature: nil)
    try await form.updateSettings(FormSettingsPatch(fields: FormFieldSettingsPatch(tint: 0.5)))
    var observing: Task<Void, Never>?
    try await expectObserved({ model.settings.tint }, equals: 0.5) {
      observing = Task { await model.start() }
    }
    for page in pages { await model.load(page) }
    let fieldRef = text.fieldRef
    let boxes: @MainActor @Sendable () -> [Int] = { pages.map { page in model.items(on: page).filter { $0.fieldRef == fieldRef }.count } }
    expectNoDifference(boxes(), [1] + Array(repeating: 0, count: pages.count - 1))
    try await expectObserved(boxes, equals: Array(repeating: 1, count: pages.count)) {
      _ = try await form.repeat(text.fieldRef, options: FormRepeatOptions(pages: .all, repeatAs: .boxes))
    }
    let items = pages.compactMap { page in model.items(on: page).first { $0.fieldRef == text.fieldRef } }
    expectNoDifference(Set(items.compactMap(\.annotationRef)).count, pages.count)
    await model.commitText("Every page", for: try #require(items.last))
    #expect(try await form.value(of: text.fieldRef) == .value(value: "Every page"))
    observing?.cancel()
    try await viewer.destroy()
  }

  /// A settings change sends no form event, but the state revision it makes
  /// reads the loaded boxes again: an app that locks its form this way gets
  /// disabled boxes without a call of its own.
  @Test
  func aSettingsChangeReachesTheLoadedBoxes() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let boxes = { @MainActor @Sendable in opened.model.items(on: opened.page0) }
    #expect(boxes().contains { !$0.disabled })
    try await expectObserved({ boxes().allSatisfy(\.disabled) }, equals: true) {
      try await opened.form.updateSettings(FormSettingsPatch(fillable: FormFillable.none))
    }
    // A press on the box as the layer shows it now leaves it checked.
    let box = try await item("subscribe", in: opened)
    await opened.model.press(box)
    #expect(try await opened.form.value(of: box.fieldRef) == .checked(checked: true))

    try await expectObserved({ boxes().contains { !$0.disabled } }, equals: true) {
      try await opened.form.updateSettings(FormSettingsPatch(fillable: .all))
    }
    try await expectObserved({ boxes().contains { $0.accent?.color == "#00ff00" } }, equals: true) {
      try await opened.form.updateSettings(
        FormSettingsPatch(fields: FormFieldSettingsPatch(tintColor: "#00ff00", clearAnyoneTintColor: true)))
    }
    try await opened.viewer.destroy()
  }

  /// A settings change made while nothing follows the form reaches the
  /// loaded boxes when `start()` runs again.
  @Test
  func aSettingsChangeBetweenSessionsReachesTheLoadedBoxes() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let first = try await started(opened)
    first.cancel()
    await first.value
    try await opened.form.updateSettings(FormSettingsPatch(fillable: FormFillable.none))
    var second: Task<Void, Never>?
    try await expectObserved(
      { opened.model.items(on: opened.page0).allSatisfy(\.disabled) }, equals: true
    ) {
      second = Task { await opened.model.start() }
    }
    second?.cancel()
    try await opened.viewer.destroy()
  }

  /// A reload reads the loaded pages one by one; a page unloaded while an
  /// earlier one is read stays out.
  @Test
  func anUnloadDuringAReloadKeepsThePageOut() async throws {
    let viewer = try PDFViewer(ViewerConfig(interaction: true, form: FormConfig(validation: .none)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("report"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let pages = try await viewer.pages(of: document).prefix(2).map(\.page)
    for (index, page) in pages.enumerated() {
      _ = try await form.create(
        FormCreateFieldInput(
          family: .text, name: "field\(index)", page: page, bounds: Rect(x: 40, y: 40, width: 90, height: 30)))
    }
    let model = FormLayerModel(form: form, signature: nil)
    for page in pages { await model.load(page) }
    #expect(pages.allSatisfy { !model.items(on: $0).isEmpty })
    var unloaded: PageRef?
    model.widgetsRead = { read in
      guard unloaded == nil, let other = pages.first(where: { $0 != read }) else { return }
      unloaded = other
      model.unload(other)
    }
    let item = try #require(model.items(on: pages[0]).first)
    await model.commitText("Typed", for: item)
    let gone = try #require(unloaded)
    expectNoDifference(model.items(on: gone), [])
    try await viewer.destroy()
  }

  /// Load, unload, load again while the first read is still out: the first
  /// read is older, so it must not land over the second.
  @Test
  func aReadOlderThanAnUnloadAndReloadIsDropped() async throws {
    let opened = try await opened()
    let field = try #require(try await opened.form.fields().first { $0.name == "billing.name" })
    var reentered = false
    opened.model.widgetsRead = { page in
      guard !reentered else { return }
      reentered = true
      opened.model.unload(page)
      _ = try? await opened.form.setValue(.value(value: "Newer"), for: field.fieldRef)
      await opened.model.load(page)
    }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    guard case let .text(value, _, _, _, _) = name.control else {
      Issue.record("not a text control")
      return
    }
    expectNoDifference(value, "Newer")
    try await opened.viewer.destroy()
  }


  /// The field after `name` in `fields`, the document's order, that takes
  /// the cursor: a text, choice or toggle the user may fill in.
  static func fillable(after name: String, in fields: [FormField]) -> FormField? {
    guard let at = fields.firstIndex(where: { $0.name == name }) else { return nil }
    let families: Set<FormFieldFamily> = [.text, .checkbox, .radio, .combobox, .listbox]
    return fields[(at + 1)...].first { families.contains($0.family) && !$0.readOnly }
  }

  /// The item of the widget the cursor is in, on page 0.
  func focusedItem(in opened: Opened) -> FormFillItem? {
    opened.model.focusedWidget.flatMap { widget in
      opened.model.items(on: opened.page0).first { $0.annotationRef == widget }
    }
  }

  /// Puts the cursor in "Your full name" as a tap does: the form moves it
  /// there, and the control tells the form it took it.
  func focusName(in opened: Opened) async throws -> FormFillItem {
    let name = try await item("billing.name", in: opened)
    try await expectObserved({ opened.model.focusedWidget }, equals: name.annotationRef) {
      #expect(await opened.model.focus(name))
    }
    await opened.model.controlFocused(name)
    return name
  }

  @Test
  func focusPublishesTheFocusedWidget() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    expectNoDifference(opened.model.focusedWidget, nil)
    try await expectObserved({ opened.model.focusedWidget }, equals: name.annotationRef) {
      #expect(await opened.model.focus(name))
    }
    try await opened.viewer.destroy()
  }

  @Test
  func focusOutsideFillTakesNothing() async throws {
    let opened = try await opened()
    try await opened.viewer.interaction(for: opened.document).activateTool("zoom")
    let observing = try await started(opened)
    defer { observing.cancel() }
    expectNoDifference(opened.model.mode, .show)
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    #expect(!(await opened.model.focus(name)))
    #expect(!(await opened.model.focusNext(backward: false)))
    // The lent target declines too, when the app moves the cursor itself.
    #expect(name.annotationRef.map(opened.model.focusTargets.contains) == true)
    #expect(!(try await opened.form.focus(name.fieldRef)))
    expectNoDifference(opened.model.focusedWidget, nil)
    try await opened.viewer.destroy()
  }

  /// With a stage, the form takes a move to a box with no target lent and
  /// waits for the box to come in. Outside fill the model asks for no move,
  /// so none waits.
  @Test
  func focusOutsideFillLeavesNoMoveWaiting() async throws {
    let opened = try await opened(stage: StageConfig())
    try await opened.viewer.interaction(for: opened.document).activateTool("zoom")
    let observing = try await started(opened)
    defer { observing.cancel() }
    expectNoDifference(opened.model.mode, .show)
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    opened.model.unload(opened.page0)
    #expect(!(await opened.model.focus(name)))
    #expect(!(await opened.model.focusNext(backward: false)))
    try await opened.viewer.destroy()
  }

  @Test
  func aFailedFocusPublishesTheError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    try await opened.viewer.destroy()
    #expect(!(await opened.model.focus(name)))
    expectNoDifference(opened.model.error?.code, .instanceClosed)
  }

  /// The form had the move already, so the cursor still goes into the box.
  @Test
  func aCancelledFocusLeavesNoError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let (hold, moving) = try await holdKernel(in: opened)
    let focus = Task { await opened.model.focus(name) }
    // Queued behind the move, so it runs once the move waits for the form.
    await Task { focus.cancel() }.value
    try await expectObserved({ opened.model.focusedWidget }, equals: name.annotationRef) { hold.release() }
    _ = await focus.value
    await moving.value
    expectNoDifference(opened.model.error, nil)
    try await opened.viewer.destroy()
  }

  /// `aFailedFocusPublishesTheError`, with the caller gone before the failure
  /// arrives.
  @Test
  func aCancelledFocusThatFailsLeavesNoError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    try await opened.viewer.destroy()
    let focus = Task { await opened.model.focus(name) }
    // Queued behind the move, so it runs before the failure reaches the model.
    await Task { focus.cancel() }.value
    #expect(!(await focus.value))
    expectNoDifference(opened.model.error, nil)
    expectNoDifference(opened.model.focusedWidget, nil)
  }

  @Test
  func aFailedFocusNextPublishesTheError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    try await opened.viewer.destroy()
    #expect(!(await opened.model.focusNext(backward: false)))
    expectNoDifference(opened.model.error?.code, .instanceClosed)
  }

  /// Moving on to the next box must not hide the last one's failed commit.
  @Test
  func aFocusMoveThatWorksLeavesTheError() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    try await failAWrite(to: try await item("notes", in: opened), of: opened.model, in: opened.form)
    _ = try await focusName(in: opened)
    expectNoDifference(opened.model.error?.code, .notFound)
    #expect(await opened.model.focusNext(backward: false))
    expectNoDifference(opened.model.error?.code, .notFound)
    try await opened.viewer.destroy()
  }

  @Test
  func focusNextMovesToTheNextFillableField() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let next = try #require(Self.fillable(after: "billing.name", in: try await opened.form.fields()))
    _ = try await focusName(in: opened)
    try await expectObserved({ focusedItem(in: opened)?.fieldRef }, equals: next.fieldRef) {
      #expect(await opened.model.focusNext(backward: false))
    }
    try await opened.viewer.destroy()
  }

  @Test
  func aDisabledFieldRegistersNoTarget() async throws {
    let opened = try await opened()
    let fields = try await opened.form.fields()
    let skipped = try #require(Self.fillable(after: "billing.name", in: fields))
    _ = try await opened.form.update(skipped.fieldRef, FormFieldPatch(readOnly: true))
    // Only a text box takes the cursor here.
    let next = try #require(Self.textField(after: "billing.name", in: try await opened.form.fields()))
    #expect(next.fieldRef != skipped.fieldRef)
    await opened.model.load(opened.page0)
    let disabled = opened.model.items(on: opened.page0).filter { $0.fieldRef == skipped.fieldRef }
    #expect(!disabled.isEmpty && disabled.allSatisfy(\.disabled))
    let targets = opened.model.focusTargets
    #expect(disabled.allSatisfy { $0.annotationRef.map { !targets.contains($0) } ?? true })
    _ = try await focusName(in: opened)
    try await expectObserved({ focusedItem(in: opened)?.fieldRef }, equals: next.fieldRef) {
      #expect(await opened.model.focusNext(backward: false))
    }
    try await opened.viewer.destroy()
  }

  @Test
  func unloadDropsTheTargets() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    #expect(!opened.model.focusTargets.isEmpty)
    let name = try await focusName(in: opened)
    opened.model.unload(opened.page0)
    expectNoDifference(opened.model.focusTargets, [])
    // With no stage to bring a page in, a box with no control lent is out
    // of the cursor's reach.
    #expect(!(await opened.model.focusNext(backward: false)))
    #expect(!(try await opened.form.focus(name.fieldRef)))
    expectNoDifference(opened.model.focusedWidget, nil)
    try await opened.viewer.destroy()
  }

  @Test
  func stoppingReleasesEveryTarget() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    await opened.model.load(opened.page0)
    #expect(!opened.model.focusTargets.isEmpty)
    observing.cancel()
    await observing.value
    expectNoDifference(opened.model.focusTargets, [])
    try await opened.viewer.destroy()
  }

  /// The form's event for the change makes the started model read the page
  /// again, which finds the box disabled.
  @Test
  func aReadOnlyReloadDropsTheTarget() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let notes = try await item("notes", in: opened)
    let widget = try #require(notes.annotationRef)
    let lent = opened.model.focusTargets
    #expect(lent.contains(widget))
    // `focusTargets` isn't observable, the items are: the target goes in the
    // same main actor turn as the item changes.
    try await expectObserved(
      { opened.model.items(on: opened.page0).first { $0.annotationRef == widget }?.disabled }, equals: true
    ) {
      _ = try await opened.form.update(notes.fieldRef, FormFieldPatch(readOnly: true))
    }
    expectNoDifference(opened.model.focusTargets, lent.subtracting([widget]))
    try await opened.viewer.destroy()
  }

  /// SwiftUI moves the cursor in two steps: the left editor loses it, then
  /// the next one opens and takes it. The form drops its cursor on the
  /// first; that must not close the editor the cursor is going to.
  @Test
  func theBoxTheCursorMovesIntoKeepsItWhileTheLeftBoxBlurs() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    let next = try #require(Self.fillable(after: "billing.name", in: try await opened.form.fields()))
    try await expectObserved({ focusedItem(in: opened)?.fieldRef }, equals: next.fieldRef) {
      #expect(await opened.model.focusNext(backward: false))
    }
    await opened.model.controlBlurred(name)
    let deadline = ContinuousClock.now + .seconds(45)
    while try await opened.form.focusedField() != nil, ContinuousClock.now < deadline {
      try await Task.sleep(for: .milliseconds(10))
    }
    #expect(try await opened.form.focusedField() == nil)
    try await eventsReachTheModel(in: opened)
    expectNoDifference(focusedItem(in: opened)?.fieldRef, next.fieldRef)
    try await opened.viewer.destroy()
  }

  /// Returns once the model has taken the events the form sent so far: a
  /// later one, for `subscribe` toggled, shows in its item.
  func eventsReachTheModel(in opened: Opened) async throws {
    let subscribe = try await item("subscribe", in: opened)
    let checked = { @MainActor @Sendable () -> Bool? in
      let box = opened.model.items(on: opened.page0).first { $0.fieldRef == subscribe.fieldRef }
      guard case let .toggle(_, checked, _, _) = box?.control else { return nil }
      return checked
    }
    let toggled = try #require(checked().map { !$0 })
    try await expectObserved(checked, equals: toggled) {
      _ = try await opened.form.setValue(.checked(checked: toggled), for: subscribe.fieldRef)
    }
  }

  /// Asks for the cursor in `item`'s box and returns once the model has
  /// handled the move, with `atHop` run just before it does.
  func focusAndLand(
    _ item: FormFillItem, in opened: Opened, atHop: @escaping @MainActor () async -> Void = {}
  ) async {
    let (hops, hop) = AsyncStream<Void>.makeStream()
    opened.model.cursorHop = { _ in
      await atHop()
      hop.yield()
    }
    #expect(await opened.model.focus(item))
    for await _ in hops { break }
    opened.model.cursorHop = nil
  }

  /// The box has the cursor already, so no editor opens to take it.
  @Test
  func refocusingTheFocusedBoxStillLetsItBlur() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    try await eventsReachTheModel(in: opened)
    await focusAndLand(name, in: opened)
    try await expectObserved({ opened.model.focusedWidget }, equals: nil) {
      await opened.model.controlBlurred(name)
    }
    try await opened.viewer.destroy()
  }

  /// An editor that never takes the cursor: the form is never told it did.
  @Test
  func aBlurOfTheAwaitedBoxReleasesTheCursor() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await expectObserved({ opened.model.focusedWidget }, equals: nil) {
      await opened.model.controlBlurred(name)
    }
    try await opened.viewer.destroy()
  }

  /// The form's own event for it comes only once the text typed there is
  /// written. The model isn't started here, so no event arrives.
  @Test
  func aReportedBlurClearsTheFocusedWidgetAtOnce() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    opened.model.cursorMoved(from: name, to: nil)
    expectNoDifference(opened.model.focusedWidget, nil)
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: nil, in: opened))
    try await opened.viewer.destroy()
  }

  /// `action_buttons_form.pdf` with the actions plugin, and a model over it.
  /// Its `beta` text box hides `alpha` when it takes the cursor and shows it
  /// again when it loses it; its `btn-hide` hides `alpha` too.
  func openedWithActions() async throws -> Opened {
    let viewer = try PDFViewer(
      ViewerConfig(
        interaction: true, annotation: "", form: FormConfig(validation: .none),
        actions: .forCurrentTimeZone(openSequence: .off)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("action_buttons_form"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let page0 = try #require(try await viewer.pages(of: document).first).page
    let model = FormLayerModel(form: form, signature: nil)
    await model.load(page0)
    return Opened(viewer: viewer, document: document, form: form, model: model, page0: page0)
  }

  /// Whether `alpha` shows, once every action sent so far has run: they run
  /// in order, and the reset pressed here is the last.
  func alphaShows(in opened: Opened) async throws -> Bool {
    await opened.model.press(try await item("btn-reset", in: opened))
    let alpha = try #require(try await opened.form.fields().first { $0.name == "alpha" }).fieldRef
    return try await opened.form.widgets(on: opened.page0).contains { $0.fieldRef == alpha }
  }

  /// Nobody was ever in the box, so its on-blur action has nothing to
  /// answer to.
  @Test
  func releasingABoxThatNeverTookTheCursorRunsNoBlurAction() async throws {
    let opened = try await openedWithActions()
    #expect(try await alphaShows(in: opened))
    await opened.model.press(try await item("btn-hide", in: opened))
    let beta = try await item("beta", in: opened)
    await focusAndLand(beta, in: opened)
    expectNoDifference(opened.model.focusedWidget, beta.annotationRef)
    await opened.model.controlBlurred(beta)
    expectNoDifference(opened.model.focusedWidget, nil)
    #expect(!(try await alphaShows(in: opened)))
    try await opened.viewer.destroy()
  }

  @Test
  func aBoxThatTookTheCursorRunsItsBlurAction() async throws {
    let opened = try await openedWithActions()
    let beta = try await item("beta", in: opened)
    await focusAndLand(beta, in: opened)
    await opened.model.controlFocused(beta)
    #expect(!(try await alphaShows(in: opened)))
    await opened.model.controlBlurred(beta)
    #expect(try await alphaShows(in: opened))
    try await opened.viewer.destroy()
  }

  /// The name's box to `notes` and back, each told to the form as the view
  /// does, then out of the form.
  @Test
  func aCursorSentBackToTheFirstBoxStillBlurs() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    let notes = try await item("notes", in: opened)
    try await eventsReachTheModel(in: opened)
    await focusAndLand(notes, in: opened)
    await opened.model.controlBlurred(name)
    await opened.model.controlFocused(notes)
    try await eventsReachTheModel(in: opened)
    expectNoDifference(opened.model.focusedWidget, notes.annotationRef)
    await focusAndLand(name, in: opened)
    await opened.model.controlBlurred(notes)
    await opened.model.controlFocused(name)
    try await eventsReachTheModel(in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await expectObserved({ opened.model.focusedWidget }, equals: nil) {
      await opened.model.controlBlurred(name)
    }
    try await opened.viewer.destroy()
  }

  /// No editor opens outside fill, so no blur comes to release the box.
  @Test
  func leavingFillReleasesTheAwaitedBox() async throws {
    let opened = try await opened()
    let interaction = try await opened.viewer.interaction(for: opened.document)
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await expectObserved({ opened.model.mode }, equals: .show) { try await interaction.activateTool("zoom") }
    expectNoDifference(opened.model.focusedWidget, nil)
    try await expectObserved({ opened.model.mode }, equals: .fill) { try await interaction.activateDefaultTool() }
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await opened.viewer.destroy()
  }

  @Test
  func anUnloadReleasesTheAwaitedBox() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    opened.model.unload(opened.page0)
    expectNoDifference(opened.model.focusedWidget, nil)
    await opened.model.load(opened.page0)
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await opened.viewer.destroy()
  }

  @Test
  func aCursorMoveIntoAnUnloadedPageIsNotPublished() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened) { opened.model.unload(opened.page0) }
    expectNoDifference(opened.model.focusedWidget, nil)
    #expect(try await opened.form.focusedField() == nil)
    try await opened.viewer.destroy()
  }

  /// A tool picked while the move is on its way to the main actor.
  @Test
  func aCursorMoveThatLandsOutsideFillIsNotPublished() async throws {
    let opened = try await opened()
    let interaction = try await opened.viewer.interaction(for: opened.document)
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened) {
      try? await expectObserved({ opened.model.mode }, equals: .show) {
        try await interaction.activateTool("zoom")
      }
    }
    expectNoDifference(opened.model.mode, .show)
    expectNoDifference(opened.model.focusedWidget, nil)
    #expect(try await opened.form.focusedField() == nil)
    try await opened.viewer.destroy()
  }

  /// The field after `name` in `fields` whose box holds an editor: a text
  /// field the user may fill in.
  static func textField(after name: String, in fields: [FormField]) -> FormField? {
    guard let at = fields.firstIndex(where: { $0.name == name }) else { return nil }
    return fields[(at + 1)...].first { $0.family == .text && !$0.readOnly }
  }

  /// Only a text box's editor takes the cursor on a touch screen: Next from
  /// `notes` passes over the checkbox, the radios and the choice boxes.
  @Test
  func focusNextSkipsTogglesAndChoices() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let fields = try await opened.form.fields()
    let next = try #require(Self.textField(after: "notes", in: fields))
    let skipped = try #require(Self.fillable(after: "notes", in: fields))
    #expect(skipped.family != .text)
    let notes = try await item("notes", in: opened)
    try await expectObserved({ opened.model.focusedWidget }, equals: notes.annotationRef) {
      #expect(await opened.model.focus(notes))
    }
    await opened.model.controlFocused(notes)
    try await expectObserved({ focusedItem(in: opened)?.fieldRef }, equals: next.fieldRef) {
      #expect(await opened.model.focusNext(backward: false))
    }
    try await opened.viewer.destroy()
  }

  /// A toggle's, a choice's, a button's and a signature box's target is
  /// lent, and declines the cursor.
  @Test
  func aBoxWithNoEditorDeclinesTheCursor() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    for name in ["subscribe", "country", "languages", "submit", "signature"] {
      let box = try await item(name, in: opened)
      #expect(box.annotationRef.map(opened.model.focusTargets.contains) == true, "\(name) lent no target")
      #expect(!(await opened.model.focus(box)), "\(name) took the cursor")
      #expect(!(try await opened.form.focus(box.fieldRef)), "\(name) took the cursor")
    }
    expectNoDifference(opened.model.focusedWidget, nil)
    // A declined move is no failure.
    expectNoDifference(opened.model.error, nil)
    try await opened.viewer.destroy()
  }

  /// What the model told the form about the cursor, in order. ``hold(_:)``
  /// keeps a call from being made until ``release()``.
  @MainActor
  final class CursorCalls {
    struct Call: Equatable {
      let event: FormWidgetEvent
      let widget: AnnotationRef?
    }

    private(set) var made: [Call] = []
    private var held: Call?
    private let (gate, open) = AsyncStream<Void>.makeStream()
    private let (reached, reach) = AsyncStream<Void>.makeStream()

    init(of model: FormLayerModel) {
      model.cursorCall = { [weak self] event, widget in await self?.take(Call(event: event, widget: widget)) }
    }

    func hold(_ event: FormWidgetEvent, _ item: FormFillItem) {
      held = Call(event: event, widget: item.annotationRef)
    }

    func waitUntilHeld() async { for await _ in reached { break } }

    func release() { open.yield() }

    private func take(_ call: Call) async {
      if call == held {
        held = nil
        reach.yield()
        for await _ in gate { break }
      }
      made.append(call)
    }
  }

  /// `report.pdf` with a text box on each of its first two pages, both
  /// loaded.
  func openedWithTwoPages() async throws -> (opened: Opened, page1: PageRef, boxes: [FormFillItem]) {
    let viewer = try PDFViewer(ViewerConfig(interaction: true, form: FormConfig(validation: .none)))
    try await viewer.start()
    let document = try await viewer.open(pluginFixture("report"))
    let form = try await viewer.form(for: document)
    try await form.refresh()
    let pages = try await viewer.pages(of: document).prefix(2).map(\.page)
    let model = FormLayerModel(form: form, signature: nil)
    var boxes: [FormFillItem] = []
    for (index, page) in pages.enumerated() {
      _ = try await form.create(
        FormCreateFieldInput(
          family: .text, name: "field\(index)", page: page, bounds: Rect(x: 40, y: 40, width: 90, height: 30)))
      await model.load(page)
      boxes.append(try #require(model.items(on: page).first))
    }
    let opened = Opened(viewer: viewer, document: document, form: form, model: model, page0: pages[0])
    return (opened, pages[1], boxes)
  }

  /// Waits until the form's own cursor is in `field`, or nowhere for `nil`:
  /// it drops a lost cursor a turn after the blur.
  func formCursor(isIn field: FormFieldRef?, in opened: Opened) async throws -> Bool {
    let deadline = ContinuousClock.now + .seconds(45)
    while ContinuousClock.now < deadline {
      if try await opened.form.focusedField()?.fieldRef == field { return true }
      try await Task.sleep(for: .milliseconds(10))
    }
    return false
  }

  /// The page goes with its editor open: the form drops its cursor, and the
  /// box takes it again once the page is back.
  @Test
  func anUnloadMidEditGivesTheCursorBack() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    try await eventsReachTheModel(in: opened)
    opened.model.unload(opened.page0)
    expectNoDifference(opened.model.focusedWidget, nil)
    #expect(try await formCursor(isIn: nil, in: opened))
    await opened.model.load(opened.page0)
    try await eventsReachTheModel(in: opened)
    expectNoDifference(opened.model.focusedWidget, nil)
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await opened.viewer.destroy()
  }

  enum ViewBlur: CaseIterable { case never, beforeUnload, afterUnload, afterReload }

  /// Whether and whenever the view reports the blur itself. `beta`'s on-blur
  /// action shows `alpha`; hidden again after it ran, `alpha` stays hidden
  /// unless the action runs a second time.
  @Test(arguments: ViewBlur.allCases)
  func anUnloadMidEditRunsTheBlurActionOnce(viewBlur: ViewBlur) async throws {
    let opened = try await openedWithActions()
    let beta = try await item("beta", in: opened)
    let hide = try await item("btn-hide", in: opened)
    await focusAndLand(beta, in: opened)
    await opened.model.controlFocused(beta)
    #expect(!(try await alphaShows(in: opened)))
    let calls = CursorCalls(of: opened.model)
    if viewBlur == .beforeUnload {
      await opened.model.controlBlurred(beta)
      #expect(try await alphaShows(in: opened))
      await opened.model.press(hide)
    }
    opened.model.unload(opened.page0)
    if viewBlur == .afterUnload { await opened.model.controlBlurred(beta) }
    await opened.model.cursorCallsEnd()
    await opened.model.load(opened.page0)
    if viewBlur != .beforeUnload {
      #expect(try await alphaShows(in: opened))
      await opened.model.press(hide)
    }
    if viewBlur == .afterReload { await opened.model.controlBlurred(beta) }
    #expect(!(try await alphaShows(in: opened)))
    expectNoDifference(calls.made, [.init(event: .blur, widget: beta.annotationRef)])
    try await opened.viewer.destroy()
  }

  /// The on-blur action can read or reset the field, so the text is written
  /// first, however long that takes.
  @Test
  func anUnloadsBlurFollowsTheTypedText() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    opened.model.setDraft("Typed", for: name)
    let (gate, open) = AsyncStream<Void>.makeStream()
    opened.model.draftWrite = { for await _ in gate { break } }
    var atBlur: [FormValueInput?] = []
    opened.model.cursorCall = { _, _ in atBlur.append(try? await opened.form.value(of: name.fieldRef)) }
    opened.model.unload(opened.page0)
    // The blur would be told by the time a whole read is through.
    await opened.model.load(opened.page0)
    expectNoDifference(atBlur, [])
    open.yield()
    await opened.model.cursorCallsEnd()
    expectNoDifference(atBlur, [.value(value: "Typed")])
    try await opened.viewer.destroy()
  }

  /// The box's focus is still on its way to the form when the page goes.
  @Test
  func anUnloadsBlurFollowsAFocusStillInFlight() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened)
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, name)
    let focusing = Task { await opened.model.controlFocused(name) }
    await calls.waitUntilHeld()
    opened.model.unload(opened.page0)
    calls.release()
    await focusing.value
    await opened.model.cursorCallsEnd()
    expectNoDifference(
      calls.made, [.init(event: .focus, widget: name.annotationRef), .init(event: .blur, widget: name.annotationRef)])
    expectNoDifference(opened.model.focusedWidget, nil)
    #expect(try await formCursor(isIn: nil, in: opened))
    try await opened.viewer.destroy()
  }

  /// The form's event for a focus told before the unload arrives after it,
  /// and the box is asked for again before the form hears of the blur.
  @Test
  func aFocusEventAfterAnUnloadPublishesNothing() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened)
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, name)
    let focusing = Task { await opened.model.controlFocused(name) }
    await calls.waitUntilHeld()
    opened.model.unload(opened.page0)
    calls.hold(.blur, name)
    calls.release()
    await focusing.value
    await calls.waitUntilHeld()
    await opened.model.load(opened.page0)
    try await eventsReachTheModel(in: opened)
    expectNoDifference(opened.model.focusedWidget, nil)
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    calls.release()
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: nil, in: opened))
    try await eventsReachTheModel(in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await opened.viewer.destroy()
  }

  /// A view's task can report the focus after the page went.
  @Test
  func aFocusReportedAfterAnUnloadIsNotTold() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened)
    let calls = CursorCalls(of: opened.model)
    opened.model.unload(opened.page0)
    await opened.model.controlFocused(name)
    expectNoDifference(calls.made, [])
    #expect(try await opened.form.focusedField() == nil)
    try await opened.viewer.destroy()
  }

  /// The cursor went on to a box on the next page, whose editor took it
  /// already or is still to open, and the first box's blur was not reported.
  @Test(arguments: [false, true])
  func anUnloadLeavesACursorOnAnotherPage(taken: Bool) async throws {
    let (opened, page1, boxes) = try await openedWithTwoPages()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await focusAndLand(boxes[0], in: opened)
    await opened.model.controlFocused(boxes[0])
    #expect(try await formCursor(isIn: boxes[0].fieldRef, in: opened))
    await focusAndLand(boxes[1], in: opened)
    if taken { await opened.model.controlFocused(boxes[1]) }
    opened.model.unload(opened.page0)
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: taken ? boxes[1].fieldRef : nil, in: opened))
    // A later event: the second box's value shows in its item.
    try await expectObserved({ opened.model.items(on: page1).first?.empty }, equals: false) {
      _ = try await opened.form.setValue(.value(value: "Elsewhere"), for: boxes[1].fieldRef)
    }
    expectNoDifference(opened.model.focusedWidget, boxes[1].annotationRef)
    try await opened.viewer.destroy()
  }

  /// The second box's blur waits for its focus, which is still on its way.
  @Test
  func cursorMovesReachTheFormInOrder() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let notes = try await item("notes", in: opened)
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, notes)
    opened.model.cursorMoved(from: nil, to: name)
    opened.model.cursorMoved(from: name, to: notes)
    await calls.waitUntilHeld()
    opened.model.cursorMoved(from: notes, to: nil)
    // Would be told by the time a whole read is through, if it could pass.
    await opened.model.load(opened.page0)
    calls.release()
    await opened.model.cursorCallsEnd()
    expectNoDifference(
      calls.made,
      [
        .init(event: .focus, widget: name.annotationRef), .init(event: .blur, widget: name.annotationRef),
        .init(event: .focus, widget: notes.annotationRef), .init(event: .blur, widget: notes.annotationRef),
      ])
    #expect(try await formCursor(isIn: nil, in: opened))
    try await opened.viewer.destroy()
  }

  /// Every value `focusedWidget` takes, the first one included.
  @MainActor
  final class FocusedWidgets {
    private let model: FormLayerModel
    private var earlier: [AnnotationRef?] = []
    var all: [AnnotationRef?] { earlier + [model.focusedWidget] }

    init(of model: FormLayerModel) {
      self.model = model
      arm()
    }

    private func arm() {
      withObservationTracking {
        _ = model.focusedWidget
      } onChange: {
        // The model is main-actor bound, so its changes are too. The change
        // is not made yet: this reads the value it replaces.
        MainActor.assumeIsolated {
          self.earlier.append(self.model.focusedWidget)
          self.arm()
        }
      }
    }
  }

  /// Text typed in the first box is still being written when the cursor has
  /// been in the second and gone on to the third. The form hears of the
  /// second only then.
  @Test
  func aLateFocusEventDoesNotPullTheCursorBack() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    try await eventsReachTheModel(in: opened)
    let notes = try await item("notes", in: opened)
    let after = try #require(Self.textField(after: "notes", in: try await opened.form.fields()))
    let third = try await item(after.name, in: opened)
    let (gate, open) = AsyncStream<Void>.makeStream()
    opened.model.draftWrite = { for await _ in gate { break } }
    opened.model.setDraft("Typed", for: name)
    await focusAndLand(notes, in: opened)
    opened.model.draftEnded(for: name)
    opened.model.cursorMoved(from: name, to: notes)
    await focusAndLand(third, in: opened)
    opened.model.cursorMoved(from: notes, to: third)
    let focused = FocusedWidgets(of: opened.model)
    open.yield()
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: third.fieldRef, in: opened))
    try await eventsReachTheModel(in: opened)
    expectNoDifference(focused.all, [third.annotationRef])
    try await opened.viewer.destroy()
  }

  /// The form moved the cursor on, and the view has not followed yet when
  /// the event for the box it is leaving arrives.
  @Test
  func aLateFocusEventDoesNotUndoAMoveTheViewHasNotFollowed() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let notes = try await item("notes", in: opened)
    await focusAndLand(name, in: opened)
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, name)
    opened.model.cursorMoved(from: nil, to: name)
    await calls.waitUntilHeld()
    await focusAndLand(notes, in: opened)
    let focused = FocusedWidgets(of: opened.model)
    calls.release()
    await opened.model.cursorCallsEnd()
    try await eventsReachTheModel(in: opened)
    opened.model.cursorMoved(from: name, to: notes)
    await opened.model.cursorCallsEnd()
    try await eventsReachTheModel(in: opened)
    expectNoDifference(focused.all, [notes.annotationRef])
    try await opened.viewer.destroy()
  }

  /// An app's own view reports the next box's focus before the first one's
  /// blur, then asks for the first box, which has the cursor for all the
  /// model knows. That publishes nothing, so the second box keeps the cursor.
  @Test
  func aRequestThatPublishesNothingLeavesTheCursorWhereItIs() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    try await eventsReachTheModel(in: opened)
    let notes = try await item("notes", in: opened)
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, notes)
    opened.model.cursorMoved(from: nil, to: notes)
    await calls.waitUntilHeld()
    let focused = FocusedWidgets(of: opened.model)
    await focusAndLand(name, in: opened)
    opened.model.cursorMoved(from: name, to: nil)
    calls.release()
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: notes.fieldRef, in: opened))
    try await eventsReachTheModel(in: opened)
    expectNoDifference(focused.all, [name.annotationRef, nil, notes.annotationRef])
    try await opened.viewer.destroy()
  }

  /// The editor closed, and the box is asked for again while its text is
  /// still being written.
  @Test
  func aBoxAskedForAgainDuringItsWriteTakesTheCursorAgain() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    try await eventsReachTheModel(in: opened)
    let (gate, open) = AsyncStream<Void>.makeStream()
    opened.model.draftWrite = { for await _ in gate { break } }
    opened.model.setDraft("Typed", for: name)
    let focused = FocusedWidgets(of: opened.model)
    opened.model.draftEnded(for: name)
    opened.model.cursorMoved(from: name, to: nil)
    await focusAndLand(name, in: opened)
    open.yield()
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: nil, in: opened))
    try await eventsReachTheModel(in: opened)
    expectNoDifference(focused.all, [name.annotationRef, nil, name.annotationRef])
    try await opened.viewer.destroy()
  }

  /// The same, with the cursor in the next box by then: it goes back, and
  /// the next box's late events leave it there.
  @Test
  func aBoxAskedForAgainDuringItsWriteTakesTheCursorFromTheNext() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await focusName(in: opened)
    try await eventsReachTheModel(in: opened)
    let notes = try await item("notes", in: opened)
    let (gate, open) = AsyncStream<Void>.makeStream()
    opened.model.draftWrite = { for await _ in gate { break } }
    opened.model.setDraft("Typed", for: name)
    let focused = FocusedWidgets(of: opened.model)
    opened.model.draftEnded(for: name)
    opened.model.cursorMoved(from: name, to: notes)
    await focusAndLand(name, in: opened)
    opened.model.cursorMoved(from: notes, to: name)
    open.yield()
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: name.fieldRef, in: opened))
    try await eventsReachTheModel(in: opened)
    expectNoDifference(focused.all, [name.annotationRef, nil, name.annotationRef])
    try await opened.viewer.destroy()
  }

  /// The cursor went from the first box to the second and back before the
  /// form heard of it. The form has no cursor for a moment, after the first
  /// box's old blur.
  @Test
  func aLateBlurDoesNotCloseTheBoxTheCursorIsIn() async throws {
    let opened = try await opened()
    let observing = try await started(opened)
    defer { observing.cancel() }
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let notes = try await item("notes", in: opened)
    await focusAndLand(name, in: opened)
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, name)
    opened.model.cursorMoved(from: nil, to: name)
    await calls.waitUntilHeld()
    await focusAndLand(notes, in: opened)
    opened.model.cursorMoved(from: name, to: notes)
    await focusAndLand(name, in: opened)
    opened.model.cursorMoved(from: notes, to: name)
    let focused = FocusedWidgets(of: opened.model)
    calls.hold(.focus, notes)
    calls.release()
    await calls.waitUntilHeld()
    #expect(try await formCursor(isIn: nil, in: opened))
    try await eventsReachTheModel(in: opened)
    calls.release()
    await opened.model.cursorCallsEnd()
    #expect(try await formCursor(isIn: name.fieldRef, in: opened))
    try await eventsReachTheModel(in: opened)
    expectNoDifference(focused.all, [name.annotationRef])
    // Its own blur still does.
    try await expectObserved({ opened.model.focusedWidget }, equals: nil) {
      await opened.model.controlBlurred(name)
    }
    try await opened.viewer.destroy()
  }

  /// A view that goes away drops the model while a call is out.
  @Test
  func aCursorCallInFlightDoesNotKeepTheModel() async throws {
    let opened = try await opened()
    var model: FormLayerModel? = FormLayerModel(form: opened.form, signature: nil)
    await model?.load(opened.page0)
    let name = try #require(model?.items(on: opened.page0).first { $0.label == "Your full name" })
    let calls = CursorCalls(of: try #require(model))
    calls.hold(.focus, name)
    model?.cursorMoved(from: nil, to: name)
    await calls.waitUntilHeld()
    weak let left = model
    model = nil
    #expect(left == nil)
    calls.release()
    #expect(try await formCursor(isIn: name.fieldRef, in: opened))
    try await opened.viewer.destroy()
  }

  /// Next is pressed while the form is still being told of the box the
  /// cursor is in.
  @Test
  func nextStartsFromABoxStillBeingTold() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let next = try #require(Self.fillable(after: "billing.name", in: try await opened.form.fields()))
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, name)
    opened.model.cursorMoved(from: nil, to: name)
    await calls.waitUntilHeld()
    let moving = Task { await opened.model.focusNext(backward: false) }
    await opened.model.load(opened.page0)
    try await expectObserved({ focusedItem(in: opened)?.fieldRef }, equals: next.fieldRef) {
      calls.release()
      #expect(await moving.value)
    }
    try await opened.viewer.destroy()
  }

  /// How the person goes into another box while Next waits. A tap asks the
  /// form for the box and its editor reports the focus, in either order.
  enum OtherBox: CaseIterable {
    case asked, reported, reportedAndLeftAgain
  }

  /// The first box's text is still being written when Next is pressed in the
  /// second, and the person goes into a third before the write ends.
  @Test(arguments: OtherBox.allCases)
  func aNextThatWaitsMovesNothingOnceAnotherBoxWasTapped(_ other: OtherBox) async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let quantity = try await item("quantity", in: opened)
    let notes = try await item("notes", in: opened)
    let name = try await item("billing.name", in: opened)
    let (gate, open) = AsyncStream<Void>.makeStream()
    opened.model.draftWrite = { for await _ in gate { break } }
    await focusAndLand(quantity, in: opened)
    opened.model.cursorMoved(from: nil, to: quantity)
    opened.model.setDraft("5", for: quantity)
    await focusAndLand(notes, in: opened)
    opened.model.draftEnded(for: quantity)
    opened.model.cursorMoved(from: quantity, to: notes)
    let moving = Task { await opened.model.focusNext(backward: false) }
    // Next waits by the time a whole read is through.
    await opened.model.load(opened.page0)
    switch other {
    case .asked:
      await focusAndLand(name, in: opened)
    case .reported:
      opened.model.cursorMoved(from: notes, to: name)
    case .reportedAndLeftAgain:
      opened.model.cursorMoved(from: notes, to: name)
      opened.model.cursorMoved(from: name, to: notes)
    }
    let shown = opened.model.focusedWidget
    var hops = 0
    opened.model.cursorHop = { _ in hops += 1 }
    open.yield()
    #expect(!(await moving.value))
    await opened.model.cursorCallsEnd()
    // A hop started by the move would be through by the end of a whole read.
    await opened.model.load(opened.page0)
    expectNoDifference(hops, 0)
    expectNoDifference(opened.model.focusedWidget, shown)
    expectNoDifference(opened.model.error, nil)
    try await opened.viewer.destroy()
  }

  /// Two presses that wait for the same write both start from the box the
  /// form is told of then, so the cursor moves one box, not two.
  @Test
  func twoNextsInOneWaitMoveOneBox() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let quantity = try await item("quantity", in: opened)
    let name = try await item("billing.name", in: opened)
    let notes = try await item("notes", in: opened)
    let (gate, open) = AsyncStream<Void>.makeStream()
    opened.model.draftWrite = { for await _ in gate { break } }
    await focusAndLand(quantity, in: opened)
    opened.model.cursorMoved(from: nil, to: quantity)
    opened.model.setDraft("5", for: quantity)
    await focusAndLand(name, in: opened)
    opened.model.draftEnded(for: quantity)
    opened.model.cursorMoved(from: quantity, to: name)
    let (hops, hop) = AsyncStream<AnnotationRef>.makeStream()
    opened.model.cursorHop = { hop.yield($0) }
    let first = Task { await opened.model.focusNext(backward: false) }
    let second = Task { await opened.model.focusNext(backward: false) }
    // Both wait by the time a whole read is through.
    await opened.model.load(opened.page0)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    open.yield()
    #expect(await first.value)
    #expect(await second.value)
    var moves: [AnnotationRef?] = []
    for await widget in hops {
      moves.append(widget)
      if moves.count == 2 { break }
    }
    expectNoDifference(moves, [notes.annotationRef, notes.annotationRef])
    try await opened.viewer.destroy()
  }

  /// The second Next waits for the text of the box the first one left, and
  /// goes on from where the first one went.
  @Test
  func aSecondNextDuringTheWriteMovesOn() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let notes = try await item("notes", in: opened)
    let quantity = try await item("quantity", in: opened)
    let (gate, open) = AsyncStream<Void>.makeStream()
    opened.model.draftWrite = { for await _ in gate { break } }
    await focusAndLand(name, in: opened)
    opened.model.cursorMoved(from: nil, to: name)
    opened.model.setDraft("Typed", for: name)
    try await expectObserved({ opened.model.focusedWidget }, equals: notes.annotationRef) {
      #expect(await opened.model.focusNext(backward: false))
    }
    opened.model.draftEnded(for: name)
    opened.model.cursorMoved(from: name, to: notes)
    let second = Task { await opened.model.focusNext(backward: false) }
    // It waits by the time a whole read is through.
    await opened.model.load(opened.page0)
    expectNoDifference(opened.model.focusedWidget, notes.annotationRef)
    try await expectObserved({ opened.model.focusedWidget }, equals: quantity.annotationRef) {
      open.yield()
      #expect(await second.value)
    }
    try await opened.viewer.destroy()
  }

  /// Its caller goes away while it waits for the calls before it.
  @Test
  func aCancelledFocusNextMovesNoCursor() async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    await focusAndLand(name, in: opened)
    var hops = 0
    opened.model.cursorHop = { _ in hops += 1 }
    let calls = CursorCalls(of: opened.model)
    calls.hold(.focus, name)
    opened.model.cursorMoved(from: nil, to: name)
    await calls.waitUntilHeld()
    let moving = Task { await opened.model.focusNext(backward: false) }
    await opened.model.load(opened.page0)
    moving.cancel()
    calls.release()
    #expect(!(await moving.value))
    // A hop started by the move would be through by the end of a whole read.
    await opened.model.load(opened.page0)
    expectNoDifference(hops, 0)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await opened.viewer.destroy()
  }

  /// The box turns disabled while the form's move is on its way to the main
  /// actor, or after the move and before an editor opened. No editor takes
  /// the cursor then, and the form never heard that one did.
  @Test(arguments: [false, true])
  func aBoxDisabledBeforeItsEditorOpensGivesTheCursorBack(landed: Bool) async throws {
    let opened = try await opened()
    await opened.model.load(opened.page0)
    let name = try await item("billing.name", in: opened)
    let calls = CursorCalls(of: opened.model)
    @MainActor func setReadOnly(_ readOnly: Bool) async {
      _ = try? await opened.form.update(name.fieldRef, FormFieldPatch(readOnly: readOnly))
      await opened.model.load(opened.page0)
    }
    await focusAndLand(name, in: opened) { if !landed { await setReadOnly(true) } }
    if landed {
      expectNoDifference(opened.model.focusedWidget, name.annotationRef)
      await setReadOnly(true)
    }
    #expect(try await item("billing.name", in: opened).disabled)
    expectNoDifference(opened.model.focusedWidget, nil)
    expectNoDifference(calls.made, [])
    await setReadOnly(false)
    await focusAndLand(name, in: opened)
    expectNoDifference(opened.model.focusedWidget, name.annotationRef)
    try await opened.viewer.destroy()
  }
}
