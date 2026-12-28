import EmbedPDF
import Foundation
import Observation

/// An observable model of a document's search session, which a view reads.
///
/// ``status``, ``activeHitIndex``, ``hitCount``, ``progress`` and ``hits``
/// are snapshots of the kernel, read again after each state revision and
/// search event while ``task()`` runs, and after each action. A snapshot is
/// one revision behind the kernel until its refresh lands: read right after a
/// change, it still holds the value from before. The `SearchCapability` reads
/// answer with the kernel's current value. A refresh that started earlier
/// never overwrites one that started later. A failed read, as when the
/// document closes, empties the model and sets ``error``; ``task()`` ends with
/// one more refresh, so a closed document leaves the model empty.
///
/// ``error`` is the latest failure of an action or a read. A successful
/// background refresh does not clear it; a successful ``searchSubmitted()``
/// or ``clearButtonTapped()`` does, so a caller that polls it can miss a
/// failure one of those cleared. After a refused ``searchSubmitted()``,
/// ``status`` stays `SearchStatus.error` through background refreshes until
/// the next submitted search or ``clearButtonTapped()``.
///
/// The search plugin reruns its query by itself after every confirmed edit.
/// Each search event rereads ``hits``, so a rerun that finds as many hits in
/// other places still reaches the model.
@MainActor
@Observable
public final class SearchModel {
  /// The text a search field edits. Nothing searches until
  /// ``searchSubmitted()``, which searches for it as typed, with the query's
  /// default options.
  public var text = ""
  /// The hits of the current session. While a scan runs it holds the hits
  /// found so far. Empty after a refresh fails.
  public private(set) var hits: [SearchHit] = []
  /// The active hit's position in `hits`, `nil` when no hit is active.
  public private(set) var activeHitIndex: Int?
  /// Where the session's scan is: `.idle`, `.searching`, `.complete`,
  /// `.cancelled` or `.error`. After a refused ``searchSubmitted()`` it stays
  /// `.error` until the next submitted search or ``clearButtonTapped()``.
  public private(set) var status: SearchStatus = .idle
  /// Hits found so far in the whole document.
  public private(set) var hitCount = 0
  /// How far the scan got: `pagesSearched` of `pageCount` pages. Both are
  /// zero before the first scan and after a refresh fails.
  public private(set) var progress = SearchProgress(pagesSearched: 0, pageCount: 0)
  /// The latest failure of an action or a read. A successful
  /// ``searchSubmitted()`` or ``clearButtonTapped()`` clears it; a successful
  /// refresh doesn't.
  public private(set) var error: PDFError?
  /// How the search plugin wants hits drawn, read from its settings with the
  /// rest of the snapshot. It holds the plugin's defaults until the first
  /// refresh lands.
  public private(set) var highlight = SearchModel.defaultHighlight
  private var pageHitCounts: [PageRef: Int] = [:]
  @ObservationIgnored private var query: SearchQuery?
  /// Counts the times the hit list went out of date, as when a search is
  /// submitted.
  @ObservationIgnored private var hitsInvalidation: UInt64 = 0
  /// The ``hitsInvalidation`` the applied hit list was read after. Only an
  /// applied list moves it, so a refresh that supersedes the submitted one
  /// still rereads the list, and one that read the list before a newer
  /// invalidation leaves that one due.
  @ObservationIgnored private var hitsReadAfter: UInt64 = 0
  /// Set by a refused ``searchSubmitted()``, so a background refresh keeps
  /// `status` at `.error` until the next submitted search or clear.
  @ObservationIgnored private var submissionRefused = false
  @ObservationIgnored let search: SearchCapability
  @ObservationIgnored let snapshots = SnapshotRefresh()
  @ObservationIgnored private var observation: UInt64 = 0
  /// Runs after a hit step's capability call returns and before the model
  /// handles it. Tests throw here to stand in for a reveal that fails after
  /// the engine made the hit active.
  @_spi(Testing) @ObservationIgnored public var hitStepReturned: (@MainActor () throws(PDFError) -> Void)?
  /// Runs in each refresh once it has read all but the hit list, before it
  /// decides whether to reread the list. Tests hold a refresh here so an
  /// older one can land first.
  @_spi(Testing) @ObservationIgnored public var hitListCheckReached: (@MainActor () async -> Void)?
  /// Runs after each refresh's reads and before they are applied or dropped.
  /// Tests hold a refresh here so a newer one can start.
  @_spi(Testing) public var refreshReadFinished: (@MainActor () async -> Void)? {
    get { snapshots.readFinished }
    set { snapshots.readFinished = newValue }
  }

