public import EmbedPDFBindings

/// One of the document's attachments, by its `key` in the document's
/// embedded-files name tree.
public typealias AttachmentRef = EmbedPDFBindings.AttachmentRef
/// Where a file lives: `.document(file:)`, one of the document's
/// attachments, or `.page(annotation:)`, a page's file attachment
/// annotation.
public typealias AttachmentHome = EmbedPDFBindings.AttachmentHome
/// One file the document carries, from either home.
///
/// `id` identifies it in ``AttachmentCapability/file(_:)`` and `home` says
/// where it lives. `name` is the name as the file gives it, which can hold
/// control characters; ``AttachmentContent`` carries a cleaned one.
/// `mimeType`, `description`, `sizeBytes`, `md5`, `createdAt` and
/// `modifiedAt` are `nil` when the file doesn't say.
public typealias AttachedFile = EmbedPDFBindings.AttachedFile
/// A file to attach: its `data`, and optionally its `name`, `mimeType` and
/// `description`. ``AttachmentCapability/add(_:)`` needs a `name`; a name
/// the document already has gets a number, such as `notes (2).txt`, so
/// nothing is replaced.
public typealias AttachmentFileSource = EmbedPDFBindings.AttachmentFileSource
/// A downloaded file, ready to save: its `data`, its `name` with control
/// characters and bidi controls taken out (`attachment` when nothing is
/// left), and its declared `mimeType`, `nil` when it has none.
public typealias AttachmentContent = EmbedPDFBindings.AttachmentContent
/// What ``AttachmentCapability/events`` delivers.
///
/// `.changed(kind:files:origin:)` is a confirmed change of the document's
/// attachments, whoever made it. `kind` is `created`, `deleted`, or `restored`
/// when an undo brought a removed file back, and `files` are the files it
/// touched, as they were for a removal. `.resynced(files:)` means the
/// attachments were read from the engine, first or again. A page's file is
/// an annotation, so its changes arrive as the annotation plugin's events.
public typealias AttachmentEvent = EmbedPDFBindings.AttachmentEvent

/// Embedded files from the document and, when installed, its annotation plugin.
public struct AttachmentCapability: Sendable {
  let handle: AttachmentHandle
  let viewer: PDFViewer

