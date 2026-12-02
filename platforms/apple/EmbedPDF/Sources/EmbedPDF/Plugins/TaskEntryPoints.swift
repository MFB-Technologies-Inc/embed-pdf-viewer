// Entry points named after what a caller wants to do, over capabilities
// named after the engine part that does it. Each one holds only the
// capability it forwards to, which it hands back for everything else, and
// every member is a one-line forward with the capability member's own name,
// signature and errors. `TaskEntryPointTests` keeps the two sides in step.

/// Move through a document's pages: the current page, the page count, and
/// going to a page. Get one with `PDFViewer.pageNavigator(for:)`, which needs
/// what `PDFViewer.stage(for:)` needs and throws what it throws. For
/// everything else (camera, scrolling, layout, coordinates, gestures) use
/// ``stage``.
public struct PageNavigator: Sendable {
  /// The capability every member forwards to.
  public let stage: StageCapability

  /// The number of pages the stage lays out.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pageCount() async throws(PDFError) -> Int { try await stage.pageCount() }
  /// The current page's zero-based index: the page that fills most of the
  /// view, and the first of a spread.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentPageIndex() async throws(PDFError) -> Int { try await stage.currentPageIndex() }
  /// The current page, or `nil` before the document has pages.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func currentPage() async throws(PDFError) -> PageRef? { try await stage.currentPage() }
  /// Whether there's a page after the pages you're on.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canGoNext() async throws(PDFError) -> Bool { try await stage.canGoNext() }
  /// Whether there's a page before the pages you're on.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canGoPrevious() async throws(PDFError) -> Bool { try await stage.canGoPrevious() }
  /// An index below zero or past `UInt32.max` throws `invalid-input`.
  public func goToPageIndex(_ index: Int, options: StageGoToOptions? = nil) async throws(PDFError) { try await stage.goToPageIndex(index, options: options) }
  /// Goes to a page. The page lands where the stage's `arrivalAlign` setting
  /// says, or where `options` says for this call.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func goToPage(_ page: PageRef, options: StageGoToOptions? = nil) async throws(PDFError) { try await stage.goToPage(page, options: options) }
  /// Goes to the first page.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func goToFirstPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await stage.goToFirstPage(options: options) }
  /// Goes to the last page.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func goToLastPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await stage.goToLastPage(options: options) }
  /// Goes past the pages you're on to the next one: the next page, or the
  /// next spread while a spread fits across the view.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func nextPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await stage.nextPage(options: options) }
  /// Goes back past the pages you're on: the previous page, or the previous
  /// spread while a spread fits across the view.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func previousPage(options: StageGoToOptions? = nil) async throws(PDFError) { try await stage.previousPage(options: options) }
}

/// Zoom a document's view in and out and fit its pages to the viewport.
/// Get one with `PDFViewer.pageZoom(for:)`, which needs what
/// `PDFViewer.stage(for:)` needs and throws what it throws. For everything
/// else (zoom by a factor, around a point, the zoom tool's box, rotation)
/// use ``stage``.
public struct PageZoom: Sendable {
  /// The capability every member forwards to.
  public let stage: StageCapability

  /// The zoom as a number: 1 is 100%.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomLevel() async throws(PDFError) -> Double { try await stage.zoomLevel() }
  /// The zoom intent's mode: a fit mode, or `.custom` after a pinch or an
  /// exact level.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomMode() async throws(PDFError) -> StageZoomMode { try await stage.zoomMode() }
  /// Whether the zoom is below `maxZoom`, so `zoomIn()` moves.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canZoomIn() async throws(PDFError) -> Bool { try await stage.canZoomIn() }
  /// Whether the zoom is above `minZoom`, so `zoomOut()` moves.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canZoomOut() async throws(PDFError) -> Bool { try await stage.canZoomOut() }
  /// Zooms in to the next round level, around the `zoomAlign` point.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomIn() async throws(PDFError) { try await stage.zoomIn() }
  /// Zooms out to the next round level, around the `zoomAlign` point.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomOut() async throws(PDFError) { try await stage.zoomOut() }
  /// Zooms to a level or a zoom spec.
  ///
  /// - Parameters:
  ///   - target: A zoom level, or a zoom spec such as fit width.
  ///   - around: A viewport point that stays put. `nil` is the `zoomAlign`
  ///     point.
  /// - Throws: A ``PDFError`` when `around` is set, the target is a zoom
  ///   level, and the document has no page in paged flow, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func zoomTo(_ target: StageZoomTarget, around: Point? = nil) async throws(PDFError) { try await stage.zoomTo(target, around: around) }
  /// Switches to the fit-width mode, which keeps applying when the viewport
  /// resizes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fitWidth() async throws(PDFError) { try await stage.fitWidth() }
  /// Switches to the fit-page mode, which keeps the whole page in view when
  /// the viewport resizes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func fitPage() async throws(PDFError) { try await stage.fitPage() }
}

