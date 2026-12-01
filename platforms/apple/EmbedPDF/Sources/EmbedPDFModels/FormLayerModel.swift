import EmbedPDF
import Foundation
import Observation

/// An observable model of a document's form layer: the widgets a native
/// overlay draws on each page it has loaded, and the writes its controls make.
///
/// ``items(on:)`` holds the widgets of each page ``load(_:)`` read, until
/// ``unload(_:)``. A write reads every loaded page again once it lands, so a
/// control that reads its item right after shows the new value. While
/// ``start()`` runs, a confirmed change made elsewhere reads them again too,
/// and ``mode``, ``settings`` and ``focusedWidget`` follow the form.
///
/// While ``mode`` is `.show` or `.design`, ``press(_:)``, ``commitText(_:for:)``
/// and ``select(_:for:)`` do nothing: the fields take no input then. ``mode``
/// is `.fill` until ``start()`` first reads it.
///
/// A text control types into a draft (``setDraft(_:for:)``) and commits it
/// with ``commitText(_:for:)``. The committed text stays in
/// ``committedText(for:)`` until the page image shows it, which the view
/// tells with ``pageRendered(_:)``, so the control can keep drawing it in the
/// meantime. Unloading a page commits its pending drafts.
///
/// A failed read or write leaves the model as it was; a cancelled one is
/// expected whenever a view goes away.
@MainActor
@Observable
public final class FormLayerModel {
  public private(set) var mode: FormLayerMode = .fill
  public private(set) var settings = FormLayerModel.defaultSettings
  public private(set) var focusedWidget: AnnotationRef?
  /// The latest write the form's validation refused; a write it takes
  /// clears it.
  public private(set) var lastRejection: FormSetValueResult?
  private var itemsByPage: [PageRef: [FormFillItem]] = [:]
  private var drafts: [WidgetKey: String] = [:]
  private var committedTexts: [WidgetKey: CommittedText] = [:]
  @ObservationIgnored
  private let form: FormCapability
  @ObservationIgnored
  private let signature: SignatureCapability?
  /// Bumped by each read of a page and by its unload, so an older read
  /// never overwrites a newer one or brings back an unloaded page.
  @ObservationIgnored
  private var pageReads: [PageRef: UInt64] = [:]
  @ObservationIgnored
  private var observation: UInt64 = 0

  /// The plugin's `FORM_DEFAULTS.fields`, until ``start()`` reads the setting.
  package static let defaultSettings = FormFieldSettings(
    border: nil, background: "rgb(255 255 255 / 0.92)", color: "#1f2a44", tint: 0.16, tintColor: nil,
    anyoneTintColor: "#0891b2", placeholder: "rgb(31 42 68 / 0.55)", required: nil)

  public init(form: FormCapability, signature: SignatureCapability?) {
    self.form = form
    self.signature = signature
  }

  /// One item per widget on `page`, empty until ``load(_:)`` has read it.
  public func items(on page: PageRef) -> [FormFillItem] { itemsByPage[page] ?? [] }

  /// Reads `page`'s widgets once the form has read the page.
  public func load(_ page: PageRef) async {
    let read = nextRead(of: page)
    do {
      try await form.ensureLoaded(page)
      let items = try await form.widgets(on: page)
      guard pageReads[page] == read, !Task.isCancelled else { return }
      itemsByPage[page] = items
    } catch {
      // A failed read keeps what the page showed; a cancelled one belongs to
      // a view that went away.
    }
  }

  /// Drops `page`'s widgets, committing any draft typed on it first.
  public func unload(_ page: PageRef) {
    let items = itemsByPage[page] ?? []
    for item in items {
      guard let text = drafts[WidgetKey(item)] else { continue }
      Task { await self.commitText(text, for: item) }
    }
    for item in items {
      drafts[WidgetKey(item)] = nil
      committedTexts[WidgetKey(item)] = nil
    }
    pageReads[page] = nil
    itemsByPage[page] = nil
  }

  /// A tap on a widget. A checkbox or radio takes its new value, then its
  /// action runs (`activate` runs the action only); a disabled one only runs
  /// the action. A button runs its action. A signature or image box becomes
  /// the target of the next picked mark or picture.
  public func press(_ item: FormFillItem) async {
    guard mode == .fill else { return }
    switch item.control {
    case let .toggle(radio, checked, exportValue, _):
      if !item.disabled {
        let value: FormValueInput = radio ? .value(value: exportValue) : .checked(checked: !checked)
        guard await write(value, for: item) else { return }
      }
      await activate(item)
    case .button:
      await activate(item)
    case .signature, .image:
      do { try await signature?.setTarget(item.fieldRef) } catch {}
    case .text, .choice:
      break
    }
  }

