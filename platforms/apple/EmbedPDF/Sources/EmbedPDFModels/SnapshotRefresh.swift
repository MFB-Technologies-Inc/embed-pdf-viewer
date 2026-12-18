@MainActor
final class SnapshotRefresh {
  private var version: UInt64 = 0
  /// The newest version whose result was applied, or that ``invalidate()``
  /// marked. A run that outlives an ended observation lands only when it is
  /// newer than this.
  private var settled: UInt64 = 0
  /// Runs after a read finishes and before its result is applied or dropped.
  /// Tests hold a read here so a newer one can overtake it.
  var readFinished: (@MainActor () async -> Void)?

  /// Drops every read still running, as after a caller wrote the model
  /// itself.
  func invalidate() {
    version &+= 1
    settled = version
  }

  /// Drops the reads still running when an observation ends, except a run
  /// that ``run(outlivesObservation:load:apply:failure:)`` keeps.
  func endObservation() { version &+= 1 }

  /// Applies what `load` reads, unless a later read or ``invalidate()``
  /// superseded it or the calling task was cancelled.
  ///
  /// A refresh an action starts can be dropped too, when an observation ends
  /// meanwhile. An action whose result must land writes it itself, or passes
  /// `outlivesObservation`: such a run is dropped only when a later read
  /// landed or ``invalidate()`` ran, so neither ``endObservation()`` nor the
  /// cancelled observation's own reads supersede it.
  func run<Value>(
    outlivesObservation: Bool = false,
    load: @MainActor () async throws -> Value,
    apply: @MainActor (Value) -> Void,
    failure: @MainActor (any Error) -> Void
  ) async {
    version &+= 1
    let request = version
    func current() -> Bool {
      (outlivesObservation ? request > settled : request == version) && !Task.isCancelled
    }
    do {
      let value = try await load()
      await readFinished?()
      guard current() else { return }
      settled = request
      apply(value)
    } catch {
      await readFinished?()
      guard current() else { return }
      settled = request
      failure(error)
    }
  }
}
