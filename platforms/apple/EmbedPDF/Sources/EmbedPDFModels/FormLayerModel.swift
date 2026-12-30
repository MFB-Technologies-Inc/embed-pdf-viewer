import EmbedPDF
import Foundation
import Observation

/// An observable model of a document's form layer: the widgets a native
/// overlay draws on each page it has loaded, and the writes its controls make.
///
/// ``items(on:)`` holds the widgets of each page ``load(_:)`` read, until
/// ``unload(_:)``. A write reads every loaded page again once it lands, so a
/// control that reads its item right after shows the new value. While
/// ``start()`` runs, a confirmed change made elsewhere and a change of the
/// form's settings read them again too, and ``mode``, ``settings`` and
/// ``focusedWidget`` follow the form.
///
/// While ``mode`` is `.show` or `.design`, ``press(_:)``, ``commitText(_:for:)``,
/// ``select(_:for:)``, ``focus(_:)`` and ``focusNext(backward:)`` do nothing:
/// the fields take no input then. ``mode`` is `.fill` until ``start()`` first
/// reads it. A `disabled` box takes no new value and becomes no signature
/// target; ``press(_:)`` on one only runs the action it would run anyway.
///
/// A text control types into a draft (``setDraft(_:for:)``) and commits it
/// with ``commitText(_:for:)``. The committed text stays in
/// ``committedText(for:)`` until the page image shows it, which the view
/// tells with ``pageRendered(_:)``, so the control can keep drawing it in the
/// meantime. A text committed while an earlier image is being drawn waits for
/// its own only in a model made with the page's revisions
/// (``init(form:signature:presentedRevision:renderRevision:)``).
/// ``commitDraft(for:)``, ``commitDrafts()`` and unloading a page
/// commit pending drafts whatever ``mode`` is by then, and even if the box
/// was disabled since: both keep new input out, not text already typed. A
/// commit that is refused or fails puts its text back as the widget's draft,
/// unless newer text was typed or committed, or the page unloaded, since it
/// started, or the box was disabled by then: nobody could correct it there,
/// and it would stop every ``sign(_:with:)`` and ``finish(_:with:)``.
///
/// The model lends the form a cursor target for each loaded widget that
/// isn't `disabled`, so ``focus(_:)`` and ``focusNext(backward:)`` move the
/// cursor: the form asks the target, and the model publishes the widget as
/// ``focusedWidget``. Only a text box takes the cursor, and only while
/// ``mode`` is `.fill`: every other box's target (a toggle, a choice, a
/// button, a signature or image box) declines it, so focus, Tab and
/// ``focusNext(backward:)`` pass over them. On a touch screen only a text
/// box's editor holds the keyboard; any other box taking the cursor would
/// close the keyboard with nothing shown where the cursor went. A page's
/// targets go with its ``unload(_:)``, and every target goes when
/// ``start()`` returns.
/// The view tells the form where the cursor is with ``controlFocused(_:)``
/// and ``controlBlurred(_:)``, so the next move starts from there. A page
/// that unloads with the cursor in one of its boxes tells the form itself,
/// once the drafts typed there are written; the view's own blur is dropped
/// then.
///
/// A failed read leaves the model as it was. A failed write or cursor move
/// leaves it as it was too, and lands in ``error``; a cancelled call is
/// expected whenever a view goes away, and lands nowhere.
@MainActor
@Observable
public final class FormLayerModel {
  /// What the form layer does now: `.fill` takes input, `.design` leaves the
  /// widgets to the annotation layer, and `.show` only draws. It follows the
  /// active tool while ``start()`` runs, and is `.fill` until ``start()``
  /// first reads it.
  public private(set) var mode: FormLayerMode = .fill
  /// How the form plugin wants fields drawn: border, background, text and
  /// tint colours, and the placeholder. It holds the plugin's defaults until
  /// ``start()`` first reads it, and follows the form while ``start()``
  /// runs.
  public private(set) var settings = FormLayerModel.defaultSettings
  /// The widget the form last moved the cursor into, or `nil` when no widget
  /// has it. ``focus(_:)`` and ``focusNext(backward:)`` set it when the form
  /// moves the cursor. ``controlBlurred(_:)`` for the same widget makes it
  /// `nil` at once, so it can be `nil` for a moment while the cursor goes from
  /// one box to the next. Unloading the widget's page makes it `nil` too.
  ///
  /// While ``start()`` runs it also follows the form's focus events, for a box
  /// reported with ``controlFocused(_:)`` and not blurred since, unless the
  /// form has moved the cursor to another box or the view has reported
  /// another one after it.
  public private(set) var focusedWidget: AnnotationRef?
  /// The latest write the form's validation refused; a write it takes
  /// clears it.
  public private(set) var lastRejection: FormSetValueResult?
  /// The latest write or cursor move that failed, cancellation aside: a
  /// value, a signature target, a press whose call to run the widget's action
  /// failed, or a ``focus(_:)`` or ``focusNext(backward:)`` that failed. A value
  /// the form takes or a target that is set clears it; a value the form
  /// refuses leaves it. A press that hands the widget's action to the actions
  /// plugin clears it too, even when the action is then blocked or fails: the
  /// result doesn't say. A press on a box with no action leaves it, and a
  /// toggle's press keeps the error its own value write just set. A cursor
  /// move that works, or that no control takes, leaves it: moving on to the
  /// next box doesn't hide the last one's failed commit.
  public private(set) var error: PDFError?
  private var itemsByPage: [PageRef: [FormFillItem]] = [:]
  private var drafts: [WidgetKey: String] = [:]
  private var committedTexts: [WidgetKey: CommittedText] = [:]
  @ObservationIgnored
  private let form: FormCapability
  @ObservationIgnored
  private let signature: SignatureCapability?
  /// The revision a page's image shows, and the one last asked for. Both
  /// `nil` in a model made without them.
  @ObservationIgnored
  private let presentedRevision: (@MainActor (PageRef) -> UInt64)?
  @ObservationIgnored
  private let renderRevision: (@MainActor (PageRef) -> UInt64)?
  /// The number of each page's latest read, removed by its unload, so an
  /// older read never overwrites a newer one or brings back an unloaded page.
  @ObservationIgnored
  private var pageReads: [PageRef: UInt64] = [:]
  /// Numbers every page read; never reset, so a page loaded again after an
  /// unload never takes the number of a read still in flight.
  @ObservationIgnored
  private var reads: UInt64 = 0
  /// Runs after each read of a page's widgets and before it is applied or
  /// dropped. Tests unload pages here.
  @ObservationIgnored
  package var widgetsRead: (@MainActor (PageRef) async -> Void)?
  /// Runs on the main actor after the form moves the cursor into a widget and
  /// before the model publishes it. Tests unload pages or pick tools here.
  @ObservationIgnored
  package var cursorHop: (@MainActor (AnnotationRef) async -> Void)?
  /// Runs before each call that tells the form where the cursor is. Tests
  /// record the calls or hold them here. Don't await ``focusNext(backward:)``,
  /// ``controlFocused(_:)``, ``controlBlurred(_:)`` or ``cursorCallsEnd()``
  /// in it: each would wait for this very call, and never return.
  @ObservationIgnored
  package var cursorCall: (@MainActor (FormWidgetEvent, AnnotationRef) async -> Void)?
  /// Runs before the write of a draft. Tests hold the write here.
  @ObservationIgnored
  package var draftWrite: (@MainActor () async -> Void)?
  @ObservationIgnored
  private var observation: UInt64 = 0
  /// The form's settings the loaded items were last read under; `nil` before
  /// the first read of them, and after one that was cancelled.
  @ObservationIgnored
  private var itemSettings: FormSettings?
  /// The cursor target lent for each loaded widget that isn't disabled.
  @ObservationIgnored
  private var targets: [AnnotationRef: Registration] = [:]
  /// The commits ``startCommit(_:for:)`` started that have not landed.
  @ObservationIgnored
  private var commits: [UInt64: StartedCommit] = [:]
  /// Numbers every commit.
  @ObservationIgnored
  private var commitCount: UInt64 = 0
  /// The number of each widget's newest commit, removed when it lands or its
  /// page unloads: only the commit still here puts its text back, or drops
  /// the held text because it was refused, failed or was cancelled. An older
  /// commit's landing can drop the held text too (``settleHold``).
  @ObservationIgnored
  private var newestCommits: [WidgetKey: UInt64] = [:]
  /// Widgets whose target is being lent, so a second sync lends none.
  @ObservationIgnored
  private var lending: Set<AnnotationRef> = []
  /// The text box the form moved the cursor into, until the form says the
  /// cursor is in a box: its editor takes the cursor only once it opens.
  @ObservationIgnored
  private var awaitedCursor: AnnotationRef?
  /// The boxes the form was told took the cursor and not yet told lost it,
  /// so it hears of one blur for each. More than one while a view reports
  /// the next box's focus before the last one's blur. The form sends an
  /// event for a lost cursor only for these.
  @ObservationIgnored
  private var toldCursors: Set<AnnotationRef> = []
  /// The box the form last moved the cursor into or the view last reported
  /// it in. A focus event for any other box is out of date: the calls to the
  /// form can wait for a write while the cursor moves on.
  @ObservationIgnored
  private var latestCursor: AnnotationRef?
  /// Counts the times the person or the app, not Next, sent the cursor to
  /// another box, so a Next that waited can tell.
  @ObservationIgnored
  private var boxChanges: UInt64 = 0
  /// Ends when every cursor call so far has.
  @ObservationIgnored
  private var lastCursorCall: Task<Void, Never>?
  /// What the targets read on the kernel thread.
  @ObservationIgnored
  private let cursorBoxes = CursorBoxes()

