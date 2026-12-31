public import CoreGraphics
public import EmbedPDFBindings

/// The stamp plugin's live settings: `previewWidth`, the cached preview's
/// width in device pixels, and `dynamic`, whether a form-backed asset is
/// evaluated when it's armed.
public typealias StampSettings = EmbedPDFBindings.StampSettings
import Foundation
import ImageIO

/// Installs the stamp plugin: `ViewerConfig(stamp: StampConfig())`. It's
/// also the patch `StampCapability.updateSettings(_:)` takes.
///
/// `previewWidth` is the cached preview's width in device pixels (`nil` is
/// 256). `dynamic` evaluates a form-backed asset when it's armed (`nil` is
/// `true`); whether its scripts run is the target document's actions
/// plugin's call.
public typealias StampConfig = EmbedPDFBindings.StampConfig
/// A stamp library: a PDF whose pages are its assets.
///
/// `id` stays the same when you rename it. `kind` is `stamps`,
/// `signatures`, or one of your own, and `assetIds` lists its assets in
/// display order.
public typealias StampLibrary = EmbedPDFBindings.StampLibrary
/// One stamp in a library: a page of the library's PDF.
///
/// `id` is `libraryId:name`, so it changes when the asset moves to another
/// library. `size` is its own size in PDF points, and `page` is the library
/// page that holds it. `label` is what a picker shows.
public typealias StampAsset = EmbedPDFBindings.StampAsset
/// What an asset is for: `.stamp`, `.signature` or `.initials`.
public typealias StampAssetKind = EmbedPDFBindings.StampAssetKind
/// New artwork for an asset: `.ink` strokes in PDF points, `.text` in a
/// font family, an `.image` (PNG or JPEG bytes), or one page of a `.pdf`.
public typealias StampMark = EmbedPDFBindings.StampMark
/// What `StampCapability.createAsset(_:)` makes: the artwork, as
/// `source` bytes (PDF, PNG or JPEG) or as a `mark`, and the asset's
/// library, name, label, kind, subject and categories. A `nil` member takes
/// the plugin's default.
public typealias StampAddAssetInput = EmbedPDFBindings.StampAddAssetInput
/// How `StampCapability.importLibrary(_:options:)` reads a PDF: the `name`
/// when the file has no `/Title` (`nil` is `Stamps`), the `categories`,
/// the assets' `kind`, the `libraryKind`, and the `id` to use over the one
/// the file names (a fresh one when it's left out or taken).
public typealias StampImportOptions = EmbedPDFBindings.StampImportOptions
/// A new library's `id`, `kind` and `categories`. A `nil` member takes the
/// plugin's default.
public typealias StampCreateLibraryOptions = EmbedPDFBindings.StampCreateLibraryOptions
/// A library's new `name` or `categories`. A `nil` member keeps its value.
public typealias StampLibraryPatch = EmbedPDFBindings.StampLibraryPatch
/// An asset's new `label`, `subject` or `categories`. A `nil` member keeps
/// its value; `clearSubject` removes the subject.
public typealias StampAssetPatch = EmbedPDFBindings.StampAssetPatch
/// Which assets `StampCapability.assets(_:)` lists: those of one library,
/// of a kind, or in a category. A `nil` or empty member doesn't filter.
public typealias StampAssetFilter = EmbedPDFBindings.StampAssetFilter
/// What a placement on several pages did: the stamps it placed
/// (`applied`), the pages it `skipped`, and the pages that `failed`, each
/// with its error.
public typealias StampBatchResult = EmbedPDFBindings.StampBatchResult
/// A page a placement failed on, and why.
public typealias StampBatchFailure = EmbedPDFBindings.StampBatchFailure
/// An error inside a batch result: its kernel `code` (match it against
/// ``PDFError/Code``) and a `detail` message.
public typealias StampErrorInfo = EmbedPDFBindings.StampErrorInfo
/// Why a library's bytes changed: it was created, imported, updated or
/// deleted, or one of its assets was created, updated or deleted.
public typealias StampLibraryChangeReason = EmbedPDFBindings.StampLibraryChangeReason
/// What ``StampCapability/events`` delivers.
///
/// `.libraryChanged` says a library's bytes changed and should be saved.
/// The `.library…` and `.asset…` events follow libraries and assets as
/// they're created, updated and deleted. `.armChanged` is a stamp armed on
/// a document, or disarmed when its `asset` is `nil`.
public typealias StampEvent = EmbedPDFBindings.StampEvent
/// One library as a ``StampLibraryStore`` holds it: its `id` and its PDF
/// `bytes`.
public typealias StoredStampLibrary = EmbedPDFBindings.StoredStampLibrary
/// Where your stamp libraries live between launches: each library's PDF
/// bytes by its ID. ``FileStampLibraryStore`` keeps them as files.
///
/// The viewer calls it on its kernel thread and waits for each answer, so
/// keep it to local disk. A `list()` that throws fails
/// `StampCapability.restore(from:)`; a `put` or `delete` that throws loses
/// that one write.
public typealias StampLibraryStore = EmbedPDFBindings.StampLibraryStore

