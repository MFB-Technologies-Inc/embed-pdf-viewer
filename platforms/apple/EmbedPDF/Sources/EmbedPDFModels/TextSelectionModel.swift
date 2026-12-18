import EmbedPDF
import Observation

/// Turns a drag over a page into a text selection and mirrors the
/// selection's rects onto the main actor. Every call runs after the calls
/// made before it, and drag points that arrive while an extension waits
/// collapse into the newest one. A drag's points and its end belong to the
/// drag open when they are made, so a drag that begins before the last
/// one's calls have run leaves them to it.
///
/// The model observes by itself from `init` until the document closes or the
/// model is released; there is no task to run. Releasing it ends its event
/// subscription, so nothing buffers for a model no one holds.
@MainActor
@Observable
public final class TextSelectionModel {
  /// What a drag's first point selects.
  public enum Start: Sendable {
    /// An empty selection at the point, grown by the drag.
    case caret
    /// The word under the point, grown by the drag.
    case word
  }

  /// Selected rects per page, in unrotated page points.
  public private(set) var rects: [PageRef: [Rect]] = [:]
  /// Whether a drag has begun on text and not yet ended.
  public private(set) var isSelecting = false
  /// The last error the engine threw, kept until the next ``dragBegan(at:on:start:)``
  /// or ``clear()`` runs.
  public private(set) var error: PDFError?
  /// `extend(to:on:)` calls made so far.
  @ObservationIgnored var extensionCount = 0
  /// Runs after a refresh's reads return and before they are applied. Tests
  /// hold a refresh here.
  @ObservationIgnored var rectsReadReturned: (@MainActor () async -> Void)?
  /// Runs with each event as it arrives, before the model queues its
  /// refresh. Tests hold an event here to make the end overtake it.
  @ObservationIgnored var eventReceived: (@MainActor (SelectionEvent) async -> Void)?
  @ObservationIgnored private let selection: SelectionCapability
  /// Orders the drag calls and every rects refresh. SwiftUI hands a
  /// gesture's change and end to separate callbacks, and each call leaves
  /// the main actor while it reaches the engine, so without this an end
  /// could reach the engine before the begin it closes, and an older rects
  /// read could overwrite a newer one.
  @ObservationIgnored private let calls = SerialCalls()
  /// The task following selection events, cancelled when the model is
  /// released.
  @ObservationIgnored private var observation: CancelOnRelease?
  /// The event-following task, which finishes when the document closes or
  /// the model is released. Tests await it.
  var observationTask: Task<Void, Never>? { observation?.task }
  /// Numbers the drags. A drag's points and its end carry the number of the
  /// drag open when they are made, so a drag that begins before the last
  /// one's calls have run never hands its points to that drag, and that
  /// drag's end never drops them.
  @ObservationIgnored private var gesture = 0
  /// Per drag, the newest point no extension has applied yet.
  @ObservationIgnored private var pending: [Int: (point: Point, page: PageRef)] = [:]
  /// The drags with an extension waiting in the chain; each applies
  /// whatever `pending` holds for its drag when it runs.
  @ObservationIgnored private var extensionsQueued: Set<Int> = []

  /// What an end found: whether its drag began on text, and the final
  /// rects, `nil` when the drag did not begin on text or the end or the
  /// read after it failed.
  private struct EndOutcome: Sendable {
    let began: Bool
    let rects: [PageRef: [Rect]]?
  }

  /// Subscribes at once, so a selection made right after `init` still
  /// reaches ``rects``.
  public init(selection: SelectionCapability) {
    self.selection = selection
    let events = selection.events
    // Holds the model weakly, and only while it queues one event's refresh,
    // so the task never keeps the model alive.
    observation = CancelOnRelease(
      Task { [weak self] in
        for await event in events {
          guard let self else { return }
          await self.eventReceived?(event)
          self.follow(event)
        }
      })
  }

  /// Queues the event's effect on ``rects`` behind the calls made so far, so
  /// a selection made elsewhere never lands out of order with a drag's own
  /// refresh.
  private func follow(_ event: SelectionEvent) {
    switch event {
    case .changed, .committed:
      // Performance: every `changed` or `committed` event queues a full
      // rects refresh, and an extension that moves the selection emits one.
      // `applyPending` already refreshes after its own extension, so a drag
      // point pays two rounds of reads, and the second delays the next
      // extension in the chain. A queued flag, as `extensionsQueued` is for
      // drag points, collapses back-to-back event refreshes into one.
      enqueue { await $0.refreshRects() }
    case .cleared:
      // Rereads rather than emptying: a clear's event can arrive after a
      // later drag has ended, and the read finds that drag's selection
      // where an empty write would erase it.
      enqueue { await $0.refreshRects() }
    }
  }

  /// Starts a selection at `point`. Returns at once: the begin runs after
  /// the calls made before it, and ``error`` clears when it runs, not when
  /// this returns. ``isSelecting`` turns true when the engine finds text at
  /// the point, and ``dragEnded()`` reports whether it did. With `.word`, a
  /// failure after the word is selected leaves it selected with
  /// ``isSelecting`` false and the error in ``error``.
  public func dragBegan(at point: Point, on page: PageRef, start: Start = .caret) {
    gesture &+= 1
    let gesture = gesture
    enqueue { await $0.applyBegin(at: point, on: page, start: start, gesture: gesture) }
  }