  /// The widgets the model has lent the form a cursor target for.
  package var focusTargets: Set<AnnotationRef> { Set(targets.keys) }

  /// The plugin's `FORM_DEFAULTS.fields`, until ``start()`` reads the setting.
  package static let defaultSettings = FormFieldSettings(
    border: nil, background: "rgb(255 255 255 / 0.92)", color: "#1f2a44", tint: 0.16, tintColor: nil,
    anyoneTintColor: "#0891b2", placeholder: "rgb(31 42 68 / 0.55)", required: nil)

  /// Creates a model over a document's form capability.
  ///
  /// Nothing is read until ``start()`` runs or a page is loaded with
  /// ``load(_:)``.
  ///
  /// - Parameters:
  ///   - form: The capability to read and write, from
  ///     `PDFViewer.form(for:)`. The model follows the state revisions of the
  ///     viewer it came from.
  ///   - signature: The signature capability, from
  ///     `PDFViewer.signatures(for:)`, which ``sign(_:with:)`` and
  ///     ``finish(_:with:)`` go through. `nil` when the viewer has no
  ///     signature plugin; both then throw `unsupported`.
  public init(form: FormCapability, signature: SignatureCapability?) {
    self.form = form
    self.signature = signature
    presentedRevision = nil
    renderRevision = nil
  }

