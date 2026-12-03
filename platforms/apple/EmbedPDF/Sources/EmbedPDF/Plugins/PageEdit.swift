public import EmbedPDFBindings
public import Foundation

/// Where pages go: `.start`, `.end`, or `.before(page:)` or `.after(page:)`
/// a page. A page anchor stays right when other pages are reordered in the
/// meantime.
public typealias PageEditPlacement = EmbedPDFBindings.PageEditPlacement
/// A turn from a page's own rotation: a quarter turn `.clockwise` or
/// `.counterClockwise`, or a `.half` turn.
public typealias PageEditTurn = EmbedPDFBindings.PageEditTurn
/// An absolute `/Rotate`: `.none`, `.clockwise90`, `.clockwise180` or
/// `.clockwise270`.
public typealias PageEditRotation = EmbedPDFBindings.PageEditRotation
/// Options for ``PageEditCapability/insertBlank(_:)``: `count`, 1 when
/// `nil`; `size`, in points, by default the size of the page the new ones go
/// next to, or Letter (612 by 792) in a document with no pages; and
/// `placement`, `.end` when `nil`.
public typealias PageEditBlankOptions = EmbedPDFBindings.PageEditBlankOptions
/// Options for inserting another PDF's pages: `pageIndexes`, the indexes of
/// the pages to take (every page when `nil`; an empty list throws
/// ``PDFError/Code/invalidInput``), and `placement`, `.end` when `nil`.
public typealias PageEditBytesOptions = EmbedPDFBindings.PageEditBytesOptions
/// The document's pages once an edit applied: every page, in display
/// order.
public typealias PageEditLayout = EmbedPDFBindings.PageEditLayout
/// What an insert did: the `inserted` pages, in insertion order, and
/// `pages`, every page of the document after it, in display order.
public typealias PageEditInsertion = EmbedPDFBindings.PageEditInsertion

