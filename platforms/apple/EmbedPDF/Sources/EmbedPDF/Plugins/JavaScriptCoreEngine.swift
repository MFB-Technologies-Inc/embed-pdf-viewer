public import EmbedPDFBindings
import Foundation
import JavaScriptCore

/// One JavaScript realm, whose globals persist from one evaluation to the
/// next.
///
/// The viewer calls `evaluate(program:timeLimitMs:)` on the kernel thread
/// (``ScriptEngineCheck`` calls it on its own task) and waits for the
/// answer, so an engine must give up and return
/// `.timedOut` once `timeLimitMs` passes. `dispose()` releases the realm and
/// may be called more than once. ``JavaScriptCoreEngineFactory`` makes the
/// engines this package ships.
public typealias ScriptEngine = EmbedPDFBindings.ScriptEngine
/// Makes a ``ScriptEngine`` for each document that runs scripts, and one
/// for each detached realm.
///
/// `create()` is called on the kernel thread, or on the task of a
/// ``ScriptEngineCheck`` run. A `HostError` it throws fails
/// the realm with `operation-failed`.
public typealias ScriptEngineFactory = EmbedPDFBindings.ScriptEngineFactory
/// What one ``ScriptEngine`` evaluation came to.
///
/// `.value(json:)` carries the program's completion value, which was a
/// string. `.threw(detail:)` means the program threw, or completed with
/// something that isn't a string. During action execution, `.threw` reports
/// `invalid-output` and disposes the realm. `.timedOut` means it ran past its time
/// limit, and the engine is unusable afterwards.
public typealias ScriptEvaluation = EmbedPDFBindings.ScriptEvaluation
/// What ``ScriptEngineCheck/run(_:source:)`` saw: the `app.alert` messages
/// the script raised, in order, the error it ended with (`nil` when it ran
/// clean), and `disposed`, whether the run poisoned the realm.
public typealias ScriptCheck = EmbedPDFBindings.ScriptCheck

/// PDF JavaScript in JavaScriptCore, one `JSContext` per realm. Pass it as
/// `ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory())`.
///
/// JavaScriptCore has no public execution time limit, so a realm that runs
/// past its budget is abandoned: the call returns `timedOut`, the realm is
/// poisoned, and the runaway script keeps its thread busy until the process
/// exits. Memory and stack budgets aren't enforced; JavaScriptCore's own
/// stack limit applies.
public final class JavaScriptCoreEngineFactory: ScriptEngineFactory, Sendable {
  /// A factory. It holds no state, so one can serve every viewer.
  public init() {}

  /// A new realm: a fresh `JSContext` on its own serial queue, where all of
  /// the realm's evaluations run. It never throws.
  ///
  /// The realm's `evaluate(program:timeLimitMs:)` blocks the calling
  /// thread until the program finishes or the limit passes. A realm that
  /// times out is abandoned for good: later evaluations return
  /// `.threw(detail:)` at once.
  public func create() throws -> any ScriptEngine {
    JavaScriptCoreEngine()
  }
}

final class JavaScriptCoreEngine: ScriptEngine, @unchecked Sendable {
  private let queue: DispatchQueue
  private let lock = NSLock()
  private var abandoned = false
  /// Touched only on `queue`.
  private var context: JSContext?

  /// `target` is for tests that need the realm's queue to start late.
  init(target: DispatchQueue? = nil) {
    queue = DispatchQueue(label: "com.embedpdf.acrojs", qos: .userInitiated, target: target)
    queue.sync { context = JSContext() }
  }

  func evaluate(program: String, timeLimitMs: UInt32) -> ScriptEvaluation {
    if lock.withLock({ abandoned }) {
      return .threw(detail: "the realm was abandoned after a timeout")
    }
    let started = DispatchSemaphore(value: 0)
    let done = DispatchSemaphore(value: 0)
    let answer = Answer()
    queue.async { [weak self] in
      started.signal()
      defer { done.signal() }
      guard let context = self?.context else {
        answer.set(.threw(detail: "the realm is disposed"))
        return
      }
      context.exception = nil
      let value = context.evaluateScript(program)
      if let exception = context.exception {
        answer.set(.threw(detail: exception.toString() ?? "an exception"))
      } else if let value, value.isString, let json = value.toString() {
        answer.set(.value(json: json))
      } else {
        answer.set(.threw(detail: "the program did not evaluate to a string"))
      }
    }
    // The budget is the script's, not the queue's: the clock starts when
    // the block does. The queue only ever runs this realm's work, and a
    // realm that timed out is abandoned above, so the start always comes.
    started.wait()
    if done.wait(timeout: .now() + .milliseconds(Int(timeLimitMs))) == .timedOut {
      lock.withLock { abandoned = true }
      return .timedOut
    }
    return answer.get() ?? .threw(detail: "no answer")
  }

  func dispose() {
    lock.withLock { abandoned = true }
    queue.async { [weak self] in self?.context = nil }
  }

  private final class Answer: @unchecked Sendable {
    private let lock = NSLock()
    private var value: ScriptEvaluation?
    func set(_ value: ScriptEvaluation) { lock.withLock { self.value = value } }
    func get() -> ScriptEvaluation? { lock.withLock { value } }
  }
}

/// A way for an app to check that its ``ScriptEngineFactory`` works, before
/// any document needs it.
public enum ScriptEngineCheck {
  /// Runs `source` once in a fresh realm from `factory`, outside any
  /// document, with the default budget.
  public static func run(_ factory: any ScriptEngineFactory, source: String) async throws(PDFError) -> ScriptCheck {
    let task = Task.detached { () throws -> ScriptCheck in
      try checkScriptEngine(factory: factory, source: source)
    }
    do {
      return try await task.value
    } catch {
      throw PDFError(error)
    }
  }
}