  /// Creates a model that keeps each committed text until the page shows an
  /// image asked for after its commit.
  ///
  /// ``init(form:signature:)`` makes one that drops every committed text of a
  /// page at the page's next image, also a text committed while that image was
  /// being drawn. Its box then shows the old value until the image after it.
  ///
  /// - Parameters:
  ///   - form: As for ``init(form:signature:)``.
  ///   - signature: As for ``init(form:signature:)``.
  ///   - presentedRevision: The render revision the page's image shows:
  ///     `StageReaderModel.presentedRevision(for:)`. `StageReaderView` records
  ///     it. If you draw the page images yourself, call
  ///     `StageReaderModel.pagePresented(_:revision:)` before
  ///     ``pageRendered(_:)``. While it is 0, every committed text of the page
  ///     goes at the next ``pageRendered(_:)``, as without the revisions.
  ///   - renderRevision: The page's render revision, which rises when the page
  ///     is invalidated: `StageReaderModel.renderRevision(for:)`. Both must
  ///     come from the same reader, since the model compares them.
  public init(
    form: FormCapability, signature: SignatureCapability?,
    presentedRevision: @escaping @MainActor (PageRef) -> UInt64,
    renderRevision: @escaping @MainActor (PageRef) -> UInt64
  ) {
    self.form = form
    self.signature = signature
    self.presentedRevision = presentedRevision
    self.renderRevision = renderRevision
  }

  /// One item per widget on `page`, empty until ``load(_:)`` has read it.
  public func items(on page: PageRef) -> [FormFillItem] { itemsByPage[page] ?? [] }

  /// Reads `page`'s widgets once the form has read the page.
  public func load(_ page: PageRef) async {
    let read = nextRead(of: page)
    do {
      try await form.ensureLoaded(page)
      let items = try await form.widgets(on: page)
      await widgetsRead?(page)
      guard pageReads[page] == read, !Task.isCancelled else { return }
      itemsByPage[page] = items
      await syncTargets()
    } catch {
      // A failed read keeps what the page showed; a cancelled one belongs to
      // a view that went away.
    }
  }

  /// Drops `page`'s widgets and commits any draft typed on it, in any
  /// ``mode``. Text whose commit has not landed by now never comes back as a
  /// draft, even if the page is loaded again. A box on it that has the cursor
  /// gives it back: ``focusedWidget`` is `nil`, and the form hears of the blur
  /// once the page's drafts are written, those whose commit was under way
  /// included. It doesn't wait for a ``commitText(_:for:)`` still under way.
  public func unload(_ page: PageRef) {
    let items = itemsByPage[page] ?? []
    let typed = items.compactMap { item in drafts[WidgetKey(item)].map { (item, $0) } }
    pageReads[page] = nil
    itemsByPage[page] = nil
    for item in items {
      drafts[WidgetKey(item)] = nil
      committedTexts[WidgetKey(item)] = nil
    }
    releaseUnwantedTargets()
    for (item, text) in typed { startCommit(text, for: item) }
    // After the commits above start, so they put no text back either.
    for item in items { newestCommits[WidgetKey(item)] = nil }
    releaseCursor(of: items)
  }

  /// Takes the cursor out of `items`, the boxes of a page that just unloaded.
  private func releaseCursor(of items: [FormFillItem]) {
    let writes = writes(to: Set(items.map(WidgetKey.init)))
    for item in items {
      guard let widget = item.annotationRef else { continue }
      if widget == focusedWidget { focusedWidget = nil }
      if toldCursors.remove(widget) != nil { tellForm(.blur, item, widget, after: writes) }
    }
  }

  /// A tap on a widget. A checkbox or radio takes its new value, then its
  /// action runs (`activate` runs the action only), whether the value took
  /// or not, as the web's `pressToggle` does; a disabled one only runs the
  /// action. A button, a text field's box and a choice field's box run
  /// their action and write no value, disabled or not, as a click on the
  /// web's box does. A signature or image box becomes the target of the
  /// next picked mark or picture; a disabled one does nothing.
  public func press(_ item: FormFillItem) async {
    guard mode == .fill else { return }
    switch item.control {
    case let .toggle(radio, checked, exportValue, _):
      var writeFailed = false
      if !item.disabled {
        let value: FormValueInput = radio ? .value(value: exportValue) : .checked(checked: !checked)
        if case .failure = await write(value, for: item) { writeFailed = true }
      }
      await activate(item, keepingError: writeFailed)
    case .button, .text, .choice:
      await activate(item)
    case .signature, .image:
      if !item.disabled, let signature {
        do {
          try await signature.setTarget(item.fieldRef)
          error = nil
        } catch { fail(error) }
      }
    }
  }

  /// Writes a text field's value; an empty text clears it. Clears the
  /// widget's draft, and holds the text in ``committedText(for:)`` until the
  /// page's image shows it (``pageRendered(_:)``), unless the form refused it.
  /// A text that changes nothing is held only while an earlier commit of it
  /// still waits for its image. A write that is refused or fails puts the
  /// text back as the draft, unless newer text was typed or committed, or the
  /// page unloaded, since it started, or the model has read the box as
  /// disabled.
  public func commitText(_ text: String, for item: FormFillItem) async {
    guard mode == .fill, !item.disabled else { return }
    await commit(text, for: item, number: beginCommit(text, for: item)) {
      await Self.send(Self.input(text), for: item, to: form)
    }
  }

  /// Makes a commit of `text` the widget's newest, clears its draft and holds
  /// the text. The commit's number, for ``commit(_:for:number:)``.
  private func beginCommit(_ text: String, for item: FormFillItem) -> UInt64 {
    let key = WidgetKey(item)
    commitCount &+= 1
    newestCommits[key] = commitCount
    drafts[key] = nil
    // Held before the write, since the page can be drawn again before the
    // write returns; dropped again when the write fails or is refused.
    //
    // The revision is read before this write can move it, so an image of a
    // later one shows the text. Not covered: another invalidation of the page
    // that is counted after this read and drawn before the write, such as an
    // earlier commit's or an annotation edit's. Its image then counts as
    // later than this text too, and the box can show its old value until the
    // next one.
    //
    // The commits of a text still held stay in the list: when this write
    // changes nothing, no image comes for it, and the text waits for theirs.
    let earlier = committedTexts[key]?.commits ?? []
    committedTexts[key] = page(of: key).map {
      CommittedText(
        commits: earlier + [HeldCommit(number: commitCount, revision: renderRevision?($0))], page: $0, text: text)
    }
    return commitCount
  }

