import CustomDump
import Foundation
import Observation
import Testing

func pluginFixture(_ name: String = "report") throws -> Data {
  let url = try #require(Bundle.module.url(forResource: name, withExtension: "pdf", subdirectory: "Fixtures"))
  return try Data(contentsOf: url)
}

@MainActor
func expectObserved<Value: Equatable>(
  _ read: @escaping @MainActor () -> Value,
  equals expected: Value,
  during action: @MainActor () async throws -> Void
) async throws {
  let (stream, continuation) = AsyncStream<Void>.makeStream(bufferingPolicy: .bufferingNewest(1))
  @MainActor func arm() {
    withObservationTracking { _ = read() } onChange: { continuation.yield(()) }
  }
  arm()
  defer { continuation.finish() }
  try await action()
  var iterator = stream.makeAsyncIterator()
  while read() != expected {
    guard await iterator.next() != nil else { throw CancellationError() }
    arm()
  }
  expectNoDifference(read(), expected)
}

/// Whether one observation of `read`, armed before `action` runs, fires
/// during it. Unlike ``expectObserved(_:equals:during:)`` this does not
/// wait: the change must land before `action` returns.
@MainActor
func observationFires<Value>(
  _ read: @escaping @MainActor () -> Value,
  during action: @MainActor () async throws -> Void
) async rethrows -> Bool {
  let fired = armObservation(read)
  try await action()
  return fired.value
}

/// Arms one observation of `read`; the flag turns true when it fires.
@MainActor
func armObservation<Value>(_ read: @escaping @MainActor () -> Value) -> ObservationFlag {
  let fired = ObservationFlag()
  withObservationTracking { _ = read() } onChange: { fired.set() }
  return fired
}

final class ObservationFlag: @unchecked Sendable {
  private let lock = NSLock()
  private var fired = false
  func set() { lock.withLock { fired = true } }
  var value: Bool { lock.withLock { fired } }
}

/// The first value `stream` yields, or `nil` when none arrives within
/// `limit` or the stream finishes first.
func firstValue<Value: Sendable>(of stream: AsyncStream<Value>, within limit: Duration) async -> Value? {
  await withTaskGroup(of: Value?.self) { group in
    group.addTask {
      for await value in stream { return value }
      return nil
    }
    group.addTask {
      try? await Task.sleep(for: limit)
      return nil
    }
    let first = await group.next() ?? nil
    group.cancelAll()
    return first
  }
}

/// Whether `condition` came true within `limit`, read every 10 ms. For a
/// step that ends in a SwiftUI update, which no one observation reports.
@MainActor
func waitUntil(within limit: Duration = .seconds(45), _ condition: () throws -> Bool) async throws -> Bool {
  let clock = ContinuousClock()
  let deadline = clock.now + limit
  while clock.now < deadline {
    if try condition() { return true }
    try await Task.sleep(for: .milliseconds(10))
  }
  return try condition()
}