/// Structural page edits, addressed by `PageRef`: rotate, move, delete,
/// insert and extract. Get one with `PDFViewer.pageEdit(for:)`; the viewer
/// needs `ViewerConfig(pageEdit: true)`. Page-list changes arrive on
/// `PDFViewer.documentEvents` as `.pagesChanged`; this capability has no
/// stream of its own. Cancelling a task skips an edit that hasn't started;
/// one that has started lands. After its document closes, every call
/// throws `instance-closed`.
public struct PageEditCapability: Sendable {
  /// The selected pages, in the order they were selected. Pages the document
  /// no longer has drop out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func selectedPages() async throws(PDFError) -> [PageRef] {
    try await bridged { try await handle.getSelected() }
  }

  /// Makes these pages the selection.
  ///
  /// - Parameter pages: The pages to select. An empty list clears the
  ///   selection, and pages the document doesn't have are left out.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func select(_ pages: [PageRef]) async throws(PDFError) {
    try await bridged { try await handle.select(pages: pages) }
  }

  /// Whether this session may copy pages out of the document
  /// (`doc.download`), which `extract(_:)` needs, and which
  /// `insert(_:from:at:)` needs on the document it copies from.
  /// `duplicate(_:at:)` doesn't: its copies stay in the document.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canExtract() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canExtract() }
  }

  let handle: PageEditHandle
  let viewer: PDFViewer

  /// Whether this caller may edit pages (`doc.pages.assemble`).
  public func canEdit() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canEdit() }
  }

  /// Turn each page from its own rotation.
  public func rotate(_ pages: [PageRef], by turn: PageEditTurn) async throws(PDFError) -> PageEditLayout {
    try await bridgedCancellable { token in try await handle.rotateBy(pages: pages, turn: turn, cancel: token) }
  }

  /// Gives every page the same absolute rotation, as one step of the
  /// history.
  ///
  /// - Parameters:
  ///   - rotation: The `/Rotate` every page gets.
  ///   - pages: The pages to rotate.
  /// - Returns: Every page once the edit applied, in display order.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.pages.assemble`, ``PDFError/Code/invalidInput`` for an empty
  ///   `pages`, ``PDFError/Code/notFound`` for a page that isn't in the
  ///   document, ``PDFError/Code/operationCancelled`` when the task is
  ///   cancelled, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func setRotation(_ rotation: PageEditRotation, of pages: [PageRef]) async throws(PDFError)
    -> PageEditLayout
  {
    try await bridgedCancellable { token in
      try await handle.setRotation(pages: pages, rotation: rotation, cancel: token)
    }
  }

  /// Reorder pages as a contiguous block at `placement`. `.end` puts the
  /// block last. An index counts the pages left once the moved ones are
  /// detached, as the engine does, so an `.index` or an `.after` past them
  /// is refused with `invalid-input`, as it is in the TypeScript plugin.
  /// (That plugin's `'end'` sends the full page count and is refused too;
  /// here it works.)
  public func movePages(_ pages: [PageRef], to placement: PageEditPlacement) async throws(PDFError)
    -> PageEditLayout
  {
    try await bridgedCancellable { token in
      try await handle.movePages(pages: pages, placement: placement, cancel: token)
    }
  }

  /// The engine refuses deleting every page.
  public func deletePages(_ pages: [PageRef]) async throws(PDFError) -> PageEditLayout {
    try await bridgedCancellable { token in try await handle.deletePages(pages: pages, cancel: token) }
  }

  /// Inserts blank pages, as one step of the history.
  ///
  /// - Parameter options: How many pages, their size, and where they go.
  /// - Returns: The new pages and every page after the insert.
  /// - Throws: ``PDFError/Code/permissionDenied`` without
  ///   `doc.pages.assemble`, ``PDFError/Code/notFound`` for a placement page
  ///   that isn't in the document, ``PDFError/Code/operationCancelled`` when
  ///   the task is cancelled, or ``PDFError/Code/instanceClosed`` when the
  ///   document is closed.
  public func insertBlank(_ options: PageEditBlankOptions = PageEditBlankOptions()) async throws(PDFError)
    -> PageEditInsertion
  {
    try await bridgedCancellable { token in try await handle.insertBlank(options: options, cancel: token) }
  }

  /// Pages of another PDF, given as its bytes.
  public func insert(contentsOf data: Data, options: PageEditBytesOptions = PageEditBytesOptions())
    async throws(PDFError) -> PageEditInsertion
  {
    try await bridgedCancellable { token in
      try await handle.insertFromBytes(bytes: data, options: options, cancel: token)
    }
  }

  /// Pages of another open document.
  public func insert(_ pages: [PageRef], from document: DocumentInfo, at placement: PageEditPlacement? = nil)
    async throws(PDFError) -> PageEditInsertion
  {
    try await bridgedCancellable { token in
      try await handle.insertFromDocument(
        documentId: document.id, pages: pages, placement: placement, cancel: token)
    }
  }

  /// Copies of pages; by default right after the last of them.
  public func duplicate(_ pages: [PageRef], at placement: PageEditPlacement? = nil) async throws(PDFError)
    -> PageEditInsertion
  {
    try await bridgedCancellable { token in
      try await handle.duplicate(pages: pages, placement: placement, cancel: token)
    }
  }

  /// A new PDF from a page subset.
  public func extract(_ pages: [PageRef]) async throws(PDFError) -> Data {
    try await bridgedCancellable { token in try await handle.extract(pages: pages, cancel: token) }
  }
}

extension PDFViewer {
  /// The page edit capability for an open document. The viewer needs
  /// `ViewerConfig(pageEdit: true)`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the page edit plugin, ``PDFError/Code/notFound`` for a document
  ///   the viewer doesn't hold, ``PDFError/Code/notReady`` when it hasn't
  ///   finished opening, or ``PDFError/Code/instanceClosed`` after the viewer
  ///   shuts down.
  public func pageEdit(for document: DocumentInfo) async throws(PDFError) -> PageEditCapability {
    let handle = try await bridged { try await host.pageEdit(documentId: document.id) }
    return PageEditCapability(handle: handle, viewer: self)
  }
}