  /// Fits `key`'s held text to the landed commit `number`. `status` is `nil`
  /// for a write that failed.
  private func settleHold(of key: WidgetKey, after number: UInt64, status: FormSetValueStatus?, isNewest: Bool) {
    guard var held = committedTexts[key] else { return }
    if status == .applied {
      // Its image has the last word over the images before it.
      held.commits.removeAll { $0.number < number }
    } else if status != .unchanged, isNewest {
      held.commits = []
    } else {
      // No image comes for this one.
      held.commits.removeAll { $0.number == number }
    }
    guard held != committedTexts[key] else { return }
    // The image of the commit the text waits for now can be up already.
    committedTexts[key] = held.commits.isEmpty || isShown(held) ? nil : held
  }

  /// Whether the page's image is one asked for after `held`'s commit. `false`
  /// when the model can't tell: made without the revisions, or with a reader
  /// that records no images.
  private func isShown(_ held: CommittedText) -> Bool {
    guard let presented = presentedRevision?(held.page), let revision = held.commits.last?.revision
    else { return false }
    return revision < presented
  }

  /// ``commitText(_:for:)`` in any mode, for drafts typed before it changed.
  /// What it could not write, `nil` when the form took the text or it
  /// changed nothing. `send` makes the write.
  @discardableResult
  private func commit(
    _ text: String, for item: FormFillItem, number: UInt64, send: () async -> Result<FormSetValueResult, PDFError>
  ) async -> CommitFailure? {
    let key = WidgetKey(item)
    let written = await landed(await send())
    let status = try? written.get().status
    let isNewest = newestCommits[key] == number
    settleHold(of: key, after: number, status: status, isNewest: isNewest)
    if isNewest {
      newestCommits[key] = nil
      let landed = status == .applied || status == .unchanged
      // A disabled box takes no correction, so a draft there would stop every
      // signing. The loaded item decides, as `item` is the caller's copy.
      if !landed, drafts[key] == nil, let loaded = loadedItem(key), !loaded.disabled { drafts[key] = text }
    }
    switch written {
    case let .failure(error): return .failed(error)
    case let .success(result): return result.status == .rejected ? .refused(field: result.field.name) : nil
    }
  }

  /// Writes `item`'s draft, if it has one, in any ``mode``: the mode keeps
  /// new input out, not text already typed. An editor that closes calls
  /// this, even when it closes because a tool was picked mid-edit.
  public func commitDraft(for item: FormFillItem) async {
    _ = await startDraftCommit(for: item)?.value
  }

  /// ``commitDraft(for:)``, started before it returns, so a
  /// ``cursorMoved(from:to:)`` right after tells the blur after the write.
  package func draftEnded(for item: FormFillItem) { startDraftCommit(for: item) }

  @discardableResult
  private func startDraftCommit(for item: FormFillItem) -> Task<CommitFailure?, Never>? {
    drafts[WidgetKey(item)].map { startCommit($0, for: item) }
  }

  /// Writes every draft typed on a loaded page, in any ``mode``, and
  /// returns once those writes have landed, along with any an
  /// ``unload(_:)`` started. Call it before saving or exporting the
  /// document, so text still in an open editor is in the file, and before
  /// signing; ``sign(_:with:)`` and ``finish(_:with:)`` call it themselves.
  public func commitDrafts() async {
    _ = await commitAll()
  }

  /// ``commitDrafts()``, returning what each commit it waited for could
  /// not write.
  private func commitAll() async -> [CommitFailure] {
    var outcomes: [UInt64: CommitFailure?] = [:]
    var started: [(UInt64, Task<CommitFailure?, Never>)] = []
    for item in itemsByPage.values.joined() {
      guard let text = drafts[WidgetKey(item)] else { continue }
      let task = startCommit(text, for: item)
      // `startCommit` numbered it `commitCount`.
      started.append((commitCount, task))
    }
    // A commit removes itself from `commits` once it lands, so the ones
    // started here are awaited by hand as well.
    for (id, task) in started { outcomes[id] = await task.value }
    while let (id, commit) = commits.first {
      outcomes[id] = await commit.task.value
      commits[id] = nil
    }
    return outcomes.sorted { $0.key < $1.key }.compactMap(\.value)
  }

  /// ``commitDrafts()``, throwing before anything is signed when a draft
  /// did not land: the write's own error for a write that failed, else
  /// `invalid-input` for text the form refused, as the plugin's own `sign`
  /// does for its drafts.
  private func commitBeforeSigning() async throws(PDFError) {
    let failures = await commitAll()
    for case let .failed(error) in failures { throw error }
    let refused = failures.compactMap { failure -> String? in
      if case let .refused(field) = failure { return "'\(field)'" }
      return nil
    }
    guard refused.isEmpty else {
      throw PDFError(
        .invalidInput, detail: "the form refuses what is typed in \(refused.joined(separator: ", ")); nothing is signed")
    }
  }

  /// ``commitDrafts()``, then `SignatureCapability.sign(_:with:)`. The
  /// plugin writes the text typed into its own drafts before it seals, but
  /// this model's drafts are not the plugin's: signing through the
  /// capability alone seals the value the field held before the editor
  /// opened. Nothing is signed when a draft does not land, and its
  /// text comes back as ``commitText(_:for:)`` says, unless its page unloaded
  /// or the box was disabled: one whose write fails lands in ``error`` and
  /// `sign` throws that error; one the form refuses lands in
  /// ``lastRejection`` and `sign` throws `invalid-input`. Text that does not
  /// come back stops only this call. Throws `unsupported` when the model has
  /// no signature plugin.
  public func sign(_ input: SignatureSignInput, with signer: (any SignatureSigner)? = nil) async throws(PDFError)
    -> SignatureCompletion
  {
    let signature = try signaturePlugin()
    try await commitBeforeSigning()
    return try await signature.sign(input, with: signer)
  }