/// A stamp preview: the encoded bytes and, decoded once, the image.
public struct StampPreview: @unchecked Sendable {
  /// The encoded image, or `nil` when the engine made none.
  public let data: Data?
  /// The encoding of `data`, such as `image/png`, when the engine named one.
  public let mimeType: String?
  /// `nil` when there are no bytes or ImageIO can't read them.
  public let image: CGImage?

  init(_ preview: StampAssetPreview) {
    data = preview.bytes
    mimeType = preview.mimeType
    image = preview.bytes.flatMap { bytes in
      CGImageSourceCreateWithData(bytes as CFData, nil).flatMap {
        CGImageSourceCreateImageAtIndex($0, 0, nil)
      }
    }
  }
}

/// The workspace's stamp libraries. Get it with `PDFViewer.stamps()`; the
/// viewer needs `ViewerConfig(stamp: StampConfig())`, plus
/// `interaction: true, annotation: ""` to place. One
/// capability for the whole viewer, and it keeps the viewer alive.
///
/// Libraries open on their own engine thread. On that engine an asset can
/// come from PDF bytes (a library, or `StampAddAssetInput.source`), from ink
/// and text marks, or from a document's annotations
/// (`createAsset(from:in:on:)`); the last two export through the engine's
/// `page.annotations.exportAppearance`.
public struct StampCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> StampSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: StampConfig) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  /// Whether annotations of `document` may become a stamp. A stamp copies
  /// them out of the document, so it needs the `doc.download` permission.
  ///
  /// - Parameter document: The document to ask about; `nil` asks about the
  ///   active document, and is `false` when there's none.
  /// - Throws: ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func canCreateFromAnnotations(in document: DocumentInfo? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canCreateFromAnnotations(documentId: document?.id) }
  }

  let handle: StampHandle
  let viewer: PDFViewer

  /// Every library, or those of the given kinds (`stamps`, `signatures`).
  public func libraries(kinds: [String]? = nil) async throws(PDFError) -> [StampLibrary] {
    try await bridged { try await handle.libraries(kinds: kinds) }
  }

  /// One library, or `nil` when none has that ID.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func library(_ id: String) async throws(PDFError) -> StampLibrary? {
    try await bridged { try await handle.library(id: id) }
  }

  /// Assets in library order, and in each library in display order.
  ///
  /// - Parameter filter: Which library, kind or category to list; `nil`
  ///   lists every asset.
  /// - Throws: ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func assets(_ filter: StampAssetFilter? = nil) async throws(PDFError) -> [StampAsset] {
    try await bridged { try await handle.assets(filter: filter) }
  }

  /// One asset, or `nil` when none has that ID.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func asset(_ id: String) async throws(PDFError) -> StampAsset? {
    try await bridged { try await handle.asset(id: id) }
  }

  /// The preview cached at import. `nil` for an unknown asset.
  public func assetPreview(_ id: String) async throws(PDFError) -> StampPreview? {
    try await bridged { try await handle.assetPreview(id: id) }.map(StampPreview.init)
  }

  /// A fresh render `width` device pixels wide.
  public func renderAssetPreview(_ id: String, width: Double) async throws(PDFError) -> StampPreview? {
    try await bridgedCancellable { token in
      try await handle.renderAssetPreview(id: id, width: width, cancel: token)
    }.map(StampPreview.init)
  }

  /// The asset's own one-page PDF.
  public func assetBytes(_ id: String) async throws(PDFError) -> Data? {
    try await bridged { try await handle.readAssetBytes(id: id) }
  }

  /// The library's canonical PDF.
  public func exportLibrary(_ id: String) async throws(PDFError) -> Data {
    try await bridgedCancellable { token in try await handle.exportLibrary(id: id, cancel: token) }
  }

  /// Whether `document` (the active document when `nil`) can take a stamp.
  public func canPlace(in document: DocumentInfo? = nil) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canPlace(documentId: document?.id) }
  }

  /// Whether importing a library can work. It's `true` until an import
  /// finds the asset engine isn't a local one, and `true` again once the
  /// asset engine setting changes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func canImport() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canImport() }
  }

  /// Returns the new library's id.
  public func createLibrary(_ name: String, options: StampCreateLibraryOptions = StampCreateLibraryOptions())
    async throws(PDFError) -> String
  {
    try await bridgedCancellable { token in
      try await handle.createLibrary(name: name, options: options, cancel: token)
    }
  }

  /// Renames a library or changes its categories, and rewrites its PDF.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when no library has that ID;
  ///   ``PDFError/Code/operationFailed`` when the library's stored PDF is
  ///   missing or the engine fails to rewrite it;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the viewer is destroyed.
  public func updateLibrary(_ id: String, _ patch: StampLibraryPatch) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.updateLibrary(id: id, patch: patch, cancel: token) }
  }

  /// Returns the library's id. A PDF without a `/Names /Pages` registry
  /// imports one asset per page. Throws `invalid-input` for bytes that
  /// aren't a PDF.
  public func importLibrary(_ data: Data, options: StampImportOptions = StampImportOptions())
    async throws(PDFError) -> String
  {
    try await bridgedCancellable { token in
      try await handle.importLibrary(bytes: data, options: options, cancel: token)
    }
  }

  /// Deletes a library with all its assets. An unknown ID deletes nothing
  /// and doesn't throw.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func deleteLibrary(_ id: String) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.deleteLibrary(id: id, cancel: token) }
  }

  /// Returns the new asset's id.
  public func createAsset(_ input: StampAddAssetInput) async throws(PDFError) -> String {
    try await bridgedCancellable { token in try await handle.createAsset(input: input, cancel: token) }
  }

  /// Annotations on a page of `document` become one stamp, through the
  /// engine's `page.annotations.exportAppearance`. An empty list throws
  /// `invalid-input`.
  public func createAsset(
    from annotations: [AnnotationRef], in document: DocumentInfo, on page: PageRef,
    input: StampAddAssetInput = StampAddAssetInput()
  ) async throws(PDFError) -> String {
    try await bridgedCancellable { token in
      try await handle.createAssetFromAnnotations(
        documentId: document.id, page: page, annotations: annotations, input: input, cancel: token)
    }
  }

  /// Changes an asset's label, subject or categories. Its ID never
  /// changes.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when no asset has that ID;
  ///   ``PDFError/Code/operationFailed`` when its library's stored PDF is
  ///   missing or the engine fails to rewrite it;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the viewer is destroyed.
  public func updateAsset(_ id: String, _ patch: StampAssetPatch) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.updateAsset(id: id, patch: patch, cancel: token) }
  }

  /// Removes an asset from its library. An unknown ID removes nothing and
  /// doesn't throw.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func deleteAsset(_ id: String) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.deleteAsset(id: id, cancel: token) }
  }

  /// Returns the asset's new id (ids carry the library).
  public func moveAsset(_ id: String, to libraryId: String) async throws(PDFError) -> String {
    try await bridgedCancellable { token in
      try await handle.moveAsset(id: id, toLibraryId: libraryId, cancel: token)
    }
  }

  /// Copies an asset within its library.
  ///
  /// - Parameters:
  ///   - id: The asset to copy.
  ///   - label: The copy's label; `nil` is the original's label with
  ///     ` copy` after it.
  /// - Returns: The copy's ID.
  /// - Throws: ``PDFError/Code/notFound`` when no asset has that ID;
  ///   ``PDFError/Code/unsupported`` for a raster asset when the asset
  ///   engine can't flatten pages; ``PDFError/Code/invalidInput`` when the
  ///   stored bytes no longer pass the asset checks;
  ///   ``PDFError/Code/operationFailed`` when the library's stored PDF is
  ///   missing or the engine fails to write the copy;
  ///   ``PDFError/Code/operationCancelled`` when the task is cancelled; or
  ///   ``PDFError/Code/instanceClosed`` once the viewer is destroyed.
  public func duplicateAsset(_ id: String, label: String? = nil) async throws(PDFError) -> String {
    try await bridgedCancellable { token in try await handle.duplicateAsset(id: id, label: label, cancel: token) }
  }

  /// Arms the asset for placement on the next eligible tap in `document`.
  public func arm(_ assetId: String, in document: DocumentInfo, targetWidth: Double? = nil) async throws(PDFError) {
    try await bridgedCancellable { token in
      try await handle.armAsset(documentId: document.id, assetId: assetId, targetWidth: targetWidth, cancel: token)
    }
  }

  /// Place the asset with its middle on `center` (page space) and return
  /// the annotation.
  public func place(
    _ assetId: String, in document: DocumentInfo, on page: PageRef, center: Point,
    targetWidth: Double? = nil, rotation: Double? = nil
  ) async throws(PDFError) -> AnnotationRef {
    try await bridgedCancellable { token in
      try await handle.placeAsset(
        documentId: document.id, assetId: assetId, page: page, center: center, targetWidth: targetWidth,
        rotation: rotation, cancel: token)
    }
  }

  /// The same placement on every page (`nil`) or those listed.
  public func place(
    _ assetId: String, in document: DocumentInfo, onPages pages: [PageRef]?, center: Point,
    targetWidth: Double? = nil, rotation: Double? = nil
  ) async throws(PDFError) -> StampBatchResult {
    try await bridgedCancellable { token in
      try await handle.placeAssetOnPages(
        documentId: document.id, assetId: assetId, pages: pages, center: center, targetWidth: targetWidth,
        rotation: rotation, cancel: token)
    }
  }

  /// Drops the stamp armed on `document`, so the next tap places nothing.
  /// If the stamp tool is still active, the tool from before the arm comes
  /// back. With nothing armed, nothing changes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func disarm(in document: DocumentInfo) async throws(PDFError) {
    try await bridged { try await handle.disarm(documentId: document.id) }
  }

  /// The asset the next tap on `document` places, or `nil` when none is
  /// armed. An arm the annotation plugin already dropped reads as `nil`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` once the viewer is
  ///   destroyed.
  public func armedAsset(in document: DocumentInfo) async throws(PDFError) -> StampAsset? {
    try await bridged { try await handle.armedAsset(documentId: document.id) }
  }

  /// Imports every library `store` holds and returns their ids. One that
  /// fails to import is skipped.
  public func restore(from store: some StampLibraryStore) async throws(PDFError) -> [String] {
    try await bridgedCancellable { token in try await handle.restore(store: store, cancel: token) }
  }

  /// Schedules saves and deletions in `store`, excluding the ids in `except`.
  /// Each library's work runs in order, combining queued changes. Failures
  /// are logged. `unregister()` stops new work, leaving queued work to finish.
  /// Dropping the registration keeps it active until the viewer is destroyed.
  public func persist(to store: some StampLibraryStore, except: [String] = [])
    async throws(PDFError) -> Registration
  {
    let handle = handle
    return Registration(handle: try await bridged {
      try await handle.persist(store: store, except: except)
    })
  }

  /// Library, asset and arming changes. Finishes when the viewer is
  /// destroyed. Each read is a new subscription.
  public var events: AsyncStream<StampEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: StampEventListener where Event == StampEvent {
  func onEvent(event: StampEvent) {
    continuation.yield(event)
  }
}

