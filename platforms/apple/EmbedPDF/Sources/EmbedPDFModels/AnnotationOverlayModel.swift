import EmbedPDF
import Observation

/// An observable model of what a native overlay draws over each page's
/// bitmap while annotations are being made: a stroke being drawn, a markup
/// or placement preview.
///
/// ``items(on:)`` holds the draft and ghost items of each page
/// ``load(_:view:)`` read, until ``unload(_:)``. While ``start()`` runs,
/// every change the annotation plugin signals reads each loaded page again.
///
/// A drawing that becomes an annotation leaves the page's items at once, but
/// the page's image shows the annotation only once a newer render of the
/// page lands. So the model holds the drawing: when a commit empties a page,
/// ``items(on:)`` keeps returning the page's last items until the revision
/// the page's image shows moves from the one it showed when the commit
/// arrived. A cancelled drawing commits nothing and goes at once.
/// ``unload(_:)`` drops a held drawing.
///
/// A hold also ends 2 seconds after it began, whatever the revision. A
/// commit that adds no annotation leaves the revision where it is: a write
/// the store refuses, or a cancel the plugin reports as a commit because
/// another record landed on the page during the drawing. Without the cap
/// such a drawing would stay until the page unloads. The cost: a committed
/// stroke blinks out if its page's render takes longer than 2 seconds to
/// land.
///
/// A failed or cancelled read leaves the page as it was.
@MainActor
@Observable
public final class AnnotationOverlayModel {
  /// A committed drawing, and the render revision its page had when the
  /// commit arrived.
  private struct Hold {
    var items: [AnnotationOverlayItem]
    var revision: UInt64
  }

  /// How long a hold lasts at most when the page's revision never moves.
  static let holdCap: Duration = .seconds(2)

  private var itemsByPage: [PageRef: [AnnotationOverlayItem]] = [:]
  private var holds: [PageRef: Hold] = [:]
  @ObservationIgnored
  private let drafts: AnnotationDraftsCapability
  @ObservationIgnored
  private let revision: @MainActor (PageRef) -> UInt64
  /// The task ending each page's hold at ``holdCap``.
  @ObservationIgnored
  private var holdCaps: [PageRef: Task<Void, Never>] = [:]
  /// The view each loaded page was last loaded for.
  @ObservationIgnored
  private var views: [PageRef: AnnotationViewEnv] = [:]
  /// Loaded pages a commit arrived for that no read has emptied yet, with
  /// the revision each had then. A read reads the engine's state when it
  /// runs, so the read that empties the page may land before or after its
  /// commit arrives.
  @ObservationIgnored
  private var commits: [PageRef: UInt64] = [:]
  /// Each loaded page's items before a read emptied it with no commit
  /// arrived, until the next read that finds items. A commit that arrives
  /// after that read holds them.
  @ObservationIgnored
  private var emptied: [PageRef: [AnnotationOverlayItem]] = [:]
  /// Set by each change, cleared when a pass over the loaded pages starts.
  @ObservationIgnored
  private var changed = false
  /// The pass reading the loaded pages again, while one runs.
  @ObservationIgnored
  private var refreshing: Task<Void, Never>?
  /// The number of each loaded page's latest applied read, or the last
  /// number given out when the page was loaded. A read applies only when
  /// its number is higher, so an older read never overwrites a newer one,
  /// and a read started before an unload never brings the page back.
  @ObservationIgnored
  private var pageReads: [PageRef: UInt64] = [:]
  /// Numbers every page read; never reset, so a page loaded again after an
  /// unload never takes the number of a read still in flight.
  @ObservationIgnored
  private var reads: UInt64 = 0
  /// Waits out a hold's cap. Tests replace it to end a hold when they choose.
  @_spi(Testing)
  @ObservationIgnored
  public var holdSleep: @MainActor (Duration) async throws -> Void = { try await Task.sleep(for: $0) }

  /// Creates a model over a document's drafts.
  ///
  /// Nothing is read until a page is loaded with ``load(_:view:)``.
  ///
  /// - Parameters:
  ///   - drafts: The capability to read, from
  ///     `AnnotationCapability.drafts`.
  ///   - revision: The render revision the page's image shows, which moves
  ///     only when a newer render of the page lands on screen:
  ///     `StageReaderModel.presentedRevision(for:)`. A revision that moves
  ///     when the page is invalidated, such as
  ///     `StageReaderModel.renderRevision(for:)`, ends the hold while the
  ///     image still shows the old render, so the drawing blinks out for a
  ///     frame or more. Read it from observed state, so a view reading
  ///     ``items(on:)`` updates when it moves.
  public init(drafts: AnnotationDraftsCapability, revision: @escaping @MainActor (PageRef) -> UInt64) {
    self.drafts = drafts
    self.revision = revision
  }