  /// ``sign(_:with:)``, with facts the key's holder states in the signature:
  /// see `SignatureCapability.sign(_:with:claims:)`. Nobody verifies them.
  @_disfavoredOverload  // `form.sign` without labels stays the method above.
  public func sign(
    _ input: SignatureSignInput, with signer: any SignatureSigner, claims: any SignatureClaimsProvider
  ) async throws(PDFError) -> SignatureCompletion {
    let signature = try signaturePlugin()
    try await commitBeforeSigning()
    return try await signature.sign(input, with: signer, claims: claims)
  }

  /// ``commitDrafts()``, then `SignatureCapability.finish(_:with:)`, so
  /// what is sealed is the text on screen. Nothing is signed when a draft
  /// does not land, and its text comes back, unless its page unloaded or the
  /// box was disabled, as for ``sign(_:with:)``: one whose write fails lands
  /// in ``error`` and `finish` throws that error; one the form refuses lands
  /// in ``lastRejection`` and `finish` throws `invalid-input`. `nil` options
  /// are the defaults. Throws `unsupported` when the model has no signature
  /// plugin.
  public func finish(
    _ options: SignatureFinishOptions? = nil, with signer: (any SignatureSigner)? = nil
  ) async throws(PDFError) -> SignatureFinishResult {
    let signature = try signaturePlugin()
    try await commitBeforeSigning()
    return try await signature.finish(options ?? SignatureFinishOptions(), with: signer)
  }

  /// ``finish(_:with:)``, with facts the key's holder states in the signature:
  /// see `SignatureCapability.sign(_:with:claims:)`. Nobody verifies them.
  @_disfavoredOverload  // `form.finish` without labels stays the method above.
  public func finish(
    _ options: SignatureFinishOptions? = nil, with signer: any SignatureSigner,
    claims: any SignatureClaimsProvider
  ) async throws(PDFError) -> SignatureFinishResult {
    let signature = try signaturePlugin()
    try await commitBeforeSigning()
    return try await signature.finish(options ?? SignatureFinishOptions(), with: signer, claims: claims)
  }

  private func signaturePlugin() throws(PDFError) -> SignatureCapability {
    guard let signature else {
      throw PDFError(.unsupported, detail: "the form layer has no signature plugin")
    }
    return signature
  }

  /// Commits `text` in a task of its own, which ``commitDrafts()`` waits
  /// for. Clears the draft now, so no second commit starts for it.
  @discardableResult
  private func startCommit(_ text: String, for item: FormFillItem) -> Task<CommitFailure?, Never> {
    let id = beginCommit(text, for: item)
    // Runs on the main actor once this returns, so it is in `commits`
    // before it can remove itself.
    let (before, form) = (draftWrite, form)
    let write = Task {
      await before?()
      return await Self.send(Self.input(text), for: item, to: form)
    }
    let task = Task {
      let failure = await self.commit(text, for: item, number: id) { await write.value }
      self.commits[id] = nil
      return failure
    }
    commits[id] = StartedCommit(key: WidgetKey(item), task: task, written: Task { _ = await write.value })
    return task
  }

  /// The writes of the started commits to `boxes`.
  private func writes(to boxes: Set<WidgetKey>) -> [Task<Void, Never>] {
    commits.values.filter { boxes.contains($0.key) }.map(\.written)
  }

  /// Writes a choice: a dropdown takes the first value, a list box all of them.
  public func select(_ values: [String], for item: FormFillItem) async {
    guard mode == .fill, !item.disabled, case let .choice(list, _, _, _, _) = item.control else { return }
    _ = await write(list ? .selectedValues(values: values) : .value(value: values.first), for: item)
  }

  /// Sets the text typed into a widget and not yet committed. A disabled box
  /// takes none, and keeps a draft it already had.
  public func setDraft(_ text: String, for item: FormFillItem) {
    guard !item.disabled else { return }
    drafts[WidgetKey(item)] = text
  }

  /// The text typed into a widget's editor and not yet committed, or `nil`
  /// when it has no draft.
  ///
  /// - Parameter item: The widget whose draft to read.
  public func draft(for item: FormFillItem) -> String? { drafts[WidgetKey(item)] }

  /// Text ``commitText(_:for:)`` wrote that the page image may not show yet.
  public func committedText(for item: FormFillItem) -> String? { committedTexts[WidgetKey(item)]?.text }

  /// The page image of `page` was drawn again: drops the committed texts it
  /// shows. Those are the ones committed before the image's revision was asked
  /// for.
  ///
  /// Every text on the page goes when the model can't tell which image shows:
  /// it was made without the page's revisions, or its presented revision is 0
  /// because the reader records no images. If you draw the page images
  /// yourself, call `StageReaderModel.pagePresented(_:revision:)` before this,
  /// so a text waits for its own image. `StageReaderView` calls it for you.
  public func pageRendered(_ page: PageRef) {
    let presented = presentedRevision?(page) ?? 0
    // A text goes even while its write still runs: no later image has to come,
    // and the text would stay for good.
    let shown = committedTexts.filter { _, held in held.page == page && (presented == 0 || isShown(held)) }.keys
    for key in shown { committedTexts[key] = nil }
  }

  /// Asks the widget's control for the cursor. Whether a control took it;
  /// ``focusedWidget`` follows on the main actor, unless the page unloads or
  /// ``mode`` leaves `.fill` on the way. `false`, without asking, while
  /// ``mode`` isn't `.fill`. A failed move gives `false` too, and lands in
  /// ``error``. With a stage, `true` can also mean the form waits for the
  /// box's page to come in, and that wait can run out with no cursor moved
  /// and no error.
  @discardableResult
  public func focus(_ item: FormFillItem) async -> Bool {
    guard mode == .fill else { return false }
    // Before the form answers: a Next that waits may go on first.
    if item.annotationRef != latestCursor { boxChanges &+= 1 }
    do {
      return try await form.focus(item.fieldRef, options: FormFocusOptions(widget: item.annotationRef))
    } catch {
      fail(error)
      return false
    }
  }

