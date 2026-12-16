import EmbedPDF
import EmbedPDFUI
import Foundation
import Observation

@MainActor
@Observable
final class DocumentModel {
  /// The inspectors over the open document, built from its session.
  struct Panels {
    let document: DocumentInfo
    let metadata: MetadataCapability
    let history: HistoryModel
    let outline: OutlineModel
    let attachments: AttachmentModel
  }

  struct MetadataSheet: Identifiable {
    let id = UUID()
    let metadata: DocumentMetadata
    let custom: CustomMetadata
  }

  /// Opens, unlocks and shows the document. `PDFReaderView` draws its phase.
  /// The four plugins the reader's features leave out are for the panels.
  /// `--form-fields` adds the form layer and opens `form_fields.pdf`; the
  /// other runs leave it out, so the profiled scenario pays nothing for it.
  /// `--combo-action` adds the actions plugin too and opens `combo_action.pdf`.
  let reader = PDFReaderModel(
    features: DocumentModel.showsFormFields ? [.all, .forms] : .all,
    configure: {
      let configured = $0.metadata().history().outline().attachment()
      return DocumentModel.countsActions ? configured.actions(.forCurrentTimeZone(openSequence: .off)) : configured
    })
  private(set) var panels: Panels?
  var error: PDFError?
  private(set) var canAddNote = false
  var isImporting = false
  var metadataSheet: MetadataSheet?
  /// The last link activation the reader reported.
  private(set) var linkActivation: LinkActivation?
  /// With `--combo-action`, how many of the document's actions have run.
  /// `nil` until the model listens for them.
  private(set) var actionCount: Int?
  @ObservationIgnored private var started = false

  private static let countsActions = ProcessInfo.processInfo.arguments.contains("--combo-action")
  private static let showsFormFields =
    countsActions || ProcessInfo.processInfo.arguments.contains("--form-fields")

  /// The open document's session, or `nil` in every phase but ready.
  var session: PDFReaderModel.Session? {
    if case let .ready(session) = reader.phase { session } else { nil }
  }

  func task() async {
    guard !started else { return }
    started = true
    if ProcessInfo.processInfo.arguments.contains("--attachment-fixture") {
      do {
        let folder = try FileManager.default.url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
        try Data("Attachment file picker round trip".utf8).write(to: folder.appendingPathComponent("attachment-fixture.txt"), options: .atomic)
      } catch {
        self.error = PDFError(.operationFailed, detail: error.localizedDescription, name: "FileError")
      }
    }
    await open(bundled: Self.countsActions ? "combo_action" : Self.showsFormFields ? "form_fields" : "report")
    if ProcessInfo.processInfo.arguments.contains("--abutting-fields") { await addAbuttingCheckboxes() }
    if ProcessInfo.processInfo.arguments.contains("--combo-disabled") { await disableComboBox() }
  }

  /// `--combo-disabled`, with `--combo-action`: makes the combo box read-only.
  private func disableComboBox() async {
    guard let session else { return }
    do {
      let form = try await session.viewer.form(for: session.document)
      guard let country = try await form.fields().first(where: { $0.name == "country" }) else { return }
      _ = try await form.update(country.fieldRef, FormFieldPatch(readOnly: true))
    } catch {
      self.error = error
    }
  }

  /// `--abutting-fields`, with `--form-fields`: a grid of three by three
  /// checkboxes, 20 points square, each touching its neighbours, below the
  /// fixture's own fields on the first page. No tap area reaches past them,
  /// so a UI test can tap boxes that get none.
  private func addAbuttingCheckboxes() async {
    guard let session, let page = session.pages.first?.page else { return }
    do {
      let form = try await session.viewer.form(for: session.document)
      for row in 0..<3 {
        for column in 0..<3 {
          let bounds = Rect(x: 72 + 20 * Double(column), y: 500 + 20 * Double(row), width: 20, height: 20)
          _ = try await form.create(
            FormCreateFieldInput(family: .checkbox, name: "grid_\(row)_\(column)", page: page, bounds: bounds))
        }
      }
    } catch {
      self.error = error
    }
  }

  func sampleButtonTapped(_ name: String) async {
    await open(bundled: name)
  }

  func openButtonTapped() {
    isImporting = true
  }

  func fileImported(_ result: Result<URL, any Error>) async {
    guard case let .success(url) = result else { return }
    let accessing = url.startAccessingSecurityScopedResource()
    defer { if accessing { url.stopAccessingSecurityScopedResource() } }
    guard let data = try? Data(contentsOf: url) else { return }
    await reader.open(data, name: url.lastPathComponent)
  }

  /// Builds the inspectors for the session the reader now shows, or drops
  /// them when it shows none. The view runs it each time the ready document
  /// changes, which covers an unlock made in the reader's own prompt.
  func sessionChanged() async {
    panels = nil
    canAddNote = false
    linkActivation = nil
    guard let session else { return }
    let viewer = session.viewer
    let document = session.document
    do {
      let built = Panels(
        document: document,
        metadata: try await viewer.metadata(for: document),
        history: HistoryModel(viewer: viewer, history: try await viewer.history(for: document)),
        outline: OutlineModel(viewer: viewer, outline: try await viewer.outline(for: document)),
        attachments: AttachmentModel(viewer: viewer, attachments: try await viewer.attachments(for: document)))
      // A document opened while these were read has its own run.
      guard self.session?.document.id == document.id else { return }
      panels = built
    } catch {
      guard self.session?.document.id == document.id else { return }
      self.error = error
    }
    await refreshCanAddNote()
  }

  /// `--combo-action`: counts the actions the open document runs, whatever
  /// started them, until the view's task is cancelled for the next document.
  func countActions() async {
    actionCount = nil
    guard Self.countsActions, let session else { return }
    do {
      let events = try await session.viewer.actions(for: session.document).events
      guard !Task.isCancelled else { return }
      actionCount = 0
      for await event in events {
        if case .executed = event { actionCount = (actionCount ?? 0) + 1 }
      }
    } catch {
      self.error = error
    }
  }

  func metadataButtonTapped() async {
    guard let panels else { return }
    do {
      try await panels.metadata.refresh()
      try await panels.metadata.refreshCustom()
      if let metadata = try await panels.metadata.snapshot() {
        metadataSheet = MetadataSheet(metadata: metadata, custom: try await panels.metadata.customSnapshot() ?? [:])
      }
    } catch {
      self.error = error
    }
  }

  func addNoteButtonTapped() async {
    guard let session, let page = session.pages.first?.page else { return }
    do {
      _ = try await session.viewer.annotations(for: session.document).create(
        NoteAnnotationDraft(rect: Rect(x: 72, y: 72, width: 24, height: 24), contents: "A note"), on: page)
      error = nil
    } catch { self.error = error }
    await refreshCanAddNote()
  }

  func linkActivated(_ activation: LinkActivation) {
    linkActivation = activation
  }

  func errorDismissed() {
    error = nil
  }

  private func refreshCanAddNote() async {
    guard let session else { return }
    let allowed = (try? await session.viewer.annotations(for: session.document).canCreate()) ?? false
    if self.session?.document.id == session.document.id { canAddNote = allowed }
  }

  private func open(bundled name: String) async {
    guard
      let url = Bundle.main.url(forResource: name, withExtension: "pdf"),
      let data = try? Data(contentsOf: url)
    else { return }
    await reader.open(data, name: "\(name).pdf")
  }
}