/// A `StampLibraryStore` over one file per library in `directory`.
public final class FileStampLibraryStore: StampLibraryStore, Sendable {
  /// The folder holding the libraries, one `<id>.pdf` file each, the ID
  /// percent-encoded.
  public let directory: URL

  /// A store in `directory`, which it creates, with any missing parents,
  /// when it isn't there.
  ///
  /// - Throws: The `FileManager` error when the folder can't be created.
  public init(directory: URL) throws {
    self.directory = directory
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
  }

  private func url(_ id: String) -> URL {
    let safe = id.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? id
    return directory.appending(path: "\(safe).pdf")
  }

  /// Every `.pdf` file in ``directory``, sorted by file name, with its ID
  /// read back from the name.
  ///
  /// - Throws: `HostError.Failed` when the folder or a file can't be read.
  public func list() throws -> [StoredStampLibrary] {
    do {
      return try FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: nil)
        .filter { $0.pathExtension == "pdf" }
        .sorted { $0.lastPathComponent < $1.lastPathComponent }
        .map { url in
          let id = url.deletingPathExtension().lastPathComponent.removingPercentEncoding ?? ""
          return StoredStampLibrary(id: id, bytes: try Data(contentsOf: url))
        }
    } catch {
      throw HostError.Failed(detail: "\(error)")
    }
  }

  /// Writes a library's bytes to its file, replacing it atomically.
  ///
  /// - Throws: `HostError.Failed` when the write fails.
  public func put(id: String, bytes: Data) throws {
    do {
      try bytes.write(to: url(id), options: .atomic)
    } catch {
      throw HostError.Failed(detail: "\(error)")
    }
  }

  /// Removes a library's file. A file that's already gone isn't an error.
  ///
  /// - Throws: `HostError.Failed` when the file can't be removed.
  public func delete(id: String) throws {
    do {
      try FileManager.default.removeItem(at: url(id))
    } catch CocoaError.fileNoSuchFile {
    } catch {
      throw HostError.Failed(detail: "\(error)")
    }
  }
}

extension PDFViewer {
  /// The viewer's stamp libraries, shared by every document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.stamp` isn't
  ///   set, or ``PDFError/Code/instanceClosed`` when the viewer is
  ///   destroyed.
  public func stamps() async throws(PDFError) -> StampCapability {
    let handle = try await bridged { try await host.stamp() }
    return StampCapability(handle: handle, viewer: self)
  }
}