  /// Moves the cursor to the next field in Tab's order, or the previous
  /// one. Whether a control took it; `false` when the cursor leaves the
  /// form. ``focusedWidget`` follows on the main actor, unless the page
  /// unloads or ``mode`` leaves `.fill` on the way. `false`, without moving,
  /// while ``mode`` isn't `.fill`. A failed move gives `false` too, and lands
  /// in ``error``. With a stage, `true` can also mean the form waits for the
  /// box's page to come in, and that wait can run out with no cursor moved
  /// and no error.
  ///
  /// It first waits until the form knows where the cursor is, and so until
  /// the text typed in the boxes the cursor left is written. Nothing bounds
  /// that wait. A call cancelled meanwhile gives `false` after it, and moves
  /// nothing. So does one during whose wait the cursor was sent to another
  /// box, by a tap or ``focus(_:)``. Two calls that wait at the same time
  /// move one box, not two.
  @discardableResult
  public func focusNext(backward: Bool) async -> Bool {
    let changes = boxChanges
    // The form starts from the box it was last told of.
    await cursorCallsEnd()
    guard mode == .fill, !Task.isCancelled, changes == boxChanges else { return false }
    do {
      return try await form.focusNext(FormFocusNextOptions(backward: backward))
    } catch {
      fail(error)
      return false
    }
  }

  /// The view's control took the cursor: the form's next move starts from
  /// `item`. Does nothing for a box on a page that isn't loaded: one that
  /// has unloaded, or never was loaded.
  public func controlFocused(_ item: FormFillItem) async {
    await focused(item)?.value
  }

  /// The view's control lost the cursor. ``focusedWidget`` is `nil` before
  /// this waits for anything, unless it is another box by now; the form is
  /// told once the box's drafts are written, and once for each
  /// ``controlFocused(_:)``: not for a box that never reported one, which is
  /// only released, nor for one whose page unloaded since, which told the
  /// form already.
  public func controlBlurred(_ item: FormFillItem) async {
    await blurred(item)?.value
  }

  /// The view's cursor left the box of `left` and went into `entered`'s.
  /// Keeps that order with every move reported before and after, which tasks
  /// that call ``controlBlurred(_:)`` and ``controlFocused(_:)`` would not.
  package func cursorMoved(from left: FormFillItem?, to entered: FormFillItem?) {
    if let left { blurred(left) }
    if let entered { focused(entered) }
  }

  @discardableResult
  private func focused(_ item: FormFillItem) -> Task<Void, Never>? {
    // A page that isn't loaded has no control, and nothing would tell of its blur.
    guard let widget = item.annotationRef, loadedItem(WidgetKey(item)) != nil else { return nil }
    toldCursors.insert(widget)
    // Not a change where Next sent it: `cursorRequested` set `latestCursor`.
    if widget != latestCursor { boxChanges &+= 1 }
    latestCursor = widget
    return tellForm(.focus, item, widget)
  }

  @discardableResult
  private func blurred(_ item: FormFillItem) -> Task<Void, Never>? {
    guard let widget = item.annotationRef else { return nil }
    if widget == awaitedCursor { releaseAwaitedCursor() }
    // Telling the form would run the box's on-blur action.
    guard toldCursors.remove(widget) != nil else { return nil }
    // Not left to the form's event, which comes only after the writes: until
    // then a request for this box would publish nothing and open no editor.
    if widget == focusedWidget { focusedWidget = nil }
    return tellForm(.blur, item, widget, after: writes(to: [WidgetKey(item)]))
  }

  /// Tells the form `widget` took or lost the cursor, after the calls before
  /// this one and `writes`. The task doesn't hold the model, so a call still
  /// goes out when the view drops it.
  ///
  /// Nothing bounds this wait: a form write that never returns holds this
  /// call, and every one behind it. See #71; no timeout until a hung write
  /// has been seen.
  @discardableResult
  private func tellForm(
    _ event: FormWidgetEvent, _ item: FormFillItem, _ widget: AnnotationRef,
    after writes: [Task<Void, Never>] = []
  ) -> Task<Void, Never> {
    let (before, form, previous) = (cursorCall, form, lastCursorCall)
    let field = item.fieldRef
    let call = Task {
      await previous?.value
      for write in writes { await write.value }
      await before?(event, widget)
      try? await form.notifyWidgetEvent(field, widget: widget, event: event)
    }
    lastCursorCall = call
    return call
  }

  /// Returns when every cursor call made so far has ended.
  package func cursorCallsEnd() async { await lastCursorCall?.value }

  /// Whether `item`'s box gets a target: any box that isn't disabled. The
  /// form stops at every field the user may fill in, buttons and signature
  /// boxes too, and a stop with no target lent waits for a control to come
  /// (or, with no stage, ends the move). Only a text box's target takes the
  /// cursor (``publishCursorBoxes(_:)``); the others decline, so the form
  /// passes over them.
  private static func lendsTarget(_ item: FormFillItem) -> Bool {
    !item.disabled && item.annotationRef != nil
  }

  /// The widgets on loaded pages whose box gets a target.
  private var wantedTargets: Set<AnnotationRef> {
    Set(itemsByPage.values.joined().filter(Self.lendsTarget).compactMap(\.annotationRef))
  }

