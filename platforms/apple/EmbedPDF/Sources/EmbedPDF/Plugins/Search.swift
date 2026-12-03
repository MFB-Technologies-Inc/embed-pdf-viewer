public import EmbedPDFBindings

/// The search plugin's settings as they stand: `reveal`, where a hit lands
/// when you move to it, and `highlight`, the colours hits are drawn in.
/// They're shared by every document the viewer opens.
public typealias SearchSettings = EmbedPDFBindings.SearchSettings
/// A change to ``SearchSettings`` for
/// ``SearchCapability/updateSettings(_:)``. A `nil` group or field keeps its
/// value.
public typealias SearchSettingsPatch = EmbedPDFBindings.SearchSettingsPatch
/// How hits are highlighted: `color` for every hit and `activeColor` for
/// the active one, as CSS colours (`#ffd500` and `#ff9632` by default), and
/// the `blendMode` they're drawn with (`.multiply` by default).
public typealias SearchHighlightSettings = EmbedPDFBindings.SearchHighlightSettings
/// A change to ``SearchHighlightSettings``. A `nil` field keeps its value.
public typealias SearchHighlightPatch = EmbedPDFBindings.SearchHighlightPatch
/// Where a hit lands when `nextHit`, `previousHit` or `goToHit` moves to
/// it: the viewport `anchor`, by default 35% from the top, and the scroll
/// `behavior`, by default `.smooth`. The zoom never changes.
public typealias SearchRevealSettings = EmbedPDFBindings.SearchRevealSettings
/// A change to ``SearchRevealSettings``. `clearAnchor` sets the anchor to
/// `nil`, whatever `anchor` says; otherwise a `nil` field keeps its value.
public typealias SearchRevealPatch = EmbedPDFBindings.SearchRevealPatch
/// A CSS `mix-blend-mode` keyword, for drawing the hit highlight over the
/// page.
public typealias SearchBlendMode = EmbedPDFBindings.SearchBlendMode