  /// The plugin's `SEARCH_DEFAULTS.highlight`, until the first refresh reads the setting.
  package static let defaultHighlight = SearchHighlightSettings(
    color: "#ffd500", activeColor: "#ff9632", blendMode: .multiply)

  /// Creates a model over a document's search capability.
  ///
  /// Nothing is read until ``task()`` or ``refresh()`` runs.
  ///
  /// - Parameter search: The capability to read and drive, from
  ///   `PDFViewer.search(for:)`. The model follows the state revisions of the
  ///   viewer it came from.
  public init(search: SearchCapability) {
    self.search = search
  }

  /// Hits found so far on one page, counted from ``hits``.
  public func hitCount(on page: PageRef) -> Int { pageHitCounts[page] ?? 0 }

  /// The hit at ``activeHitIndex`` in ``hits``, `nil` when no hit is active.
  ///
  /// The index and the list come from separate reads. A refresh already
  /// reading when a new search starts can apply the old search's index with
  /// the new search's list. For that one refresh the index either points
  /// past the list, which reads `nil`, or lands inside it, and this is then
  /// a hit of the new search that may not be its active one. The next
  /// refresh corrects it.
  public var activeHit: SearchHit? {
    guard let activeHitIndex, hits.indices.contains(activeHitIndex) else { return nil }
    return hits[activeHitIndex]
  }

  /// The active hit's place among the hits, counted from 1, as `"3 of 12"`;
  /// `nil` when no hit is active, which includes a session with no hits.
  ///
  /// While ``status`` is `SearchStatus.searching`, ``hitCount`` is the hits
  /// found so far and still grows, so the text ends in a plus sign:
  /// `"3 of 12+"`. After a cancelled or failed scan it is the count of the
  /// hits that scan kept, which is every hit the session navigates.
  ///
  /// The text is English, looked up in the app's main bundle under the keys
  /// `"%lld of %lld"` and `"%lld of %lld+"`. An app that words it another
  /// way builds its own from ``activeHitIndex``, ``hitCount`` and ``status``.
  public var summary: String? {
    Self.summary(activeHitIndex: activeHitIndex, hitCount: hitCount, status: status)
  }

  static func summary(activeHitIndex: Int?, hitCount: Int, status: SearchStatus) -> String? {
    guard let activeHitIndex, activeHitIndex < hitCount else { return nil }
    // Performance: each read looks the key up in the main bundle's strings
    // table and formats two numbers for the locale, and a view reads this on
    // every body evaluation, each keystroke in a search field included. That
    // is small for one label; a stored string rebuilt only when
    // `activeHitIndex`, `hitCount` or `status` changes removes it.
    return status == .searching
      ? String(localized: "\(activeHitIndex + 1) of \(hitCount)+")
      : String(localized: "\(activeHitIndex + 1) of \(hitCount)")
  }

  /// Whether a clear button has anything to clear: text in the field, hits,
  /// or a session that is not idle. A running scan with no hits yet and a
  /// refused search's `SearchStatus.error` both count, with an empty field
  /// too. `SearchBar` enables its clear button on it, and a bar an app
  /// builds itself can too.
  public var canClear: Bool { !text.isEmpty || hitCount > 0 || status != .idle }

  /// Keeps the model current until the document closes, the viewer is
  /// destroyed or the calling task is cancelled.
  ///
  /// Run it from a view's `.task` modifier, so SwiftUI cancels it when the view
  /// goes away. It refreshes at once, after every state revision and search
  /// event, and once more as it returns. An event that starts, ends or clears
  /// a scan rereads ``hits`` even when the count is unchanged.
  public func task() async {
    observation &+= 1
    let session = observation
    defer { if observation == session { snapshots.endObservation() } }
    await observeCapability(
      viewer: search.viewer, events: search.events,
      initial: { if self.observation == session { await self.refresh() } },
      refresh: { if self.observation == session { await self.refresh() } },
      receive: { event in
        guard self.observation == session else { return }
        // A run started, finished or was cleared, the plugin's own rerun after
        // an edit included: the hit list may have moved even when its count
        // didn't.
        if event.changesHits { self.hitsInvalidation &+= 1 }
        await self.refresh()
      })
    if observation == session { await refresh() }
  }