  /// Lends a target for each loaded widget that isn't disabled, and takes
  /// back the others'. Only a text box's target takes the cursor.
  ///
  /// Performance: each target is a bridge call of its own, and the wanted
  /// set is read again after each, so a page of many widgets lends them one
  /// by one; the binding has no call that lends several at once.
  private func syncTargets() async {
    releaseUnwantedTargets()
    let form = form
    for widget in wantedTargets where targets[widget] == nil && !lending.contains(widget) {
      lending.insert(widget)
      let target = BoxTarget(widget: widget, boxes: cursorBoxes) { [weak self] widget in
        Task { @MainActor in
          await self?.cursorHop?(widget)
          self?.cursorRequested(widget)
        }
      }
      let registration = try? await form.attachFocusTarget(widget, target: target)
      lending.remove(widget)
      guard let registration else { continue }
      // The page may have gone while the target was lent.
      if targets[widget] == nil, wantedTargets.contains(widget) {
        targets[widget] = registration
      } else {
        registration.unregister()
      }
    }
  }

  /// Takes back the targets of widgets no longer loaded or no longer taking
  /// the cursor, and publishes which boxes take it now. An awaited box among
  /// them opens no editor, so it gives the cursor back.
  private func releaseUnwantedTargets() {
    let wanted = wantedTargets
    if let awaitedCursor, !wanted.contains(awaitedCursor) { releaseAwaitedCursor() }
    for (widget, registration) in targets where !wanted.contains(widget) {
      registration.unregister()
      targets[widget] = nil
    }
    publishCursorBoxes(wanted)
  }

  private func releaseAllTargets() {
    for registration in targets.values { registration.unregister() }
    targets = [:]
  }

  /// Publishes the boxes that take the cursor now: the text boxes among
  /// the lent targets, while the fields take input.
  private func publishCursorBoxes(_ wanted: Set<AnnotationRef>? = nil) {
    guard mode == .fill else { return cursorBoxes.set([]) }
    let wanted = wanted ?? wantedTargets
    let textBoxes = itemsByPage.values.joined().compactMap { item -> AnnotationRef? in
      guard case .text = item.control, let widget = item.annotationRef, wanted.contains(widget) else { return nil }
      return widget
    }
    cursorBoxes.set(Set(textBoxes))
  }

  /// The form moved the cursor into `widget`'s box. The page may have
  /// unloaded, or the box or every field stopped taking input, on the way
  /// here: no control takes the cursor then.
  private func cursorRequested(_ widget: AnnotationRef) {
    guard mode == .fill, let item = itemsByPage.values.joined().first(where: { $0.annotationRef == widget }),
      !item.disabled
    else { return }
    // A box that has the cursor already opens no editor to wait for.
    guard focusedWidget != widget else { return }
    // Not before: a request that publishes nothing moves no cursor, so the
    // event of the box the view reported last still counts.
    latestCursor = widget
    if case .text = item.control { awaitedCursor = widget } else { awaitedCursor = nil }
    focusedWidget = widget
  }

  /// Stops waiting for the awaited box's editor, and takes the cursor out of
  /// the box if the form was never told it is there: the form has none to
  /// drop then, and sends no event.
  private func releaseAwaitedCursor() {
    if let widget = awaitedCursor, !toldCursors.contains(widget), widget == focusedWidget { focusedWidget = nil }
    awaitedCursor = nil
  }

  /// Follows the form until the calling task is cancelled or the document
  /// closes.
  public func start() async {
    observation &+= 1
    let session = observation
    await observeCapability(
      viewer: form.viewer, events: form.events,
      initial: {
        guard self.observation == session else { return }
        await self.refreshLayer()
        await self.syncTargets()
      },
      // Performance: a revision is often a scroll or a zoom, and each one
      // costs two bridge reads here. The layer mode follows the active tool,
      // which sends no form event; an interaction tool event, if the model
      // took one, would let it read only then.
      refresh: { if self.observation == session { await self.refreshLayer() } },
      receive: { event in
        guard self.observation == session else { return }
        await self.receive(event)
      })
    // The session is over: the form gets no cursor from this model until a
    // page loads or a session starts again.
    if observation == session { releaseAllTargets() }
  }

  private func receive(_ event: FormEvent) async {
    switch event {
    case let .focusChanged(_, widget):
      if let widget {
        // The form has a cursor only where it was told of one, so an event
        // for a box that has reported its blur since, or that the cursor has
        // moved on from, is out of date.
        guard toldCursors.contains(widget), widget == latestCursor else { break }
      } else if awaitedCursor != nil || focusedWidget.map(toldCursors.contains) == true {
        // An earlier box's blur: the editor the cursor left lets go of it
        // before the next one takes it, and the form drops its cursor in
        // between. The box that has it now has not reported a blur.
        break
      }
      awaitedCursor = nil
      if focusedWidget != widget { focusedWidget = widget }
    case .valueChanged, .fieldCreated, .fieldUpdated, .fieldDeleted, .resynced, .groupsChanged:
      await reloadLoadedPages()
    case .validationRejected, .designGroupChanged:
      break
    }
    await refreshLayer()
  }

  private func refreshLayer() async {
    do {
      let mode = try await form.layerMode()
      let formSettings = try await form.settings()
      let settings = formSettings.fields
      guard !Task.isCancelled else { return }
      if self.mode != mode {
        self.mode = mode
        publishCursorBoxes()
        // No editor opens outside fill.
        if mode != .fill { releaseAwaitedCursor() }
      }
      if self.settings != settings { self.settings = settings }
      // Which boxes are disabled and their tints follow the settings, and a
      // settings change sends a state revision but no form event.
      if itemSettings != formSettings {
        itemSettings = formSettings
        await reloadLoadedPages()
        if Task.isCancelled { itemSettings = nil }
      }
    } catch {}
  }

  /// Writes `value` and reads the loaded pages again. The write's result,
  /// or the error it failed with.
  private func write(_ value: FormValueInput, for item: FormFillItem) async -> Result<FormSetValueResult, PDFError> {
    await landed(await Self.send(value, for: item, to: form))
  }

