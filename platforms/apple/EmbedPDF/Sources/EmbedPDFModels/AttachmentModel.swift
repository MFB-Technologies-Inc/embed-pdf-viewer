import EmbedPDF
import Foundation
import Observation
import UniformTypeIdentifiers

/// An observable model of the files a document carries, which an attachment
/// list reads and drives.
///
/// The published properties are snapshots of `AttachmentCapability`, read
/// again after each state revision and attachment event while ``task()``
/// runs. A snapshot is one revision behind the kernel until its refresh
/// lands. A refresh that started earlier never overwrites one that started
/// later. The model is main-actor isolated, so read it and call it from the
/// main actor.
///
/// The actions (``reload()``, ``select(_:)``, ``add(_:)``, ``remove(_:)``,
/// ``reveal(_:)``, ``download(_:)`` and ``importFiles(_:)``) run one at a
/// time. While one runs, ``performing`` is `true` and a second call returns
/// at once without doing anything. Each action clears ``error`` when it
/// starts, refreshes the snapshot when it ends, and stores a failure in
/// ``error`` instead of throwing.
///
/// ```swift
/// let attachments = try await viewer.attachments(for: document)
/// let model = AttachmentModel(viewer: viewer, attachments: attachments)
/// // In a view: .task { await model.task() }
/// ```
@MainActor
@Observable
public final class AttachmentModel {
  /// Every file the document carries: its attachments, then the files of its
  /// file attachment annotations, with this session's pending adds and
  /// removes. Empty until ``task()`` has loaded the attachments, and after a
  /// refresh fails.
  public private(set) var files: [AttachedFile] = []
  /// The selected files, in the order they were selected. Empty after a
  /// refresh fails.
  public private(set) var selectedFiles: [AttachedFile] = []
  /// Whether the attachments are read: `.idle` until ``task()`` asks for
  /// them, then `.loading` and `.ready`, or `.forbidden` or `.error`. A
  /// failed refresh leaves the last value in place.
  public private(set) var status: ResourceStatus = .idle
  /// Whether this session may add and remove attachments
  /// (`doc.attachments.modify`). `false` after a refresh fails.
  public private(set) var canAdd = false
  /// Whether this session may take files out (`doc.download`), which
  /// ``download(_:)`` needs. `false` after a refresh fails.
  public private(set) var canDownload = false
  /// Whether the selection is non-empty and the session may remove every
  /// selected file. `false` after a refresh fails.
  public private(set) var canRemoveSelection = false
  /// The `id`s of the files in ``files`` whose change still waits for the
  /// engine, such as an add that hasn't landed.
  public private(set) var pendingIDs: Set<String> = []
  /// `true` while an action runs. Calls made meanwhile do nothing, so you
  /// can disable controls on it.
  public private(set) var performing = false
  /// The last failure: of an action, of a file import or export reported
  /// through ``fileOperationFailed(_:)``, or of a read.
  ///
  /// The next action clears it. A failed read is also cleared when
  /// ``task()`` starts and its first load succeeds; a later refresh that
  /// succeeds doesn't clear it on its own. A cancelled action leaves
  /// `operationCancelled` here.
  public private(set) var error: PDFError?
  @ObservationIgnored private var errorIsReadFailure = false
  @ObservationIgnored private let viewer: PDFViewer
  @ObservationIgnored private let attachments: AttachmentCapability
  @ObservationIgnored private let snapshots = SnapshotRefresh()
  @ObservationIgnored private var observation: UInt64 = 0

  /// Creates a model over a document's attachment capability.
  ///
  /// Nothing is read until ``task()`` or ``refresh()`` runs.
  ///
  /// - Parameters:
  ///   - viewer: The viewer that opened the document. The model follows its
  ///     state revisions.
  ///   - attachments: The capability to read and drive, from
  ///     `PDFViewer.attachments(for:)`.
  public init(viewer: PDFViewer, attachments: AttachmentCapability) {
    self.viewer = viewer
    self.attachments = attachments
  }

  /// Loads the attachments, then keeps the model current until the document
  /// closes, the viewer is destroyed or the calling task is cancelled. After
  /// a close, the final refresh fails with `instanceClosed`.
  ///
  /// Run it from a view's `.task` modifier, so SwiftUI cancels it when the
  /// view goes away. It first calls `AttachmentCapability.ensureLoaded()`,
  /// since nothing reads the attachments when a document opens; a failure of
  /// that load lands in ``error``. After that it refreshes after every state
  /// revision and attachment event, and once more as it returns.
  public func task() async {
    observation &+= 1
    let session = observation
    defer { if observation == session { snapshots.invalidate() } }
    await observeCapability(viewer: viewer, events: attachments.events,
      initial: {
        guard self.observation == session else { return }
        do {
          try await self.attachments.ensureLoaded()
          guard self.observation == session, !Task.isCancelled else { return }
          if self.errorIsReadFailure { self.error = nil; self.errorIsReadFailure = false }
        } catch {
          guard self.observation == session, !Task.isCancelled else { return }
          self.errorIsReadFailure = true
          self.error = controlError(error)
        }
        await self.refresh()
      },
      refresh: { if self.observation == session { await self.refresh() } },
      receive: { _ in if self.observation == session { await self.refresh() } })
    if observation == session { await refresh() }
  }