  /// Reads the session from the capability now and applies the values that
  /// changed.
  ///
  /// ``hits`` is read again only when the query, the count or the status
  /// moved, a search was submitted, or a search event changed them, since
  /// most revisions are a scroll or a zoom. The result is dropped when a later refresh started meanwhile or
  /// when the calling task is cancelled. A failed read empties the model and
  /// stores the failure in ``error``; this method doesn't throw.
  public func refresh() async { await refresh(outlivesObservation: false) }

  /// Refreshes, keeping the result through the end of an observation when
  /// `outlivesObservation` is set: a hit step's refresh carries the active
  /// hit the step made, which no later observation refresh rereads.
  private func refresh(outlivesObservation: Bool) async {
    await snapshots.run(outlivesObservation: outlivesObservation, load: {
      let status = try await self.search.status()
      // Performance: the active index here and the hit list below are two of
      // this refresh's bridge round trips, and a search that starts between
      // them pairs the old index with the new list (see `activeHit`). One
      // capability read that returns the index and the hits from the same
      // kernel state saves a round trip on each refresh that rereads the
      // hits, and closes that window.
      let activeHitIndex = try await self.search.activeHitIndex()
      let hitCount: Int = try await self.search.hitCount()
      let progress = try await self.search.progress()
      let query = try await self.search.query()
      // Performance: one more engine read on every refresh, a scroll or a
      // zoom included, for a setting that rarely changes. Reading it only
      // after a settings event, if the plugin emitted one, would remove it.
      let highlight = try await self.search.settings().highlight
      await self.hitListCheckReached?()
      // Between searches the hit list changes only with the query, the count
      // or the status, and a revision is often a scroll or a zoom: keep the
      // list then. A submitted search always rereads it, since a rerun after
      // an edit can find as many hits in other places.
      let invalidation = self.hitsInvalidation
      let unchanged = invalidation == self.hitsReadAfter && query == self.query && hitCount == self.hits.count
        && status == self.status
      // The second of the two reads noted at `activeHitIndex` above.
      let hits: [SearchHit]? = unchanged ? nil : try await self.search.hits()
      return (status, activeHitIndex, hitCount, progress, query, hits, highlight, invalidation)
    }, apply: { snapshot in
      // Write only what changed, so the views reading these fields stay
      // valid through a scroll or a zoom.
      let status = self.submissionRefused ? .error : snapshot.0
      if self.status != status { self.status = status }
      if self.activeHitIndex != snapshot.1 { self.activeHitIndex = snapshot.1 }
      if self.hitCount != snapshot.2 { self.hitCount = snapshot.2 }
      if self.progress != snapshot.3 { self.progress = snapshot.3 }
      self.query = snapshot.4
      if self.highlight != snapshot.6 { self.highlight = snapshot.6 }
      if let hits = snapshot.5 {
        self.hitsReadAfter = snapshot.7
        if self.hits != hits {
          self.hits = hits
          self.pageHitCounts = hits.reduce(into: [:]) { counts, hit in counts[hit.page, default: 0] += 1 }
        }
      }
    }, failure: {
      self.emptySession()
      self.highlight = Self.defaultHighlight
      self.error = controlError($0)
    })
  }

  /// Sets the fields that hold the session to a model's with no search.
  private func emptySession() {
    status = .idle
    activeHitIndex = nil
    hitCount = 0
    progress = SearchProgress(pagesSearched: 0, pageCount: 0)
    query = nil
    hits = []
    pageHitCounts = [:]
  }

  /// Starts a search for ``text``, superseding a running one. An empty
  /// ``text`` clears the session.
  ///
  /// It waits until the scan completes, is superseded or is cancelled, then
  /// refreshes. Keep ``task()`` running to see ``hits`` and ``progress``
  /// grow while it scans. Cancelling the calling task cancels the scan and
  /// keeps the hits found so far. A refused search lands in ``error`` and
  /// sets ``status`` to `.error`.
  public func searchSubmitted() async {
    do {
      _ = try await search.search(SearchQuery(text: text))
      error = nil
      submissionRefused = false
    } catch {
      snapshots.invalidate()
      self.error = error
      submissionRefused = true
      status = .error
      return
    }
    hitsInvalidation &+= 1
    await refresh()
  }

  /// Makes the next hit active, wrapping around after the last, and reveals
  /// it when the document has a stage. With no hits, no hit becomes active.
  /// A failure lands in ``error``. The engine makes the hit active before it
  /// reveals it, so after a failed reveal ``activeHitIndex`` still follows.
  public func nextButtonTapped() async {
    await step { () async throws(PDFError) in try await self.search.nextHit() }
  }