/// What to search for. `text` is literal, or a pattern when `regex` is
/// `true`. The flags (`matchCase`, `wholeWord`, `matchDiacritics`,
/// `ignoreWhitespace`) are sent only when you set them, so a `nil` flag
/// leaves the engine's default.
public typealias SearchQuery = EmbedPDFBindings.SearchQuery
/// One match.
///
/// `page` identifies the page, and `pageIndex` is its display index when the
/// match was found. `start` and `count` are a range of the page's PDFium
/// character indices, the space ``SelectionCapability`` uses, not offsets
/// into a Swift `String`. `segments` holds one entry per visual line, in page
/// space, and `bounds` is their union, `nil` when there are none. `snippet`
/// is the text around the match, `nil` when the search didn't ask for
/// snippets or the session may not copy text.
public typealias SearchHit = EmbedPDFBindings.SearchHit
/// One visual line of a match, in page space (top-left origin, y down):
/// `quad`, its corners named in the line's own frame; `rect`, the quad's
/// bounds; and `advance`, the reading direction along the baseline, `1` or
/// `-1`.
public typealias TextSegment = EmbedPDFBindings.TextSegment
/// The text around a match: `matched` between `before` and `after`, with
/// whitespace flattened to spaces.
public typealias SearchSnippet = EmbedPDFBindings.SearchSnippet
/// Where the session's scan is: `.idle`, `.searching` while it walks the
/// pages, `.complete`, `.cancelled` after `cancel()` stopped it (the hits
/// found so far stay), or `.error` after it failed (see `error()`).
public typealias SearchStatus = EmbedPDFBindings.SearchStatus
/// How far a scan got: `pagesSearched` of `pageCount` pages.
public typealias SearchProgress = EmbedPDFBindings.SearchProgress
/// What `search(_:from:)` returned with: its `status`, and the `hitCount`
/// at that point.
public typealias SearchResult = EmbedPDFBindings.SearchResult
/// How a search ended: `.complete`, `.superseded` when a newer search
/// replaced it, or `.cancelled`.
public typealias SearchResultStatus = EmbedPDFBindings.SearchResultStatus
/// How a hit you move to arrives, when a stage is installed. A field you
/// set overrides the `reveal` setting for this call; a `nil` field keeps the
/// setting.
public typealias SearchRevealOptions = EmbedPDFBindings.SearchRevealOptions
/// Where a revealed hit lands in the viewport, one ``SearchRevealAxis`` for
/// `x` and one for `y`. A `nil` axis scrolls only as far as it takes to bring
/// the hit into view, and not at all when it's already in view.
public typealias SearchRevealAnchor = EmbedPDFBindings.SearchRevealAnchor
/// One axis of a reveal. `.keep` leaves the viewport where it is on that
/// axis; `.start`, `.center` and `.end` place the hit there; and
/// `.fraction(value:)` places it that fraction of the viewport in, so `0.35`
/// is 35% from the start.
public typealias SearchRevealAxis = EmbedPDFBindings.SearchRevealAxis
/// `.smooth` scrolls to a revealed hit; `.instant` jumps to it.
public typealias SearchScrollBehavior = EmbedPDFBindings.SearchScrollBehavior
/// The search plugin's registration in `ViewerConfig`. `reveal`, when set,
/// is merged over the default arrival (35% from the top, `.smooth`) for
/// `nextHit`, `previousHit` and `goToHit`.
public typealias SearchConfig = EmbedPDFBindings.SearchConfig
/// What ``SearchCapability/events`` delivers: `.started`,
/// `.progressChanged`, `.completed`, `.cancelled` and `.failed` for a scan,
/// `.activeHitChanged` when the active hit moves, and `.cleared` when the
/// session is dropped.
public typealias SearchEvent = EmbedPDFBindings.SearchEvent
/// A scan started, for `query`.
public typealias SearchStartedEvent = EmbedPDFBindings.SearchStartedEvent
/// A scan's progress: `pagesSearched` of `pageCount` pages, and the
/// `hitCount` so far. `progress()` and `hitCount(on:)` return the same
/// values from then on.
public typealias SearchProgressChangedEvent = EmbedPDFBindings.SearchProgressChangedEvent
/// A scan finished, with `hitCount` hits.
public typealias SearchCompletedEvent = EmbedPDFBindings.SearchCompletedEvent
/// A scan stopped before it finished, for `reason`.
public typealias SearchCancelledEvent = EmbedPDFBindings.SearchCancelledEvent
/// Why a scan stopped: `.superseded` by a newer search, `.cancelled` by
/// `cancel()` or by cancelling the task (the hits found so far stay), or
/// `.cleared` by `clear()`.
public typealias SearchCancelReason = EmbedPDFBindings.SearchCancelReason
/// A scan failed. `error` is the plugin error, which `error()` returns from
/// then on.
public typealias SearchFailedEvent = EmbedPDFBindings.SearchFailedEvent
/// The active hit changed: its `index` and the `hit`, both `nil` when no
/// hit is active.
public typealias SearchActiveHitChangedEvent = EmbedPDFBindings.SearchActiveHitChangedEvent