  /// Reads every published property from the capability now and applies
  /// the values that changed.
  ///
  /// The result is dropped when a later refresh started meanwhile or when
  /// the calling task is cancelled. A failed read empties ``files``,
  /// ``selectedFiles`` and ``pendingIDs``, sets the `can` flags to `false` and
  /// stores the failure in ``error``; this method doesn't throw.
  public func refresh() async {
    await snapshots.run(load: {
      let files = try await self.attachments.files()
      let selected = try await self.attachments.selectedFiles()
      let status = try await self.attachments.status()
      let add = try await self.attachments.canAdd()
      let download = try await self.attachments.canDownload()
      var remove = !selected.isEmpty
      for file in selected { if try await !self.attachments.canRemove(file) { remove = false } }
      var pending: Set<String> = []
      for file in files { if try await self.attachments.isPending(file) { pending.insert(file.id) } }
      return (files, selected, status, add, download, remove, pending)
    }, apply: {
      let (files, selected, status, add, download, remove, pending) = $0
      // Most revisions are a scroll or a zoom: write only what changed, so
      // the views reading these fields stay valid.
      if self.files != files { self.files = files }
      if self.selectedFiles != selected { self.selectedFiles = selected }
      if self.status != status { self.status = status }
      if self.canAdd != add { self.canAdd = add }
      if self.canDownload != download { self.canDownload = download }
      if self.canRemoveSelection != remove { self.canRemoveSelection = remove }
      if self.pendingIDs != pending { self.pendingIDs = pending }
    }, failure: {
      self.files = []; self.selectedFiles = []; self.pendingIDs = []
      self.canAdd = false; self.canDownload = false; self.canRemoveSelection = false
      self.errorIsReadFailure = true
      self.error = controlError($0)
    })
  }

  /// Reads the attachments from the engine again. You rarely need it, since
  /// ``task()`` keeps the model current.
  public func reload() async { _ = await perform { try await self.attachments.refresh() } }
  /// Makes these files the selection.
  ///
  /// - Parameter files: The files to select, from ``files``. An empty list
  ///   clears the selection.
  public func select(_ files: [AttachedFile]) async { _ = await perform { try await self.attachments.select(files) } }
  /// Attaches files to the document as one step of the history.
  ///
  /// Fails with `invalidInput` for a source without a name, and with
  /// `permissionDenied` without `doc.attachments.modify`. A name the
  /// document already has gets a number, so nothing is replaced.
  ///
  /// - Parameter sources: The files to attach, each with a `name`.
  public func add(_ sources: [AttachmentFileSource]) async { _ = await perform { try await self.attachments.add(sources) } }
  /// Removes a file as one step of the history; an undo brings it back.
  ///
  /// - Parameter file: The file to remove: an attachment, or a page's file
  ///   attachment annotation, which needs the annotation plugin.
  public func remove(_ file: AttachedFile) async { _ = await perform { try await self.attachments.remove(file) } }
  /// Selects a page's file annotation and scrolls it into view. Does nothing
  /// for a document-level attachment.
  ///
  /// - Parameter file: The page's file to show.
  public func reveal(_ file: AttachedFile) async { _ = await perform { try await self.attachments.reveal(file) } }
  /// A file's bytes, ready to save, with its name cleaned of control
  /// characters.
  ///
  /// - Parameter file: The file to download. A pending add is waited for.
  /// - Returns: The content, or `nil` when the download fails (the failure
  ///   is in ``error``) or another action is running.
  public func download(_ file: AttachedFile) async -> AttachmentContent? { await perform { try await self.attachments.download(file) } }

  /// Reads files from disk and attaches them, as from a file importer.
  ///
  /// Each file is read off the main actor, inside its security scope when it
  /// has one, and named after its last path component. Its MIME type comes
  /// from its extension. When any file can't be read, none is attached and
  /// the read error lands in ``error``.
  ///
  /// - Parameter urls: File URLs, such as the ones `fileImporter` returns.
  public func importFiles(_ urls: [URL]) async {
    _ = await perform {
      let reading = Task.detached {
        try urls.map { url in
          try Task.checkCancellation()
          let access = url.startAccessingSecurityScopedResource()
          defer { if access { url.stopAccessingSecurityScopedResource() } }
          let bytes = try Data(contentsOf: url, options: .mappedIfSafe)
          try Task.checkCancellation()
          return AttachmentFileSource(data: bytes, name: url.lastPathComponent,
            mimeType: UTType(filenameExtension: url.pathExtension)?.preferredMIMEType)
        }
      }
      let sources = try await withTaskCancellationHandler {
        try await reading.value
      } onCancel: { reading.cancel() }
      try Task.checkCancellation()
      return try await self.attachments.add(sources)
    }
  }

  /// Records a failure from a file importer or exporter in ``error``.
  ///
  /// A user cancellation (`CocoaError.userCancelled`) is ignored. Any other
  /// error that isn't a `PDFError` is stored as `operationFailed` with its
  /// localized description.
  ///
  /// - Parameter failure: The error the importer or exporter reported.
  public func fileOperationFailed(_ failure: any Error) {
    if (failure as NSError).domain == NSCocoaErrorDomain && (failure as NSError).code == CocoaError.userCancelled.rawValue { return }
    errorIsReadFailure = false
    error = controlError(failure)
  }

  private func perform<Value>(_ action: () async throws -> Value) async -> Value? {
    guard !performing else { return nil }
    performing = true
    errorIsReadFailure = false
    error = nil
    defer { performing = false }
    do {
      try Task.checkCancellation()
      let value = try await action()
      try Task.checkCancellation()
      await refresh()
      return value
    } catch {
      await refresh()
      self.errorIsReadFailure = false
      self.error = controlError(error)
      return nil
    }
  }
}