/// Pick the tool pointer input goes to: list the tools, read the active
/// one, and switch. Get one with `PDFViewer.toolSwitcher(for:)`, which needs
/// what `PDFViewer.interaction(for:)` needs and throws what it throws. For
/// everything else (registering tools and handlers, cursors, pointer
/// samples, settings) use ``interaction``.
public struct ToolSwitcher: Sendable {
  /// The capability every member forwards to.
  public let interaction: InteractionCapability

  /// Every registered tool.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func tools() async throws(PDFError) -> [InteractionTool] { try await interaction.tools() }
  /// The active tool's id.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activeToolID() async throws(PDFError) -> ToolID { try await interaction.activeToolID() }
  /// The tool the hub falls back to, `pointer` unless the settings name
  /// another.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func defaultToolID() async throws(PDFError) -> ToolID { try await interaction.defaultToolID() }
  /// Whether a tool with this id is registered.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func hasTool(_ id: ToolID) async throws(PDFError) -> Bool { try await interaction.hasTool(id) }
  /// Throws `not-found` for an id nobody registered.
  public func activateTool(_ id: ToolID) async throws(PDFError) { try await interaction.activateTool(id) }
  /// Makes the default tool active.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when no tool has the default id, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activateDefaultTool() async throws(PDFError) { try await interaction.activateDefaultTool() }
  /// Makes a tool active for a moment, remembering the active one for
  /// ``popTool()``: hold Space to pan, for example.
  ///
  /// - Throws: ``PDFError/Code/notFound`` for an id nobody registered, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pushTool(_ id: ToolID) async throws(PDFError) { try await interaction.pushTool(id) }
  /// Goes back to the tool that was active before the last
  /// `pushTool(_:)`. With nothing pushed, it does nothing.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when that tool was removed since,
  ///   or ``PDFError/Code/instanceClosed`` when the document is closed.
  public func popTool() async throws(PDFError) { try await interaction.popTool() }
}

extension PDFViewer {
  /// Page navigation for an open document, over its ``StageCapability``.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: An entry point bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.stage` isn't
  ///   set, ``PDFError/Code/notFound`` when the viewer has no such document,
  ///   ``PDFError/Code/notReady`` when it hasn't finished opening, or
  ///   ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func pageNavigator(for document: DocumentInfo) async throws(PDFError) -> PageNavigator {
    PageNavigator(stage: try await stage(for: document))
  }

  /// Zoom for an open document, over its ``StageCapability``.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: An entry point bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.stage` isn't
  ///   set, ``PDFError/Code/notFound`` when the viewer has no such document,
  ///   ``PDFError/Code/notReady`` when it hasn't finished opening, or
  ///   ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func pageZoom(for document: DocumentInfo) async throws(PDFError) -> PageZoom {
    PageZoom(stage: try await stage(for: document))
  }

  /// Tool switching for an open document, over its ``InteractionCapability``.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: An entry point bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.interaction` isn't
  ///   set, ``PDFError/Code/notFound`` when the viewer has no such document,
  ///   ``PDFError/Code/notReady`` when it hasn't finished opening, or
  ///   ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func toolSwitcher(for document: DocumentInfo) async throws(PDFError) -> ToolSwitcher {
    ToolSwitcher(interaction: try await interaction(for: document))
  }
}