  /// Document attachments in name-tree order, followed by page files in
  /// annotation order. The document list appears once loaded (`ensureLoaded()`)
  /// and includes pending additions and removals. Page files need the
  /// annotation plugin.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func files() async throws(PDFError) -> [AttachedFile] {
    try await bridged { try await handle.files() }
  }

  /// One file.
  ///
  /// - Parameter id: The file's ``AttachedFile`` `id`.
  /// - Returns: The file, or `nil` when the list doesn't have it.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func file(_ id: String) async throws(PDFError) -> AttachedFile? {
    try await bridged { try await handle.file(id: id) }
  }

  /// The selected files, in the order they were selected. Files the list no
  /// longer has drop out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func selectedFiles() async throws(PDFError) -> [AttachedFile] {
    try await bridged { try await handle.selectedFiles() }
  }

  /// Makes these files the selection.
  ///
  /// - Parameter files: The files to select. An empty list clears the
  ///   selection.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func select(_ files: [AttachedFile]) async throws(PDFError) {
    try await bridged { try await handle.select(files: files) }
  }

  /// For a document file, whether its key is missing from the confirmed
  /// list, even after removal. For a page file, whether its annotation
  /// has a pending change.
  ///
  /// - Parameter file: The file to check.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isPending(_ file: AttachedFile) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isPending(file: file) }
  }

  /// Whether the attachments are read: `.idle` until `ensureLoaded()` asks,
  /// then `.loading` and `.ready`, or `.forbidden` or `.error`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func status() async throws(PDFError) -> ResourceStatus {
    try await bridged { try await handle.status() }
  }

  /// Whether this session may take files out (`doc.download`), which
  /// `download(_:)` needs.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canDownload() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canDownload() }
  }

  /// Whether this session may add and remove attachments
  /// (`doc.attachments.modify`).
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canAdd() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canAdd() }
  }

  /// Whether this session may remove a file: `canAdd()` for an attachment,
  /// and the annotation plugin's delete check for a page's file. `false` for a
  /// page's file without the annotation plugin.
  ///
  /// - Parameter file: The file to check.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canRemove(_ file: AttachedFile) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canRemove(file: file) }
  }

  /// Goes to a page's file: selects its annotation and scrolls it into
  /// view, a third of the way down. Without a stage it only selects. It does
  /// nothing for an attachment, or without the annotation plugin.
  ///
  /// - Parameter file: The file to show.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func reveal(_ file: AttachedFile) async throws(PDFError) {
    try await bridged { try await handle.reveal(file: file) }
  }

  /// Reads the attachments unless they're read or being read. Nothing reads
  /// them when a document opens. It returns once they've landed and
  /// `.resynced` has fired; after a failure, the next call reads again.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func ensureLoaded() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.ensureLoaded(cancel: token) }
  }

  /// Reads the attachments again. You rarely need it: ``events`` keeps them
  /// current.
  ///
  /// - Throws: ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func refresh() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.refresh(cancel: token) }
  }

  /// Attaches files to the document as one step of the history. They show
  /// at once, pending, and ``events`` delivers `.changed`.
  ///
  /// - Parameter sources: The files to attach, each with a `name`.
  /// - Returns: The engine's records of the new files, in the order given.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.attachments.modify`, ``PDFError/Code/invalidInput`` for a source
  ///   without a name, ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func add(_ sources: [AttachmentFileSource]) async throws(PDFError) -> [AttachedFile] {
    try await bridgedCancellable { token in try await handle.add(sources: sources, cancel: token) }
  }

  /// Removes a file as one step of the history: an attachment, or a page's
  /// file attachment annotation through the annotation plugin. It goes at
  /// once. Undo can restore a document attachment only if its key is free.
  ///
  /// - Parameter file: The file to remove.
  /// - Throws: ``PDFError/Code/permissionDenied`` without the permission
  ///   `canRemove(_:)` checks, ``PDFError/Code/notFound`` for a file the
  ///   document doesn't have, ``PDFError/Code/operationCancelled`` when the
  ///   task is cancelled, or ``PDFError/Code/instanceClosed`` when the
  ///   document is closed.
  public func remove(_ file: AttachedFile) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.remove(file: file, cancel: token) }
  }

  /// A file's bytes, ready to save. A pending add is waited for.
  ///
  /// - Parameter file: The file to download.
  /// - Returns: The bytes, the cleaned name and the declared type.
  /// - Throws: ``PDFError/Code/permissionDenied`` without `doc.download`,
  ///   ``PDFError/Code/notFound`` for a file the document doesn't have,
  ///   ``PDFError/Code/invalidInput`` for a file that decodes past the
  ///   engine's limit, ``PDFError/Code/operationCancelled`` when the task
  ///   is cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func download(_ file: AttachedFile) async throws(PDFError) -> AttachmentContent {
    try await bridgedCancellable { token in try await handle.download(file: file, cancel: token) }
  }

  /// Each read is a new subscription.
  public var events: AsyncStream<AttachmentEvent> { viewer.registry.stream { handle.subscribe(listener: $0) } }
}

extension EventRelay: AttachmentEventListener where Event == AttachmentEvent {
  func onEvent(event: AttachmentEvent) { continuation.yield(event) }
  func onEnd() { continuation.finish() }
}

extension PDFViewer {
  /// The attachment capability for an open document. The viewer needs
  /// `ViewerConfig(attachment: true)`, and `annotation` too for the pages'
  /// files.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the attachment plugin, ``PDFError/Code/notFound`` for a
  ///   document the viewer doesn't hold, ``PDFError/Code/notReady`` when it
  ///   hasn't finished opening, or ``PDFError/Code/instanceClosed`` after the
  ///   viewer shuts down.
  public func attachments(for document: DocumentInfo) async throws(PDFError) -> AttachmentCapability {
    let handle = try await bridged { try await host.attachments(documentId: document.id) }
    return AttachmentCapability(handle: handle, viewer: self)
  }
}