  /// Makes the previous hit active, wrapping around before the first, and
  /// reveals it when the document has a stage. With no hits, no hit becomes
  /// active. A failure lands in ``error``. The engine makes the hit active
  /// before it reveals it, so after a failed reveal ``activeHitIndex`` still
  /// follows.
  public func previousButtonTapped() async {
    await step { () async throws(PDFError) in try await self.search.previousHit() }
  }

  /// Makes the hit at `index` active and reveals it when the document has a
  /// stage, then refreshes, so ``activeHitIndex`` and the highlight follow.
  ///
  /// An index up to `UInt32.max` that is past the last hit wraps modulo the
  /// hit count, as the capability's `goToHit(_:reveal:)` does, so
  /// `hits.count` is the first hit. A negative index, or one past
  /// `UInt32.max`, is refused and lands in ``error``, leaving the active hit
  /// as it was. With no hits, no hit becomes active. Any other
  /// failure lands in ``error``. The engine makes the hit active before it
  /// reveals it, so after a failed reveal ``activeHitIndex`` still follows.
  ///
  /// Without ``task()`` running, an edit can move the hits while their
  /// count stays the same, and ``hits`` keeps the old order. When the hit
  /// the engine made active is not the one at ``activeHitIndex`` in
  /// ``hits``, or when the call fails, the model rereads the list.
  ///
  /// - Parameter index: A position in ``hits``.
  public func goToHit(_ index: Int) async {
    await step { () async throws(PDFError) in try await self.search.goToHit(index) }
  }

  /// Runs a step that makes a hit active, then refreshes. The refresh runs
  /// after a failure too, which keeps its error in ``error``: the engine
  /// makes the hit active before it reveals it, so a failed reveal has
  /// still moved the active hit. When the hit the step returned is not the
  /// active one in ``hits``, the list is out of date, as after an edit no
  /// task saw, and a second refresh rereads it. After a failure there is
  /// no hit to check, so that one refresh rereads the list. These refreshes
  /// land when a ``task()`` ends meanwhile, unless a later refresh already
  /// landed, as a later step's does. A failure lands in ``error`` before
  /// its refresh, so a clear, search or failure that comes after it,
  /// its own refresh's included, wins. The capability call can't be
  /// cancelled, so the engine may have moved the hit even when the calling
  /// task is cancelled: these refreshes land then too.
  private func step(_ call: () async throws(PDFError) -> SearchHit?) async {
    let hit: SearchHit?
    do {
      hit = try await call()
      try hitStepReturned?()
    } catch {
      hitsInvalidation &+= 1
      self.error = error
      await stepRefresh()
      return
    }
    await stepRefresh()
    if let hit, activeHit != hit {
      hitsInvalidation &+= 1
      await stepRefresh()
    }
  }

  /// A hit step's refresh, run in a task of its own so that cancelling the
  /// step's caller doesn't drop it. A later refresh or a clear still
  /// supersedes it.
  private func stepRefresh() async {
    await Task { await self.refresh(outlivesObservation: true) }.value
  }

  /// Scrolls the document's stage to the active hit, placed as the search
  /// settings say: the reveal a next or previous step already makes. The
  /// first hit of a new search becomes active without one, so a view calls
  /// this to bring it into view. Repeating it is safe, and it leaves the
  /// active hit as it is. A failure lands in ``error``.
  public func revealActiveHit() async {
    do {
      try await search.revealActiveHit()
    } catch {
      self.error = error
    }
  }

  /// Stops the scan and drops the session, empties the model, then
  /// refreshes. It leaves ``text`` as it is. A failure lands in ``error``
  /// and leaves the hits as they are.
  public func clearButtonTapped() async {
    do {
      try await search.clear()
      error = nil
      submissionRefused = false
    } catch {
      self.error = error
      return
    }
    // Empty the model here, since the refresh below is dropped when the
    // observation ends meanwhile. Invalidate first, so a read begun before
    // the clear can't put the old hits back.
    snapshots.invalidate()
    emptySession()
    await refresh()
  }
}

extension SearchEvent {
  /// Whether the hit list can differ after this event: a run started, ended
  /// or was cleared. Progress and active-hit moves leave the list alone.
  fileprivate var changesHits: Bool {
    switch self {
    case .started, .completed, .cancelled, .failed, .cleared: true
    case .progressChanged, .activeHitChanged: false
    }
  }
}