/// A document's text search: one session (`search`, navigated with
/// `nextHit`, `previousHit` and `goToHit`) and a session-free `findAll`. Get
/// one with `PDFViewer.search(for:)`; the viewer needs
/// `ViewerConfig(search: SearchConfig())`. It keeps the viewer alive. After
/// its document closes, every call throws `instance-closed`.
public struct SearchCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> SearchSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: SearchSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: SearchHandle
  package let viewer: PDFViewer

  /// Whether a search would be served now: `doc.text.search`, and with
  /// `snippets: true` also `doc.text.copy`. Leaving `snippets` out is
  /// `false`, as in the engine (`SearchCapability::can_search` in
  /// `crates/plugins/search/src/controller.rs` needs `doc.text.copy` only
  /// for `Some(true)`).
  public func canSearch(snippets: Bool = false) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canSearch(snippets: snippets) }
  }

  /// `nil` is `false`.
  @available(*, deprecated, message: "Pass a Bool: canSearch() or canSearch(snippets: true). nil is false.")
  public func canSearch(snippets: Bool?) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canSearch(snippets: snippets) }
  }

  /// Start a new search, superseding a running one. Returns when the scan
  /// completes, is superseded or is cancelled (cancelling the task cancels
  /// the scan and keeps the hits found so far). An empty `query.text` clears
  /// the session. `from` is where the scan starts; `nil` is the stage's
  /// current page when a stage is installed. Resolving that stage can throw.
  public func search(_ query: SearchQuery, from page: PageRef? = nil) async throws(PDFError)
    -> SearchResult
  {
    try await measured("search") { () async throws(PDFError) in
      try await bridgedCancellable { token in
        try await handle.search(query: query, from: page, cancel: token)
      }
    }
  }

  /// Re-run the current query from scratch. If a scan restarts, the same query,
  /// permission and stage resolution errors can occur as in ``search(_:from:)``.
  public func refresh() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.refresh(cancel: token) }
  }

  /// Stop the scan and keep the hits found so far.
  public func cancel() async throws(PDFError) {
    try await bridged { try await handle.cancel() }
  }

  /// Stop the scan and drop the session.
  public func clear() async throws(PDFError) {
    try await bridged { try await handle.clear() }
  }

  /// Makes the next hit active, wrapping around, and reveals it when a
  /// stage is installed.
  ///
  /// - Parameter reveal: How the hit arrives for this call. `nil` uses the
  ///   `reveal` setting.
  /// - Returns: The hit, or `nil` when there are no hits.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed, or an
  ///   error resolving the stage for the reveal. The new hit is already active then.
  public func nextHit(reveal: SearchRevealOptions? = nil) async throws(PDFError) -> SearchHit? {
    try await bridged { try await handle.nextHit(reveal: reveal) }
  }

  /// Makes the previous hit active, wrapping around, and reveals it when a
  /// stage is installed.
  ///
  /// - Parameter reveal: How the hit arrives for this call. `nil` uses the
  ///   `reveal` setting.
  /// - Returns: The hit, or `nil` when there are no hits.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed, or an
  ///   error resolving the stage for the reveal. The new hit is already active then.
  public func previousHit(reveal: SearchRevealOptions? = nil) async throws(PDFError) -> SearchHit? {
    try await bridged { try await handle.previousHit(reveal: reveal) }
  }

  /// Wraps modulo the hit count. An index below zero or past `UInt32.max`
  /// throws `invalid-input`. The hit becomes active before the reveal. If resolving
  /// the stage throws, that hit stays active.
  public func goToHit(_ index: Int, reveal: SearchRevealOptions? = nil) async throws(PDFError)
    -> SearchHit?
  {
    let index: UInt32 = try index.toWire("hit index")
    return try await bridged { try await handle.goToHit(index: index, reveal: reveal) }
  }

  /// Makes a hit active by index, taking the index as a `UInt32`, from
  /// before `goToHit(_:reveal:)` took an `Int`. The index wraps modulo the hit
  /// count.
  ///
  /// - Parameters:
  ///   - index: The hit's position in the session's hits.
  ///   - reveal: How the hit arrives for this call. `nil` uses the `reveal`
  ///     setting.
  /// - Returns: The hit, or `nil` when there are no hits.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed, or an
  ///   error resolving the stage for the reveal. The new hit is already active then.
  @available(*, deprecated, message: "Pass an Int: goToHit(_:reveal:) takes an Int index.")
  @_disfavoredOverload
  public func goToHit(_ index: UInt32, reveal: SearchRevealOptions? = nil) async throws(PDFError)
    -> SearchHit?
  {
    try await bridged { try await handle.goToHit(index: index, reveal: reveal) }
  }

  /// Brings the active hit back into view without changing it. It does
  /// nothing when no hit is active or no stage is installed.
  ///
  /// - Parameter reveal: How the hit arrives for this call. `nil` uses the
  ///   `reveal` setting.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed, or an
  ///   error resolving the stage for the reveal.
  public func revealActiveHit(reveal: SearchRevealOptions? = nil) async throws(PDFError) {
    try await bridged { try await handle.revealActiveHit(reveal: reveal) }
  }

  /// The session's query, or `nil` when there's no session.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func query() async throws(PDFError) -> SearchQuery? {
    try await bridged { try await handle.query() }
  }

  /// Where the session's scan is: idle, searching, complete, cancelled or
  /// failed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func status() async throws(PDFError) -> SearchStatus {
    try await bridged { try await handle.status() }
  }

  /// Hits found so far, or those on one page.
  public func hits(on page: PageRef? = nil) async throws(PDFError) -> [SearchHit] {
    try await measured("hits") { () async throws(PDFError) in
      try await bridged { try await handle.hits(page: page) }
    }
  }

  /// How many hits the session has found so far.
  ///
  /// - Parameter page: Count only this page's hits. `nil` counts them all.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func hitCount(on page: PageRef? = nil) async throws(PDFError) -> Int {
    try await bridged { try await handle.hitCount(page: page) }.toInt("hit count")
  }

  /// The hit count as a `UInt32`, from before `hitCount(on:)` returned an
  /// `Int`.
  ///
  /// - Parameter page: Count only this page's hits. `nil` counts them all.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "hitCount(on:) returns an Int.")
  @_disfavoredOverload
  public func hitCount(on page: PageRef? = nil) async throws(PDFError) -> UInt32 {
    try await bridged { try await handle.hitCount(page: page) }
  }

  /// The pages with at least one hit, in the page list's current order,
  /// which moving a page changes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func pagesWithHits() async throws(PDFError) -> [PageRef] {
    try await bridged { try await handle.pagesWithHits() }
  }

  /// `nil` when no hit is active.
  public func activeHitIndex() async throws(PDFError) -> Int? {
    try await bridged { try await handle.activeHitIndex() }?.toInt("active hit index")
  }

  /// The active hit's index as a `UInt32`, from before `activeHitIndex()`
  /// returned an `Int`. `nil` when no hit is active.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  @available(*, deprecated, message: "activeHitIndex() returns an Int?.")
  @_disfavoredOverload
  public func activeHitIndex() async throws(PDFError) -> UInt32? {
    try await bridged { try await handle.activeHitIndex() }
  }

  /// The active hit, or `nil` when no hit is active.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activeHit() async throws(PDFError) -> SearchHit? {
    try await bridged { try await handle.activeHit() }
  }

  /// How many pages the scan has searched, of how many.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func progress() async throws(PDFError) -> SearchProgress {
    try await bridged { try await handle.progress() }
  }

  /// The failure that ended the last search, if it failed.
  public func error() async throws(PDFError) -> PluginErrorInfo? {
    try await bridged { try await handle.error() }
  }

  /// Every hit, in page order, touching no session state. With
  /// ``ContentInclusion/whenPermitted`` the hits carry snippets when the session
  /// may copy text (`doc.text.copy`), and none when it may not or the
  /// engine still denies them; ``ContentInclusion/always`` throws
  /// `permission-denied` without `doc.text.copy`. Cancelling the task
  /// throws `operation-cancelled`.
  public func findAll(_ query: SearchQuery, snippets: ContentInclusion = .whenPermitted) async throws(PDFError)
    -> [SearchHit]
  {
    try await findAll(query, engineSnippets: snippets.engineValue)
  }

  /// `nil` is ``ContentInclusion/whenPermitted``, `true` ``ContentInclusion/always`` and
  /// `false` ``ContentInclusion/never``.
  @available(*, deprecated, message: "Pass a ContentInclusion: findAll(_:) for nil, snippets: .always for true, .never for false.")
  public func findAll(_ query: SearchQuery, snippets: Bool?) async throws(PDFError) -> [SearchHit] {
    try await findAll(query, engineSnippets: snippets)
  }

  private func findAll(_ query: SearchQuery, engineSnippets: Bool?) async throws(PDFError) -> [SearchHit] {
    try await bridgedCancellable { token in
      try await handle.findAll(query: query, snippets: engineSnippets, cancel: token)
    }
  }

  /// Session events. Finishes when the document closes (at once if it
  /// already has) or the viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<SearchEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: SearchEventListener where Event == SearchEvent {
  func onEvent(event: SearchEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The search capability for an open document. The viewer needs
  /// `ViewerConfig(search: SearchConfig())`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the search plugin, ``PDFError/Code/notFound`` for a document
  ///   the viewer doesn't hold, ``PDFError/Code/notReady`` when it hasn't
  ///   finished opening, or ``PDFError/Code/instanceClosed`` after the viewer
  ///   shuts down.
  public func search(for document: DocumentInfo) async throws(PDFError) -> SearchCapability {
    let handle = try await bridged { try await host.search(documentId: document.id) }
    return SearchCapability(handle: handle, viewer: self)
  }

  /// The search capability for an open document, under the label it had
  /// before `search(for:)`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the search plugin, ``PDFError/Code/notFound`` for a document
  ///   the viewer doesn't hold, ``PDFError/Code/notReady`` when it hasn't
  ///   finished opening, or ``PDFError/Code/instanceClosed`` after the viewer
  ///   shuts down.
  @available(*, deprecated, renamed: "search(for:)")
  public func search(in document: DocumentInfo) async throws(PDFError) -> SearchCapability {
    try await search(for: document)
  }
}