  /// Moves the selection's focus to `point`. Points that arrive while an
  /// extension waits replace each other, and only the newest reaches the
  /// engine.
  public func dragChanged(to point: Point, on page: PageRef) {
    let gesture = gesture
    pending[gesture] = (point, page)
    guard extensionsQueued.insert(gesture).inserted else { return }
    enqueue { model in
      model.extensionsQueued.remove(gesture)
      // The drag's begin ran before this. A point it left is the drag's
      // last, and the end drops it; with no text under the begin, nothing
      // takes it.
      guard model.isSelecting else {
        model.pending[gesture] = nil
        return
      }
      await model.applyPending(of: gesture)
    }
  }

  /// Ends the drag, keeping the selection. True when the drag began on text;
  /// false when the point had no text, the begin failed, or no drag was
  /// open. ``rects`` are final when this returns: every refresh queued
  /// before the end, a selection event's included, has been applied in order.
  /// A read that fails leaves the rects it last had, so a caller that needs
  /// the selection as read at the end calls ``dragEndedWithSelection()``.
  @discardableResult
  public func dragEnded() async -> Bool {
    await end().began
  }

  /// Ends the drag as ``dragEnded()`` does and returns the rects the end
  /// left, or `nil` when ``dragEnded()`` would return false or when the end
  /// or its read of the rects failed. After a failure ``error`` holds it,
  /// and ``rects`` keep what an earlier read left, which is not the final
  /// selection. The rects are read inside the end, so a call queued after
  /// it, such as the next drag's begin or a clear, can't change them before
  /// the caller sees them, as it can change ``rects``.
  public func dragEndedWithSelection() async -> [PageRef: [Rect]]? {
    await end().rects
  }

  /// Queues the end of the drag open now.
  private func end() async -> EndOutcome {
    let gesture = gesture
    return await enqueue { await $0.applyEnd(of: gesture) }.value
  }

  /// Clears the selection, ``rects`` and ``error``.
  public func clear() async {
    await enqueue { await $0.applyClear() }.value
  }

  @discardableResult
  private func enqueue<Result: Sendable>(
    _ work: @escaping @MainActor @Sendable (TextSelectionModel) async -> Result
  ) -> Task<Result, Never> {
    calls.enqueue { await work(self) }
  }

  private func applyBegin(at point: Point, on page: PageRef, start: Start, gesture: Int) async {
    error = nil
    do {
      try await selection.ensureLoaded(page)
      let began: Bool
      switch start {
      case .caret:
        began = try await selection.beginGesture(at: point, on: page)
      case .word:
        began = try await selection.selectWord(at: point, on: page)
        if began { try await selection.beginGesture() }
      }
      guard began else { return }
      isSelecting = true
    } catch {
      self.error = error
      return
    }
    // A point that arrived before or during the begin applies inside this
    // call, so an end queued behind the begin finds it applied.
    if pending[gesture] != nil {
      await applyPending(of: gesture)
    } else {
      await refreshRects()
    }
  }

  private func applyPending(of gesture: Int) async {
    guard let (point, page) = pending.removeValue(forKey: gesture) else { return }
    do {
      // Performance: one `isLoaded` round trip before every extension,
      // though a drag stays on one page for most of its points. A set of the
      // pages this drag has loaded skips the read, if it drops a page when
      // the page's content changes: the engine unloads the page's text then.
      if !(try await selection.isLoaded(page)) {
        try await selection.ensureLoaded(page)
      }
      extensionCount += 1
      try await selection.extend(to: point, on: page)
    } catch {
      self.error = error
      return
    }
    await refreshRects()
  }

  private func applyEnd(of gesture: Int) async -> EndOutcome {
    pending[gesture] = nil
    guard isSelecting else { return EndOutcome(began: false, rects: nil) }
    var ended = true
    do {
      try await selection.endGesture()
    } catch {
      self.error = error
      ended = false
    }
    isSelecting = false
    // The selection the end settles on may not have reached the model as an
    // event yet, and that event's refresh queues behind this call. Reading
    // here keeps ``dragEnded()``'s promise that ``rects`` are final.
    let read = await refreshRects()
    return EndOutcome(began: true, rects: ended && read ? rects : nil)
  }

  private func applyClear() async {
    error = nil
    do {
      try await selection.clear()
    } catch {
      self.error = error
    }
    rects = [:]
  }

  /// Reads every selected page's rects into ``rects``. False when a read
  /// failed, which leaves ``rects`` as they were and the failure in
  /// ``error``.
  @discardableResult
  private func refreshRects() async -> Bool {
    var next: [PageRef: [Rect]] = [:]
    do {
      // Performance: one round trip for the page list and one more per
      // selected page, in sequence, on every refresh. It bites on a drag
      // across several pages, where each extension rereads every page's
      // rects. One capability read that returns the rects of every selected
      // page makes it a single trip.
      for page in try await selection.selectedPages() {
        next[page] = try await selection.rects(on: page)
      }
    } catch {
      self.error = error
      return false
    }
    await rectsReadReturned?()
    rects = next
    return true
  }
}