  /// The write alone, without the model.
  private static func send(
    _ value: FormValueInput, for item: FormFillItem, to form: FormCapability
  ) async -> Result<FormSetValueResult, PDFError> {
    do { return .success(try await form.setValue(value, for: item.fieldRef)) } catch {
      return .failure(controlError(error))
    }
  }

  /// A text box's text as the form takes it: an empty one clears the field.
  private static func input(_ text: String) -> FormValueInput { .value(value: text.isEmpty ? nil : text) }

  /// Publishes what became of a write, and reads the loaded pages again when
  /// it went through. `sent`, for the caller.
  private func landed(_ sent: Result<FormSetValueResult, PDFError>) async -> Result<FormSetValueResult, PDFError> {
    let result: FormSetValueResult
    switch sent {
    case let .failure(failure):
      fail(failure)
      return sent
    case let .success(written): result = written
    }
    lastRejection = result.status == .rejected ? result : nil
    if result.status != .rejected { error = nil }
    // Performance: each write reads every loaded page again, a bridge read
    // per page, though a value most often changes one page. A calculated
    // field elsewhere can change with it, so reading only the item's page
    // would need the form to tell which pages a write touched.
    await reloadLoadedPages()
    return sent
  }

  /// Asks the form to run `item`'s action, and clears ``error`` as its doc
  /// says, unless `keepingError`: the same press's write just set it.
  private func activate(_ item: FormFillItem, keepingError: Bool = false) async {
    guard let widget = item.annotationRef else { return }
    let result: FormActivationResult
    do { result = try await form.activate(widget) } catch {
      fail(error)
      return
    }
    if !keepingError, Self.dispatchedOrApplied(result) { error = nil }
    await reloadLoadedPages()
  }

  /// Whether the actions plugin took the widget's action, even one it then
  /// blocked or that failed, or the form's own scripts wrote something. A
  /// widget with no action gives the form's `unchanged`.
  private static func dispatchedOrApplied(_ result: FormActivationResult) -> Bool {
    switch result {
    case .dispatched: true
    case let .form(result): result.status == .applied
    }
  }

  private func reloadLoadedPages() async {
    for page in itemsByPage.keys {
      // An unload while an earlier page was read leaves this one out.
      guard itemsByPage[page] != nil else { continue }
      let read = nextRead(of: page)
      let items = try? await form.widgets(on: page)
      await widgetsRead?(page)
      guard let items, pageReads[page] == read, !Task.isCancelled else { continue }
      if itemsByPage[page] != items { itemsByPage[page] = items }
    }
    await syncTargets()
  }

  private func nextRead(of page: PageRef) -> UInt64 {
    reads &+= 1
    pageReads[page] = reads
    return reads
  }

  /// Publishes a failed write or cursor move, unless it was cancelled.
  private func fail(_ error: any Error) {
    let error = controlError(error)
    guard error.code != .operationCancelled, !Task.isCancelled else { return }
    self.error = error
  }

  private func page(of key: WidgetKey) -> PageRef? {
    itemsByPage.first { $0.value.contains { WidgetKey($0) == key } }?.key
  }

  private func loadedItem(_ key: WidgetKey) -> FormFillItem? {
    itemsByPage.values.joined().first { WidgetKey($0) == key }
  }

  /// What a commit could not write: text the form refused, in the field
  /// named `field`, or a write that failed.
  private enum CommitFailure {
    case refused(field: String)
    case failed(PDFError)
  }

  /// A commit under way. `written` ends with its write, before the pages are
  /// read again: a blur waits for that.
  private struct StartedCommit {
    let key: WidgetKey
    let task: Task<CommitFailure?, Never>
    let written: Task<Void, Never>
  }

  /// A widget across reads: its item's other fields change with its value.
  private struct WidgetKey: Hashable {
    let field: FormFieldRef
    let annotObjectNumber: UInt32

    init(_ item: FormFillItem) {
      field = item.fieldRef
      annotObjectNumber = item.annotObjectNumber
    }
  }

  private struct CommittedText: Equatable {
    /// The commits whose image the text may wait for, oldest first. It waits
    /// for the last one's.
    var commits: [HeldCommit]
    let page: PageRef
    let text: String
  }

  private struct HeldCommit: Equatable {
    let number: UInt64
    /// The page's render revision when the commit started, `nil` in a model
    /// made without the revisions.
    let revision: UInt64?
  }
}

/// The widgets whose box takes the cursor now, as the form's kernel thread
/// reads them: text boxes only.
private final class CursorBoxes: @unchecked Sendable {
  private let lock = NSLock()
  private var widgets: Set<AnnotationRef> = []

  func set(_ widgets: Set<AnnotationRef>) { lock.withLock { self.widgets = widgets } }

  func contains(_ widget: AnnotationRef) -> Bool { lock.withLock { widgets.contains(widget) } }
}

/// A widget's cursor target. The form calls it on the kernel thread, so it
/// reads ``CursorBoxes`` and hands the move to the main actor without
/// waiting for it.
private final class BoxTarget: FormFocusTarget {
  let widget: AnnotationRef
  let boxes: CursorBoxes
  let request: @Sendable (AnnotationRef) -> Void

  init(widget: AnnotationRef, boxes: CursorBoxes, request: @escaping @Sendable (AnnotationRef) -> Void) {
    self.widget = widget
    self.boxes = boxes
    self.request = request
  }

  func takesCursor() -> Bool { boxes.contains(widget) }

  /// Takes the cursor when the box is a text box that takes input now; a
  /// toggle, a choice, a button or a signature or image box declines it.
  /// `true` before the view has moved it: the view does that once the main
  /// actor runs the request. `select` is not followed; a text box's editor
  /// opens with its cursor at the end.
  func focus(select: Bool) -> Bool {
    guard boxes.contains(widget) else { return false }
    request(widget)
    return true
  }
}