  /// What to draw over `page`, in drawing order: a held drawing first while
  /// the page's render revision is the one its commit arrived at and the
  /// hold is younger than its 2-second cap, then the page's current items.
  /// Empty until ``load(_:view:)`` has read the page.
  public func items(on page: PageRef) -> [AnnotationOverlayItem] {
    let current = itemsByPage[page] ?? []
    guard let hold = validHold(on: page) else { return current }
    return hold.items + current
  }

  /// Reads `page`'s items laid out for `view`, and keeps the page among
  /// those each change reads again. Loading a loaded page again reads it
  /// for the new `view`.
  public func load(_ page: PageRef, view: AnnotationViewEnv) async {
    if views[page] == nil {
      pageReads[page] = reads
    }
    views[page] = view
    await read(page, view: view)
  }

  /// Drops `page`'s items, and any drawing held on it.
  public func unload(_ page: PageRef) {
    views[page] = nil
    pageReads[page] = nil
    commits[page] = nil
    emptied[page] = nil
    itemsByPage[page] = nil
    dropHold(on: page)
  }

  /// Follows `AnnotationDraftsCapability.overlayChanges` until the
  /// document closes or the task is cancelled, reading every loaded page
  /// again after each change. Changes that arrive during a pass over the
  /// pages are read together by the next pass.
  public func start() async {
    for await committed in drafts.overlayChanges {
      for page in committed where views[page] != nil {
        commitArrived(on: page)
      }
      changed = true
      if refreshing == nil {
        refreshing = Task { await self.refresh() }
      }
    }
    refreshing?.cancel()
    await refreshing?.value
  }

  /// Whether `page` shows a held drawing now.
  @_spi(Testing)
  public func isHolding(_ page: PageRef) -> Bool { validHold(on: page) != nil }

  private func validHold(on page: PageRef) -> Hold? {
    guard let hold = holds[page], hold.revision == revision(page) else { return nil }
    return hold
  }

  /// Holds `items` on `page` at `revision`, after any drawing still held
  /// there, for at most ``holdCap`` from now.
  private func hold(_ items: [AnnotationOverlayItem], on page: PageRef, at revision: UInt64) {
    holds[page] = Hold(items: (validHold(on: page)?.items ?? []) + items, revision: revision)
    holdCaps[page]?.cancel()
    let sleep = holdSleep
    holdCaps[page] = Task { [weak self] in
      do { try await sleep(Self.holdCap) } catch { return }
      guard !Task.isCancelled else { return }
      self?.dropHold(on: page)
    }
  }

  private func dropHold(on page: PageRef) {
    holdCaps.removeValue(forKey: page)?.cancel()
    holds[page] = nil
  }

  /// Taken when the commit arrives, before the read that follows it: the
  /// commit's re-render can't have moved the revision yet.
  private func commitArrived(on page: PageRef) {
    let now = revision(page)
    if let items = emptied.removeValue(forKey: page), itemsByPage[page]?.isEmpty ?? true {
      hold(items, on: page, at: now)
    } else if commits[page] == nil {
      commits[page] = now
    }
  }

  private func refresh() async {
    while changed, !Task.isCancelled {
      changed = false
      // Performance: a pass reads the loaded pages one after another, and
      // every change reads every loaded page, whichever page moved. It bites
      // during a fast drag with many pages loaded, when the overlay trails
      // the finger. Reading the pages concurrently, or only the pages whose
      // items moved once the plugin names them, cuts a pass to one read.
      for page in Array(views.keys) {
        // A page unloaded during an earlier read is read no more.
        guard let view = views[page] else { continue }
        await read(page, view: view)
      }
    }
    refreshing = nil
  }

  /// Reads `page` and applies the read unless a newer one applied first or
  /// the page was unloaded. A read that a newer one overtakes still applies,
  /// so ``load(_:view:)`` returns with the page read.
  private func read(_ page: PageRef, view: AnnotationViewEnv) async {
    reads &+= 1
    let read = reads
    let items: [AnnotationOverlayItem]
    do {
      items = try await drafts.overlayItems(on: page, view: view)
    } catch {
      // A failed read keeps what the page showed; a cancelled one belongs to
      // a view that went away.
      return
    }
    guard let last = pageReads[page], read > last, !Task.isCancelled else { return }
    pageReads[page] = read
    let previous = itemsByPage[page] ?? []
    if let at = commits[page], at != revision(page) {
      // The page rendered again since the commit: nothing is left to hold.
      commits[page] = nil
    }
    if !items.isEmpty {
      emptied[page] = nil
    } else if !previous.isEmpty {
      if let at = commits.removeValue(forKey: page) {
        hold(previous, on: page, at: at)
      } else {
        emptied[page] = previous
      }
    }
    if holds[page] != nil, validHold(on: page) == nil {
      dropHold(on: page)
    }
    itemsByPage[page] = items
  }
}