  /// Writes a text field's value; an empty text clears it. Clears the
  /// widget's draft, and holds the text in ``committedText(for:)`` until the
  /// page is drawn again, unless the form refused it.
  public func commitText(_ text: String, for item: FormFillItem) async {
    guard mode == .fill else { return }
    let key = WidgetKey(item)
    drafts[key] = nil
    // Held before the write, since the page can be drawn again before the
    // write returns; dropped again when the write fails or is refused.
    let held = page(of: key).map { CommittedText(page: $0, text: text) }
    committedTexts[key] = held
    let written = await write(.value(value: text.isEmpty ? nil : text), for: item)
    if !written || lastRejection != nil, committedTexts[key] == held { committedTexts[key] = nil }
  }

  /// Writes a choice: a dropdown takes the first value, a list box all of them.
  public func select(_ values: [String], for item: FormFillItem) async {
    guard mode == .fill, case let .choice(list, _, _, _, _) = item.control else { return }
    _ = await write(list ? .selectedValues(values: values) : .value(value: values.first), for: item)
  }

  /// The text typed into a widget and not yet committed.
  public func setDraft(_ text: String, for item: FormFillItem) {
    drafts[WidgetKey(item)] = text
  }

  public func draft(for item: FormFillItem) -> String? { drafts[WidgetKey(item)] }

  /// Text ``commitText(_:for:)`` wrote that the page image may not show yet.
  public func committedText(for item: FormFillItem) -> String? { committedTexts[WidgetKey(item)]?.text }

  /// The page image of `page` was drawn again, so it shows every value
  /// committed on it.
  public func pageRendered(_ page: PageRef) {
    let shown = committedTexts.filter { $0.value.page == page }.keys
    for key in shown { committedTexts[key] = nil }
  }

  /// Asks the widget's control for the cursor.
  public func focus(_ item: FormFillItem) async {
    do { _ = try await form.focus(item.fieldRef, options: FormFocusOptions(widget: item.annotationRef)) } catch {}
  }

  /// Moves the cursor to the next field in Tab's order, or the previous one.
  public func focusNext(backward: Bool) async {
    do { _ = try await form.focusNext(FormFocusNextOptions(backward: backward)) } catch {}
  }

  /// Follows the form until the calling task is cancelled or the document
  /// closes.
  public func start() async {
    observation &+= 1
    let session = observation
    await observeCapability(
      viewer: form.viewer, events: form.events,
      initial: { if self.observation == session { await self.refreshLayer() } },
      // Performance: a revision is often a scroll or a zoom, and each one
      // costs two bridge reads here. The layer mode follows the active tool,
      // which sends no form event; an interaction tool event, if the model
      // took one, would let it read only then.
      refresh: { if self.observation == session { await self.refreshLayer() } },
      receive: { event in
        guard self.observation == session else { return }
        await self.receive(event)
      })
  }

  private func receive(_ event: FormEvent) async {
    switch event {
    case let .focusChanged(_, widget):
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
      let settings = try await form.settings().fields
      guard !Task.isCancelled else { return }
      if self.mode != mode { self.mode = mode }
      if self.settings != settings { self.settings = settings }
    } catch {}
  }

  /// Writes `value` and reads the loaded pages again. `false` when the write
  /// failed.
  private func write(_ value: FormValueInput, for item: FormFillItem) async -> Bool {
    do {
      let result = try await form.setValue(value, for: item.fieldRef)
      lastRejection = result.status == .rejected ? result : nil
    } catch {
      return false
    }
    // Performance: each write reads every loaded page again, a bridge read
    // per page, though a value most often changes one page. A calculated
    // field elsewhere can change with it, so reading only the item's page
    // would need the form to tell which pages a write touched.
    await reloadLoadedPages()
    return true
  }

  private func activate(_ item: FormFillItem) async {
    guard let widget = item.annotationRef else { return }
    do { _ = try await form.activate(widget) } catch { return }
    await reloadLoadedPages()
  }

  private func reloadLoadedPages() async {
    for page in itemsByPage.keys {
      let read = nextRead(of: page)
      guard let items = try? await form.widgets(on: page), pageReads[page] == read, !Task.isCancelled
      else { continue }
      if itemsByPage[page] != items { itemsByPage[page] = items }
    }
  }

  private func nextRead(of page: PageRef) -> UInt64 {
    let read = (pageReads[page] ?? 0) &+ 1
    pageReads[page] = read
    return read
  }

  private func page(of key: WidgetKey) -> PageRef? {
    itemsByPage.first { $0.value.contains { WidgetKey($0) == key } }?.key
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
    let page: PageRef
    let text: String
  }
}
